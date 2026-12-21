// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]
//! Exercises the clean `api::{Decoder, Encoder, Format, Image}` facade.

use openjp2::{
    AlphaMode, ColorSpace, DecodeOptions, Decoder, EncodeOptions, Encoder, Format, Image,
    ImageComponent, OutputFormat, Upsampling,
};
use std::num::NonZeroUsize;

fn pattern(x: u32, y: u32, c: u32, prec: u32) -> i32 {
    let m = 1u32 << prec;
    ((x.wrapping_mul(7) ^ y.wrapping_mul(13)).wrapping_add(c.wrapping_mul(101)) % m) as i32
}

fn make_image(w: u32, h: u32, ncomp: u32, prec: u32) -> Image {
    let components = (0..ncomp)
        .map(|c| {
            let data = (0..w * h).map(|i| pattern(i % w, i / w, c, prec)).collect();
            ImageComponent::new(w, h, prec as u8, false, data).unwrap()
        })
        .collect();
    Image::new(
        w,
        h,
        if ncomp >= 3 {
            ColorSpace::Srgb
        } else {
            ColorSpace::Greyscale
        },
        components,
    )
    .unwrap()
}

#[test]
fn facade_lossless_roundtrip_gray() {
    let image = make_image(40, 32, 1, 8);
    let orig = image.components[0].data.clone();

    let bytes = Encoder::encode(&image, &EncodeOptions::default()).expect("encode via facade");
    assert!(!bytes.is_empty());
    assert_eq!(Format::detect(&bytes), Some(Format::J2k));

    let decoded = Decoder::new(Format::J2k)
        .expect("decoder")
        .decode(bytes)
        .expect("decode via facade");

    assert_eq!(decoded.components.len(), 1);
    let got = &decoded.components[0].data;
    assert_eq!(got.len(), orig.len());
    let diff = orig.iter().zip(got).filter(|(a, b)| a != b).count();
    assert_eq!(diff, 0, "{diff} lossless mismatches through the facade");
}

#[test]
fn facade_lossless_roundtrip_rgb() {
    let options = EncodeOptions {
        use_mct: true,
        ..Default::default()
    };
    let image = make_image(24, 24, 3, 8);
    let orig: Vec<Vec<i32>> = image.components.iter().map(|c| c.data.clone()).collect();

    let bytes = Encoder::encode(&image, &options).expect("encode via facade");
    let decoded = Decoder::new(Format::J2k)
        .expect("decoder")
        .decode(bytes)
        .expect("decode via facade");

    assert_eq!(decoded.components.len(), 3);
    for c in 0..3 {
        let got = &decoded.components[c].data;
        let diff = orig[c].iter().zip(got).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 0, "comp {c}: {diff} mismatches through the facade");
    }
}

#[test]
fn facade_packed_decode() {
    let image =
        Image::from_interleaved_u8(2, 1, ColorSpace::Srgb, 3, &[10, 20, 30, 40, 50, 60]).unwrap();
    let bytes = Encoder::encode(&image, &EncodeOptions::default()).unwrap();
    let decoded = Decoder::decode_to_u8(
        &bytes,
        DecodeOptions {
            format: Format::J2k,
            threads: 0,
            output: OutputFormat::Interleaved8 {
                channels: NonZeroUsize::new(3).unwrap(),
            },
            upsampling: Upsampling::Nearest,
            expected: None,
        },
    )
    .unwrap();
    assert_eq!(decoded.pixels, vec![10, 20, 30, 40, 50, 60]);
}

#[test]
fn facade_format_detect() {
    assert_eq!(Format::detect(&[0xff, 0x4f, 0x00]), Some(Format::J2k));
    assert_eq!(
        Format::detect(&[0x00, 0x00, 0x00, 0x0c, 0x6a, 0x50, 0x20, 0x20, 0x0d]),
        Some(Format::Jp2)
    );
    assert_eq!(Format::detect(&[0x12, 0x34]), None);
}

// ---------------------------------------------------------------------------
// Hardening regressions: malformed JP2 boxes, truncated streams and invalid
// API parameters must surface as `Err`, never as a panic or a huge allocation.
// ---------------------------------------------------------------------------

use openjp2::Error;

fn jp2_box(typ: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut b = ((payload.len() + 8) as u32).to_be_bytes().to_vec();
    b.extend_from_slice(typ);
    b.extend_from_slice(payload);
    b
}

/// Split a JP2 file into its top-level boxes (type, full box bytes).
fn top_level_boxes(data: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        let len = if len == 0 { data.len() - pos } else { len };
        let typ: [u8; 4] = data[pos + 4..pos + 8].try_into().unwrap();
        out.push((typ, data[pos..pos + len].to_vec()));
        pos += len;
    }
    out
}

/// Rebuild a JP2 file, letting `edit_jp2h` rewrite the jp2h payload (child
/// boxes) and inserting `before_jp2c` top-level boxes ahead of the codestream.
fn rewrite_jp2(
    data: &[u8],
    edit_jp2h: impl Fn(&[u8]) -> Vec<u8>,
    before_jp2c: &[Vec<u8>],
) -> Vec<u8> {
    let mut out = Vec::new();
    for (typ, bytes) in top_level_boxes(data) {
        match &typ {
            b"jp2h" => out.extend(jp2_box(b"jp2h", &edit_jp2h(&bytes[8..]))),
            b"jp2c" => {
                for b in before_jp2c {
                    out.extend_from_slice(b);
                }
                out.extend_from_slice(&bytes);
            }
            _ => out.extend_from_slice(&bytes),
        }
    }
    out
}

fn append_children(children: Vec<Vec<u8>>) -> impl Fn(&[u8]) -> Vec<u8> {
    move |payload: &[u8]| {
        let mut p = payload.to_vec();
        for c in &children {
            p.extend_from_slice(c);
        }
        p
    }
}

/// 1-component 8-bit JP2 whose samples are palette indices 0..=3.
fn index_jp2() -> (Vec<i32>, Vec<u8>) {
    let (w, h) = (8u32, 4u32);
    let idx: Vec<i32> = (0..w * h).map(|i| (i % 4) as i32).collect();
    let image = Image::new(
        w,
        h,
        ColorSpace::Greyscale,
        vec![ImageComponent::new(w, h, 8, false, idx.clone()).unwrap()],
    )
    .unwrap();
    let bytes = Encoder::encode(
        &image,
        &EncodeOptions {
            format: Format::Jp2,
            ..Default::default()
        },
    )
    .unwrap();
    (idx, bytes)
}

const PALETTE: [[u8; 3]; 4] = [[10, 20, 30], [40, 50, 60], [70, 80, 90], [100, 110, 120]];

fn pclr_box() -> Vec<u8> {
    let mut p = vec![0, 4, 3, 7, 7, 7];
    for e in PALETTE {
        p.extend_from_slice(&e);
    }
    jp2_box(b"pclr", &p)
}

fn cmap_box(entries: &[(u16, u8, u8)]) -> Vec<u8> {
    let mut p = Vec::new();
    for &(cmp, mtyp, pcol) in entries {
        p.extend_from_slice(&cmp.to_be_bytes());
        p.push(mtyp);
        p.push(pcol);
    }
    jp2_box(b"cmap", &p)
}

fn cdef_box(entries: &[(u16, u16, u16)]) -> Vec<u8> {
    let mut p = (entries.len() as u16).to_be_bytes().to_vec();
    for &(cn, typ, asoc) in entries {
        p.extend_from_slice(&cn.to_be_bytes());
        p.extend_from_slice(&typ.to_be_bytes());
        p.extend_from_slice(&asoc.to_be_bytes());
    }
    jp2_box(b"cdef", &p)
}

fn decode_jp2(data: &[u8]) -> Result<Image, Error> {
    Decoder::new(Format::Jp2).unwrap().decode_slice(data)
}

#[test]
fn jp2_palette_is_applied() {
    let (idx, base) = index_jp2();
    let data = rewrite_jp2(
        &base,
        append_children(vec![
            pclr_box(),
            cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 2)]),
        ]),
        &[],
    );
    let image = decode_jp2(&data).expect("palette JP2 decodes");
    assert_eq!(image.components.len(), 3);
    for (c, comp) in image.components.iter().enumerate() {
        let want: Vec<i32> = idx.iter().map(|&k| PALETTE[k as usize][c] as i32).collect();
        assert_eq!(comp.data, want, "palette channel {c}");
        assert_eq!(comp.precision, 8);
    }
}

#[test]
fn jp2_palette_rejects_bad_component_mapping() {
    let (_, base) = index_jp2();
    for cmap in [
        // component index out of range
        cmap_box(&[(5, 1, 0), (0, 1, 1), (0, 1, 2)]),
        // palette column out of range
        cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 7)]),
        // invalid mapping type
        cmap_box(&[(0, 9, 0), (0, 1, 1), (0, 1, 2)]),
        // direct use with non-zero pcol
        cmap_box(&[(0, 0, 2), (0, 1, 1), (0, 1, 2)]),
    ] {
        let data = rewrite_jp2(&base, append_children(vec![pclr_box(), cmap]), &[]);
        assert!(decode_jp2(&data).is_err());
    }
    // CMAP without PCLR, and a truncated CMAP box.
    let data = rewrite_jp2(&base, append_children(vec![cmap_box(&[(0, 1, 0)])]), &[]);
    assert!(decode_jp2(&data).is_err());
    let data = rewrite_jp2(
        &base,
        append_children(vec![pclr_box(), cmap_box(&[(0, 1, 0)])]),
        &[],
    );
    assert!(decode_jp2(&data).is_err());
    // PCLR with more entries declared than present.
    let data = rewrite_jp2(
        &base,
        append_children(vec![jp2_box(b"pclr", &[0, 200, 3, 7, 7, 7, 1, 2, 3])]),
        &[],
    );
    assert!(decode_jp2(&data).is_err());
}

#[test]
fn jp2_cdef_swaps_and_validates_channels() {
    let image = make_image(16, 8, 3, 8);
    let base = Encoder::encode(
        &image,
        &EncodeOptions {
            format: Format::Jp2,
            ..Default::default()
        },
    )
    .unwrap();
    // Channel 0 is associated with colour 3 and channel 2 with colour 1:
    // the decoder swaps component planes 0 and 2.
    let data = rewrite_jp2(
        &base,
        append_children(vec![cdef_box(&[(0, 0, 3), (1, 0, 2), (2, 0, 1)])]),
        &[],
    );
    let decoded = decode_jp2(&data).expect("cdef JP2 decodes");
    assert_eq!(decoded.components[0].data, image.components[2].data);
    assert_eq!(decoded.components[1].data, image.components[1].data);
    assert_eq!(decoded.components[2].data, image.components[0].data);

    for cdef in [
        cdef_box(&[(0, 0, 1), (1, 0, 2), (7, 0, 3)]), // cn out of range
        cdef_box(&[(0, 0, 1), (1, 0, 2), (2, 0, 9)]), // asoc out of range
        cdef_box(&[(0, 0, 1), (1, 0, 2)]),            // incomplete
        jp2_box(b"cdef", &[0, 0]),                    // zero entries
        jp2_box(b"cdef", &[0, 5, 0, 0]),              // truncated
    ] {
        let data = rewrite_jp2(&base, append_children(vec![cdef]), &[]);
        assert!(decode_jp2(&data).is_err());
    }
}

#[test]
fn jp2_malformed_header_boxes_are_errors() {
    let (_, base) = index_jp2();
    let replace_ihdr = |ihdr: Vec<u8>| {
        move |payload: &[u8]| {
            let mut p = ihdr.clone();
            p.extend_from_slice(&payload[22..]); // drop the original ihdr
            p
        }
    };
    // ihdr: bad size, zero width, zero components, too many components.
    for ihdr in [
        jp2_box(b"ihdr", &[0; 13]),
        jp2_box(b"ihdr", &[0, 0, 0, 4, 0, 0, 0, 0, 0, 1, 7, 7, 0, 0]),
        jp2_box(b"ihdr", &[0, 0, 0, 4, 0, 0, 0, 8, 0, 0, 7, 7, 0, 0]),
        jp2_box(b"ihdr", &[0, 0, 0, 4, 0, 0, 0, 8, 0x50, 0, 7, 7, 0, 0]),
    ] {
        assert!(decode_jp2(&rewrite_jp2(&base, replace_ihdr(ihdr), &[])).is_err());
    }
    // jp2h without ihdr.
    let data = rewrite_jp2(&base, |p: &[u8]| p[22..].to_vec(), &[]);
    assert!(decode_jp2(&data).is_err());
    // bpcc with the wrong size.
    let data = rewrite_jp2(&base, append_children(vec![jp2_box(b"bpcc", &[7, 7])]), &[]);
    assert!(decode_jp2(&data).is_err());
    // A child box whose declared length overruns the jp2h box.
    let mut overrun = jp2_box(b"colr", &[2, 0, 0, 1, 2, 3]);
    overrun[..4].copy_from_slice(&0x7fff_fff0u32.to_be_bytes());
    let data = rewrite_jp2(&base, append_children(vec![overrun]), &[]);
    assert!(decode_jp2(&data).is_err());
    // Child boxes with length 0 / XL length with a non-zero high word / an XL
    // length smaller than its own header.
    for child in [
        vec![0, 0, 0, 0, b'c', b'o', b'l', b'r'],
        vec![0, 0, 0, 1, b'c', b'o', b'l', b'r', 0, 0, 0, 1, 0, 0, 0, 16],
        vec![0, 0, 0, 1, b'c', b'o', b'l', b'r', 0, 0, 0, 0, 0, 0, 0, 8],
    ] {
        let data = rewrite_jp2(&base, append_children(vec![child]), &[]);
        assert!(decode_jp2(&data).is_err());
    }
}

#[test]
fn jp2_huge_box_lengths_do_not_allocate_or_panic() {
    let (_, base) = index_jp2();
    // Unknown top-level box claiming ~4 GiB before the codestream.
    let mut huge = jp2_box(b"junk", &[1, 2, 3, 4]);
    huge[..4].copy_from_slice(&0xffff_fff0u32.to_be_bytes());
    let data = rewrite_jp2(&base, |p: &[u8]| p.to_vec(), &[huge]);
    assert!(decode_jp2(&data).is_err());
    // Misplaced (outside jp2h) header box with a huge length after jp2h.
    let mut huge = jp2_box(b"colr", &[1, 0, 0, 0, 0, 0, 16]);
    huge[..4].copy_from_slice(&0xffff_fff0u32.to_be_bytes());
    let data = rewrite_jp2(&base, |p: &[u8]| p.to_vec(), &[huge]);
    assert!(decode_jp2(&data).is_err());
    // XL top-level box with a 64-bit length.
    let xl = vec![0, 0, 0, 1, b'j', b'u', b'n', b'k', 0, 0, 0, 1, 0, 0, 0, 0];
    let data = rewrite_jp2(&base, |p: &[u8]| p.to_vec(), &[xl]);
    assert!(decode_jp2(&data).is_err());
}

#[test]
fn truncated_and_corrupted_streams_return_errors() {
    let (_, base) = index_jp2();
    let palette = rewrite_jp2(
        &base,
        append_children(vec![
            pclr_box(),
            cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 2)]),
            cdef_box(&[(0, 0, 1), (1, 0, 2), (2, 0, 3)]),
        ]),
        &[],
    );
    let j2k = Encoder::encode(&make_image(16, 16, 3, 8), &EncodeOptions::default()).unwrap();
    for data in [&base, &palette, &j2k] {
        let format = Format::detect(data).unwrap();
        // Under Miri only sample a handful of cut points / positions.
        let step = if cfg!(miri) { data.len() / 6 + 1 } else { 1 };
        for cut in (0..data.len()).step_by(step) {
            let _ = Decoder::new(format).unwrap().decode_slice(&data[..cut]);
            let _ = Decoder::inspect(&data[..cut], format);
        }
        // Deterministic single-byte corruption of the headers.
        let pos_step = if cfg!(miri) { 37 } else { 1 };
        for pos in (0..data.len().min(160)).step_by(pos_step) {
            for v in [0x00, 0xff, 0x80] {
                let mut d = data.to_vec();
                d[pos] = v;
                let _ = Decoder::new(format).unwrap().decode_slice(&d);
            }
        }
    }
    assert!(decode_jp2(&base[..base.len() / 2]).is_err());
}

#[test]
fn decoder_is_reusable_across_calls() {
    let (_, base) = index_jp2();
    let mut decoder = Decoder::new(Format::Jp2).unwrap();
    let a = decoder.decode_slice(&base).unwrap();
    assert!(decoder.decode_slice(&base[..40]).is_err());
    let b = decoder.decode_slice(&base).unwrap();
    assert_eq!(a, b);
}

#[test]
fn invalid_decode_parameters_are_errors() {
    let bytes = Encoder::encode(&make_image(16, 16, 1, 8), &EncodeOptions::default()).unwrap();
    let mut d = Decoder::new(Format::J2k).unwrap();
    assert_eq!(
        d.decode_reduced_slice(&bytes, 33),
        Err(Error::InvalidParameter)
    );
    assert!(d.decode_reduced_slice(&bytes, 31).is_err());
    assert!(d.decode_region_slice(&bytes, 10, 10, 10, 10).is_err());
    assert!(d.decode_region_slice(&bytes, 0, 0, 0, 4).is_err());
    assert!(d.decode_region_slice(&bytes, u32::MAX, 0, 2, 2).is_err());
    assert_eq!(
        Decoder::new(Format::J2k)
            .unwrap()
            .with_threads(-1)
            .decode_slice(&bytes),
        Err(Error::InvalidThreadCount)
    );
    let opts = DecodeOptions {
        format: Format::J2k,
        threads: usize::MAX,
        ..Default::default()
    };
    assert_eq!(
        Decoder::decode_to_u8(&bytes, opts).map(|_| ()),
        Err(Error::InvalidThreadCount)
    );
    let opts = DecodeOptions {
        format: Format::J2k,
        output: OutputFormat::Gray8 { channel: 5 },
        ..Default::default()
    };
    assert_eq!(
        Decoder::decode_to_u8(&bytes, opts).map(|_| ()),
        Err(Error::ComponentCountMismatch)
    );
}

#[test]
fn invalid_encode_parameters_are_errors() {
    let image = make_image(16, 16, 1, 8);
    let enc = |opts: EncodeOptions| Encoder::encode(&image, &opts);
    assert_eq!(
        enc(EncodeOptions {
            rates: vec![0.0; 101],
            ..Default::default()
        }),
        Err(Error::InvalidParameter)
    );
    for bad in [f32::NAN, f32::INFINITY, -1.0] {
        assert_eq!(
            enc(EncodeOptions {
                rates: vec![bad],
                ..Default::default()
            }),
            Err(Error::InvalidParameter)
        );
    }
    for n in [0, -3, 34, i32::MAX] {
        assert_eq!(
            enc(EncodeOptions {
                num_resolutions: Some(n),
                ..Default::default()
            }),
            Err(Error::InvalidParameter)
        );
    }
    // Too many resolutions for a 16x16 image: rejected by the codec.
    assert!(enc(EncodeOptions {
        num_resolutions: Some(33),
        ..Default::default()
    })
    .is_err());
    assert_eq!(
        enc(EncodeOptions {
            threads: usize::MAX,
            ..Default::default()
        }),
        Err(Error::InvalidThreadCount)
    );
    assert_eq!(
        enc(EncodeOptions {
            format: Format::Auto,
            ..Default::default()
        }),
        Err(Error::UndetectableFormat)
    );
    // Empty rates = one lossless layer; several decreasing layers work.
    assert!(enc(EncodeOptions {
        rates: vec![],
        ..Default::default()
    })
    .is_ok());
    assert!(enc(EncodeOptions {
        rates: vec![20.0, 10.0, 0.0],
        ..Default::default()
    })
    .is_ok());
}

#[test]
fn invalid_encode_images_are_errors() {
    let opts = EncodeOptions::default();
    let base = make_image(16, 16, 1, 8);
    let with = |f: &dyn Fn(&mut Image)| {
        let mut im = base.clone();
        f(&mut im);
        Encoder::encode(&im, &opts)
    };
    assert_eq!(
        with(&|im| im.components[0].precision = 0),
        Err(Error::InvalidImage)
    );
    // Above 24 bits the tier-1 coder cannot represent samples losslessly.
    for prec in [25, 32] {
        assert_eq!(
            with(&|im| im.components[0].precision = prec),
            Err(Error::InvalidImage)
        );
    }
    assert_eq!(
        with(&|im| im.components[0].dx = 0),
        Err(Error::InvalidImage)
    );
    assert_eq!(
        with(&|im| im.components[0].data[3] = 256),
        Err(Error::InvalidImage)
    );
    assert_eq!(
        with(&|im| im.components[0].data[3] = -1),
        Err(Error::InvalidImage)
    );
    assert_eq!(with(&|im| im.width = 17), Err(Error::InvalidImage));
    assert_eq!(with(&|im| im.x0 = u32::MAX), Err(Error::InvalidImage));
    assert_eq!(
        with(&|im| im.components[0].data.truncate(10)),
        Err(Error::DimensionMismatch)
    );
    assert_eq!(
        with(&|im| im.components.clear()),
        Err(Error::ComponentCountMismatch)
    );
    // A sub-sampled component must have exactly the sub-sampled extent.
    assert_eq!(
        with(&|im| {
            im.components[0].dx = 2;
        }),
        Err(Error::InvalidImage)
    );
    let ok = with(&|im| {
        let c = &mut im.components[0];
        c.dx = 2;
        c.width = 8;
        c.data = vec![1; 8 * 16];
    });
    assert!(ok.is_ok());

    assert_eq!(
        Image::from_interleaved_u8(u32::MAX, u32::MAX, ColorSpace::Srgb, 4, &[]),
        Err(Error::SizeOverflow)
    );
    assert_eq!(
        Image::from_interleaved_u8(1, 1, ColorSpace::Srgb, 0, &[]),
        Err(Error::ComponentCountMismatch)
    );
}

#[test]
fn high_precision_lossless_roundtrip() {
    for (prec, signed) in [
        (12u8, true),
        (16, false),
        (16, true),
        (24, false),
        (24, true),
    ] {
        let (w, h) = (8u32, 8u32);
        let (lo, hi) = if signed {
            (-(1i64 << (prec - 1)), (1i64 << (prec - 1)) - 1)
        } else {
            (0, (1i64 << prec) - 1)
        };
        let data: Vec<i32> = (0..w * h)
            .map(|i| match i % 3 {
                0 => lo as i32,
                1 => hi as i32,
                _ => (i as i64 * 7919 % (hi - lo + 1) + lo) as i32,
            })
            .collect();
        let image = Image::new(
            w,
            h,
            ColorSpace::Greyscale,
            vec![ImageComponent::new(w, h, prec, signed, data.clone()).unwrap()],
        )
        .unwrap();
        let bytes = Encoder::encode(&image, &EncodeOptions::default()).unwrap();
        let decoded = Decoder::new(Format::J2k).unwrap().decode(bytes).unwrap();
        assert_eq!(
            decoded.components[0].data, data,
            "prec {prec} signed {signed}"
        );
    }
}

#[test]
fn packed_decode_of_palette_jp2_uses_palette_channels() {
    let (idx, base) = index_jp2();
    let data = rewrite_jp2(
        &base,
        append_children(vec![
            pclr_box(),
            cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 2)]),
        ]),
        &[],
    );
    let rgb = OutputFormat::Interleaved8 {
        channels: std::num::NonZeroUsize::new(3).unwrap(),
    };
    let decoded = Decoder::decode_to_u8(
        &data,
        DecodeOptions {
            output: rgb,
            expected: Some(openjp2::ExpectedImage {
                width: Some(8),
                height: Some(4),
                components: Some(3),
            }),
            ..Default::default()
        },
    )
    .expect("palette JP2 packs to RGB");
    let want: Vec<u8> = idx.iter().flat_map(|&k| PALETTE[k as usize]).collect();
    assert_eq!(decoded.pixels, want);

    let mut buf = vec![0u8; want.len()];
    let opts = DecodeOptions {
        output: rgb,
        ..Default::default()
    };
    Decoder::decode_into_u8(&data, &opts, &mut buf).unwrap();
    assert_eq!(buf, want);

    // A fourth channel does not exist after palette expansion.
    let opts = DecodeOptions {
        output: OutputFormat::Gray8 { channel: 3 },
        ..Default::default()
    };
    assert_eq!(
        Decoder::decode_to_u8(&data, opts).map(|_| ()),
        Err(Error::ComponentCountMismatch)
    );
}

#[test]
fn packed_decode_rejects_huge_channel_counts() {
    let bytes = Encoder::encode(&make_image(4, 4, 1, 8), &EncodeOptions::default()).unwrap();
    for output in [
        OutputFormat::Interleaved8 {
            channels: std::num::NonZeroUsize::new(usize::MAX).unwrap(),
        },
        OutputFormat::Gray8 {
            channel: usize::MAX,
        },
        OutputFormat::Rgba8 {
            alpha: AlphaMode::FromComponent(usize::MAX),
        },
    ] {
        let opts = DecodeOptions {
            output,
            ..Default::default()
        };
        assert_eq!(
            Decoder::decode_to_u8(&bytes, opts).map(|_| ()),
            Err(Error::ComponentCountMismatch)
        );
        assert_eq!(
            Decoder::decode_into_u8(&bytes, &opts, &mut []).map(|_| ()),
            Err(Error::ComponentCountMismatch)
        );
    }
}

#[test]
fn encode_with_large_image_offset() {
    // A small image far from the reference-grid origin must encode without
    // sizing buffers from the empty area before it, and round-trip.
    let mut image = make_image(16, 8, 1, 8);
    image.x0 = 1 << 30;
    image.y0 = (1 << 30) + 3;
    for format in [Format::J2k, Format::Jp2] {
        let bytes = Encoder::encode(
            &image,
            &EncodeOptions {
                format,
                ..Default::default()
            },
        )
        .unwrap();
        let decoded = Decoder::new(format).unwrap().decode_slice(&bytes).unwrap();
        assert_eq!((decoded.x0, decoded.y0), (image.x0, image.y0));
        assert_eq!(decoded.components[0].data, image.components[0].data);
    }
    // Beyond i32 coordinates the tile coder cannot work at all.
    let mut image = make_image(16, 8, 1, 8);
    image.x0 = i32::MAX as u32 - 4;
    assert_eq!(
        Encoder::encode(&image, &EncodeOptions::default()),
        Err(Error::InvalidImage)
    );
}
