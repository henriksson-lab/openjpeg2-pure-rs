// Parallel-array index loops (orig vs decoded) read clearest as range loops here.
#![allow(clippy::needless_range_loop)]
//! Exercises the clean `api::{Decoder, Encoder, Format, Image}` facade.

use openjp2::{
    AlphaMode, ColorSpace, Decoder, Encoder, ExpectedImage, Format, Image, ImageComponent,
    OutputFormat, Upsampling,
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

    let bytes = Encoder::new().encode(&image).expect("encode via facade");
    assert!(!bytes.is_empty());
    assert_eq!(Format::detect(&bytes), Some(Format::J2k));

    let decoded = Decoder::new()
        .format(Format::J2k)
        .decode(&bytes)
        .expect("decode via facade");

    assert_eq!(decoded.components.len(), 1);
    let got = &decoded.components[0].data;
    assert_eq!(got.len(), orig.len());
    let diff = orig.iter().zip(got).filter(|(a, b)| (*a) != *b).count();
    assert_eq!(diff, 0, "{diff} lossless mismatches through the facade");
}

#[test]
fn facade_lossless_roundtrip_rgb() {
    let image = make_image(24, 24, 3, 8);
    let orig: Vec<Vec<i32>> = image.components.iter().map(|c| c.data.as_i32().unwrap().to_vec()).collect();

    let bytes = Encoder::new()
        .mct(true)
        .encode(&image)
        .expect("encode via facade");
    let decoded = Decoder::new().decode(&bytes).expect("decode via facade");

    assert_eq!(decoded.components.len(), 3);
    for c in 0..3 {
        let got = &decoded.components[c].data;
        let diff = orig[c].iter().zip(got).filter(|(a, b)| i64::from(**a) != *b).count();
        assert_eq!(diff, 0, "comp {c}: {diff} mismatches through the facade");
    }
}

#[test]
fn facade_packed_decode() {
    let image =
        Image::from_interleaved_u8(2, 1, ColorSpace::Srgb, 3, &[10, 20, 30, 40, 50, 60]).unwrap();
    let bytes = Encoder::new().encode(&image).unwrap();
    let decoded = Decoder::new()
        .format(Format::J2k)
        .threads(0)
        .upsampling(Upsampling::Nearest)
        .decode_to_u8(
            &bytes,
            OutputFormat::Interleaved8 {
                channels: NonZeroUsize::new(3).unwrap(),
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
    let bytes = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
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
    Decoder::new().format(Format::Jp2).decode(data)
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
fn jp2_palette_respects_channel_order_and_direct_use() {
    let (indices, base) = index_jp2();
    let data = rewrite_jp2(
        &base,
        append_children(vec![
            pclr_box(),
            cmap_box(&[(0, 0, 0), (0, 1, 2), (0, 1, 1), (0, 1, 0)]),
        ]),
        &[],
    );
    let image = decode_jp2(&data).unwrap();
    assert_eq!(image.components[0].data, indices);
    for (i, column) in [2, 1, 0].into_iter().enumerate() {
        let expected: Vec<i32> = indices.iter().map(|&k| i32::from(PALETTE[k as usize][column])).collect();
        assert_eq!(image.components[i + 1].data, expected);
    }
}

#[test]
fn jp2_palette_counts_source_and_expanded_planes_against_limit() {
    let image = Image::from_interleaved_u8(256, 256, ColorSpace::Greyscale, 1, &vec![1; 256 * 256]).unwrap();
    let base = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let data = rewrite_jp2(
        &base,
        append_children(vec![pclr_box(), cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 2)])]),
        &[],
    );
    // Each plane needs 256 KiB. The index plane stays live until all three
    // output planes have been filled.
    let limited = Decoder::new().max_memory(900 * 1024);
    assert!(matches!(limited.decode(&data), Err(Error::ResourceExhausted(_))));
    assert_eq!(limited.components(&[0]).decode(&data).unwrap().components, image.components);
    assert_eq!(Decoder::new().max_memory(2 << 20).decode(&data).unwrap().components.len(), 3);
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
fn jp2_palette_clamps_wide_indices_before_narrowing() {
    let plane = ImageComponent::new_i64(8, 4, 33, false, vec![1i64 << 32; 32]).unwrap();
    let image = Image::new(8, 4, ColorSpace::Greyscale, vec![plane]).unwrap();
    let base = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let data = rewrite_jp2(
        &base,
        append_children(vec![
            pclr_box(),
            cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 2)]),
        ]),
        &[],
    );
    let decoded = decode_jp2(&data).unwrap();
    assert_eq!(decoded.components.len(), 3);
    for (plane, v) in decoded.components.iter().zip(PALETTE[3]) {
        assert_eq!(plane.data, vec![i32::from(v); 32]);
    }
}

#[test]
fn jp2_cdef_preserves_opacity_across_color_swaps() {
    use openjp2::ChannelType;
    let image = make_image(16, 8, 2, 8);
    let base = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let alpha = (0, 1, 0);
    let gray = (1, 0, 1);
    for entries in [[alpha, gray], [gray, alpha]] {
        let data = rewrite_jp2(&base, append_children(vec![cdef_box(&entries)]), &[]);
        let decoded = decode_jp2(&data).unwrap();
        assert_eq!(decoded.components[0].data, image.components[1].data);
        assert_eq!(decoded.components[0].channel_type, ChannelType::Color);
        assert_eq!(decoded.components[1].data, image.components[0].data);
        assert_eq!(decoded.components[1].channel_type, ChannelType::Opacity);
    }
}

#[test]
fn jp2_cdef_swaps_and_validates_channels() {
    let image = make_image(16, 8, 3, 8);
    let base = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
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
    let j2k = Encoder::new().encode(&make_image(16, 16, 3, 8)).unwrap();
    for data in [&base, &palette, &j2k] {
        let format = Format::detect(data).unwrap();
        // Under Miri only sample a handful of cut points / positions.
        let step = if cfg!(miri) { data.len() / 6 + 1 } else { 1 };
        let decoder = Decoder::new().format(format);
        for cut in (0..data.len()).step_by(step) {
            let _ = decoder.decode(&data[..cut]);
            let _ = decoder.inspect(&data[..cut]);
        }
        // Deterministic single-byte corruption of the headers.
        let pos_step = if cfg!(miri) { 37 } else { 1 };
        for pos in (0..data.len().min(160)).step_by(pos_step) {
            for v in [0x00, 0xff, 0x80] {
                let mut d = data.to_vec();
                d[pos] = v;
                let _ = decoder.decode(&d);
            }
        }
    }
    assert!(decode_jp2(&base[..base.len() / 2]).is_err());
}

#[test]
fn decoder_is_reusable_across_calls() {
    let (_, base) = index_jp2();
    let decoder = Decoder::new().format(Format::Jp2);
    let a = decoder.decode(&base).unwrap();
    assert!(decoder.decode(&base[..40]).is_err());
    let b = decoder.decode(&base).unwrap();
    assert_eq!(a, b);
}

fn is_invalid_parameter<T: std::fmt::Debug>(r: Result<T, Error>) -> bool {
    matches!(r, Err(Error::InvalidParameter(_)))
}

#[test]
fn invalid_decode_parameters_are_errors() {
    let bytes = Encoder::new().encode(&make_image(16, 16, 1, 8)).unwrap();
    let d = Decoder::new().format(Format::J2k);
    assert!(is_invalid_parameter(d.clone().reduce(33).decode(&bytes)));
    assert!(is_invalid_parameter(d.clone().reduce(31).decode(&bytes)));
    assert!(is_invalid_parameter(
        d.clone().region(10, 10, 10, 10).decode(&bytes)
    ));
    assert!(is_invalid_parameter(
        d.clone().region(0, 0, 0, 4).decode(&bytes)
    ));
    assert!(is_invalid_parameter(
        d.clone().region(u32::MAX, 0, 2, 2).decode(&bytes)
    ));
    assert!(is_invalid_parameter(
        d.clone().threads(usize::MAX).decode(&bytes)
    ));
    assert!(is_invalid_parameter(
        d.clone()
            .threads(usize::MAX)
            .decode_to_u8(&bytes, OutputFormat::Gray8 { channel: 0 })
    ));
    assert!(is_invalid_parameter(
        d.decode_to_u8(&bytes, OutputFormat::Gray8 { channel: 5 })
    ));
}

#[test]
fn invalid_encode_parameters_are_errors() {
    let image = make_image(16, 16, 1, 8);
    let enc = |e: Encoder| e.encode(&image);
    assert!(is_invalid_parameter(enc(
        Encoder::new().quality_layers(&[0.0; 101])
    )));
    for bad in [f32::NAN, f32::INFINITY, -1.0] {
        assert!(is_invalid_parameter(enc(
            Encoder::new().quality_layers(&[bad])
        )));
    }
    for n in [0, 34, u32::MAX] {
        assert!(is_invalid_parameter(enc(Encoder::new().resolutions(n))));
    }
    // Too many resolutions for a 16x16 image: rejected by the codec.
    assert!(enc(Encoder::new().resolutions(33)).is_err());
    assert!(is_invalid_parameter(
        enc(Encoder::new().threads(usize::MAX))
    ));
    assert!(is_invalid_parameter(enc(
        Encoder::new().format(Format::Auto)
    )));
    // Empty rates = one lossless layer; several decreasing layers work.
    assert!(enc(Encoder::new().quality_layers(&[])).is_ok());
    assert!(enc(Encoder::new().quality_layers(&[20.0, 10.0, 0.0])).is_ok());
}

#[test]
fn invalid_encode_images_are_errors() {
    let base = make_image(16, 16, 1, 8);
    let with = |f: &dyn Fn(&mut Image)| {
        let mut im = base.clone();
        f(&mut im);
        Encoder::new().encode(&im)
    };
    let invalid = |r: Result<Vec<u8>, Error>| matches!(r, Err(Error::InvalidImage(_)));
    assert!(invalid(with(&|im| im.components[0].precision = 0)));
    // T.800 Table A.11: at most 38 bits per sample.
    for prec in [39, 64] {
        assert!(invalid(with(&|im| im.components[0].precision = prec)));
    }
    assert!(invalid(with(&|im| im.components[0].dx = 0)));
    assert!(invalid(with(&|im| im.components[0].data.as_i32_mut().unwrap()[3] = 256)));
    assert!(invalid(with(&|im| im.components[0].data.as_i32_mut().unwrap()[3] = -1)));
    assert!(invalid(with(&|im| im.width = 17)));
    assert!(invalid(with(&|im| im.x0 = u32::MAX)));
    assert!(invalid(with(&|im| im.components[0].data.as_i32_mut().unwrap().truncate(10))));
    assert!(invalid(with(&|im| im.components.clear())));
    // A sub-sampled component must have exactly the sub-sampled extent.
    assert!(invalid(with(&|im| {
        im.components[0].dx = 2;
    })));
    let ok = with(&|im| {
        let c = &mut im.components[0];
        c.dx = 2;
        c.width = 8;
        c.data = vec![1; 8 * 16].into();
    });
    assert!(ok.is_ok());

    assert!(matches!(
        Image::from_interleaved_u8(u32::MAX, u32::MAX, ColorSpace::Srgb, 4, &[]),
        Err(Error::ResourceExhausted(_))
    ));
    assert!(matches!(
        Image::from_interleaved_u8(1, 1, ColorSpace::Srgb, 0, &[]),
        Err(Error::InvalidImage(_))
    ));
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
        let bytes = Encoder::new().encode(&image).unwrap();
        let decoded = Decoder::new().decode(&bytes).unwrap();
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
    let decoded = Decoder::new()
        .expect_image(
            ExpectedImage::new()
                .with_width(8)
                .with_height(4)
                .with_components(3),
        )
        .decode_to_u8(&data, rgb)
        .expect("palette JP2 packs to RGB");
    let want: Vec<u8> = idx.iter().flat_map(|&k| PALETTE[k as usize]).collect();
    assert_eq!(decoded.pixels, want);

    let mut buf = vec![0u8; want.len()];
    Decoder::new().decode_into_u8(&data, rgb, &mut buf).unwrap();
    assert_eq!(buf, want);

    // A fourth channel does not exist after palette expansion.
    assert!(is_invalid_parameter(
        Decoder::new().decode_to_u8(&data, OutputFormat::Gray8 { channel: 3 })
    ));
}

#[test]
fn packed_decode_rejects_huge_channel_counts() {
    let bytes = Encoder::new().encode(&make_image(4, 4, 1, 8)).unwrap();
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
        let d = Decoder::new();
        assert!(is_invalid_parameter(d.decode_to_u8(&bytes, output)));
        assert!(is_invalid_parameter(d.decode_into_u8(
            &bytes,
            output,
            &mut []
        )));
    }
}

#[test]
fn encode_with_large_image_offset() {
    // A small image far from the reference-grid origin must encode without
    // sizing buffers from the empty area before it, and round-trip.
    let image = make_image(16, 8, 1, 8).with_origin(1 << 30, (1 << 30) + 3);
    for format in [Format::J2k, Format::Jp2] {
        let bytes = Encoder::new().format(format).encode(&image).unwrap();
        let decoded = Decoder::new().decode(&bytes).unwrap();
        assert_eq!((decoded.x0, decoded.y0), (image.x0, image.y0));
        assert_eq!(decoded.components[0].data, image.components[0].data);
    }
    // Coordinates up to 2^32 - 1 (T.800 Table A.9) encode; one past the
    // end of the grid is an image error.
    for (x0, y0) in [(i32::MAX as u32 - 4, 0), (u32::MAX - 16, u32::MAX - 8)] {
        let image = make_image(16, 8, 1, 8).with_origin(x0, y0);
        let bytes = Encoder::new().encode(&image).unwrap();
        assert_eq!(
            Decoder::new().decode(&bytes).unwrap().components,
            image.components
        );
    }
    let image = make_image(16, 8, 1, 8).with_origin(u32::MAX - 15, 0);
    let r = Encoder::new().encode(&image);
    assert!(matches!(r, Err(Error::InvalidImage(_))), "{r:?}");
}

/// The documented nearest-neighbour packing of decoded planes: pixel `x`
/// (reference grid) takes sample `floor(x / dx) - ceil(x0 / dx)`, clamped.
fn ref_upsample(img: &Image, k: usize) -> Vec<u8> {
    let c = &img.components[k];
    let (w, h) = (img.width, img.height);
    let mut out = Vec::new();
    for y in img.y0..img.y0 + h {
        let r = (y / c.dy)
            .saturating_sub(img.y0.div_ceil(c.dy))
            .min(c.height - 1);
        for x in img.x0..img.x0 + w {
            let q = (x / c.dx)
                .saturating_sub(img.x0.div_ceil(c.dx))
                .min(c.width - 1);
            out.push(c.data.as_i32().unwrap()[(r * c.width + q) as usize].clamp(0, 255) as u8);
        }
    }
    out
}

#[test]
fn packed_output_upsamples_odd_sizes_and_origins() {
    // Odd-sized 4:2:0 and 3x1 sub-sampled images at non-aligned origins, as
    // packed output (all components and each one alone) at every reduce
    // level, whole and with a region.
    for (w, h, x0, y0, dx, dy) in [(5, 5, 0, 0, 2, 2), (7, 3, 1, 3, 2, 2), (11, 4, 5, 2, 3, 1)] {
        let comp = |cw: u32, ch: u32, c: u32| {
            let data = (0..cw * ch)
                .map(|i| pattern(i % cw, i / cw, c, 8))
                .collect();
            ImageComponent::new(cw, ch, 8, false, data).unwrap()
        };
        let sub = |d: u32, o: u32, n: u32| (o + n).div_ceil(d) - o.div_ceil(d);
        let (cw, ch) = (sub(dx, x0, w), sub(dy, y0, h));
        let image = Image::new(
            w,
            h,
            ColorSpace::Sycc,
            vec![
                comp(w, h, 0),
                comp(cw, ch, 1).with_subsampling(dx, dy),
                comp(cw, ch, 2).with_subsampling(dx, dy),
            ],
        )
        .unwrap()
        .with_origin(x0, y0);
        let bytes = Encoder::new().resolutions(2).encode(&image).unwrap();
        for reduce in 0..2 {
            for region in [None, Some((x0 + 1, y0 + 1, w - 1, h - 1))] {
                let mut d = Decoder::new().reduce(reduce);
                if let Some((x, y, rw, rh)) = region {
                    d = d.region(x, y, rw, rh);
                }
                let planes = d.decode(&bytes).unwrap();
                let three = d
                    .decode_to_u8(
                        &bytes,
                        OutputFormat::Interleaved8 {
                            channels: NonZeroUsize::new(3).unwrap(),
                        },
                    )
                    .unwrap();
                assert_eq!((three.width, three.height), (planes.width, planes.height));
                let refs: Vec<Vec<u8>> = (0..3).map(|k| ref_upsample(&planes, k)).collect();
                let want: Vec<u8> = (0..refs[0].len())
                    .flat_map(|i| refs.iter().map(move |r| r[i]))
                    .collect();
                assert_eq!(
                    three.pixels, want,
                    "{w}x{h}@({x0},{y0}) r{reduce} {region:?}"
                );
                for k in 1..3 {
                    let one = d
                        .decode_to_u8(&bytes, OutputFormat::Gray8 { channel: k })
                        .unwrap();
                    assert_eq!(one.pixels, refs[k]);
                }
            }
        }
    }
}

#[test]
fn public_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync + 'static>() {}
    assert_send_sync::<Decoder>();
    assert_send_sync::<Encoder>();
    assert_send_sync::<Image>();
    assert_send_sync::<ImageComponent>();
    assert_send_sync::<openjp2::ImageInfo>();
    assert_send_sync::<openjp2::DecodedImage>();
    assert_send_sync::<openjp2::DecodedImageInfo>();
    assert_send_sync::<OutputFormat>();
    assert_send_sync::<ExpectedImage>();
    assert_send_sync::<Error>();
    // Usable with `Box<dyn std::error::Error + Send + Sync>`.
    let _: Box<dyn std::error::Error + Send + Sync> = Box::new(Error::UnknownFormat);
}

#[test]
fn region_that_rounds_to_nothing_is_a_parameter_error() {
    let image = make_image(16, 16, 1, 8);
    let bytes = Encoder::new().resolutions(3).encode(&image).unwrap();
    // [1, 2) on the full grid is [1, 1) at reduce 2.
    let r = Decoder::new().reduce(2).region(1, 1, 1, 1).decode(&bytes);
    assert!(is_invalid_parameter(r), "empty reduced region");
    let r = Decoder::new()
        .reduce(2)
        .region(1, 1, 1, 1)
        .decode_to_u8(&bytes, OutputFormat::Gray8 { channel: 0 });
    assert!(is_invalid_parameter(r), "empty reduced region (packed)");
    // [0, 1) survives as one sample.
    let one = Decoder::new()
        .reduce(2)
        .region(0, 0, 1, 1)
        .decode(&bytes)
        .unwrap();
    assert_eq!((one.width, one.height), (1, 1));
}

#[test]
fn jp2_encode_rejects_unsignalable_channel_type() {
    let mut image = make_image(8, 8, 1, 8);
    image.color_space = ColorSpace::Greyscale;
    image.components[0].channel_type = openjp2::ChannelType::Unspecified;
    let r = Encoder::new().format(Format::Jp2).encode(&image);
    assert!(matches!(r, Err(Error::Unsupported(_))), "{r:?}");
    // A raw codestream carries no channel types: accepted.
    Encoder::new().encode(&image).unwrap();

    // With an opacity channel the writer signals extra components as
    // Unspecified, so that layout round-trips.
    let mut image = make_image(8, 8, 3, 8);
    let mut extra = image.components[0].clone();
    extra.channel_type = openjp2::ChannelType::Unspecified;
    let mut alpha = image.components[1].clone();
    alpha.channel_type = openjp2::ChannelType::Opacity;
    image.components.push(alpha);
    image.components.push(extra);
    let jp2 = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    assert_eq!(Decoder::new().decode(&jp2).unwrap(), image);
    // ... but not in a colour position.
    image.components[1].channel_type = openjp2::ChannelType::Unspecified;
    let r = Encoder::new().format(Format::Jp2).encode(&image);
    assert!(matches!(r, Err(Error::Unsupported(_))), "{r:?}");
}

#[test]
fn inspect_validates_but_ignores_threads() {
    let bytes = Encoder::new().encode(&make_image(8, 8, 1, 8)).unwrap();
    assert!(Decoder::new().threads(1024).inspect(&bytes).is_ok());
    assert!(is_invalid_parameter(
        Decoder::new().threads(1025).inspect(&bytes)
    ));
}

/// Region + reduce where the decoder picks whole-tile decoding: the moved tile
/// buffer has extra rows below the area, which must not leak into the image.
#[test]
fn region_with_reduce_on_tiny_offset_image() {
    for irreversible in [false, true] {
        let comp = ImageComponent::new(2, 3, 8, false, vec![10, 20, 30, 40, 50, 60]).unwrap();
        let img = Image::new(2, 3, ColorSpace::Greyscale, vec![comp])
            .unwrap()
            .with_origin(1, 2);
        let bytes = Encoder::new()
            .irreversible(irreversible)
            .resolutions(4)
            .tile_size(33, 29)
            .encode(&img)
            .unwrap();
        let out = Decoder::new()
            .reduce(1)
            .region(2, 2, 1, 2)
            .decode(&bytes)
            .unwrap();
        let c = &out.components[0];
        assert_eq!(c.data.len(), (c.width * c.height) as usize);
    }
}

fn gradient(w: u32, h: u32) -> Image {
    let data = (0..w * h).map(|i| ((i * 7) % 256) as i32).collect();
    Image::new(w, h, ColorSpace::Greyscale, vec![ImageComponent::new(w, h, 8, false, data).unwrap()]).unwrap()
}

#[test]
fn max_memory_generous_bound_changes_nothing() {
    let img = gradient(64, 48);
    let bytes = Encoder::new().tile_size(32, 32).encode(&img).unwrap();
    let plain = Decoder::new().decode(&bytes).unwrap();
    let bounded = Decoder::new().max_memory(64 << 20).decode(&bytes).unwrap();
    assert_eq!(plain, bounded);
    let region = Decoder::new().max_memory(64 << 20).reduce(1).region(8, 8, 40, 30).decode(&bytes);
    assert!(region.is_ok());
}

#[test]
fn max_memory_tight_bound_is_resource_exhausted() {
    let img = gradient(64, 48);
    let bytes = Encoder::new().encode(&img).unwrap();
    // The output planes alone need 64 * 48 * 4 bytes.
    let e = Decoder::new().max_memory(1000).decode(&bytes).unwrap_err();
    assert!(matches!(e, Error::ResourceExhausted(_)), "{e:?}");
    // Planes fit, but the tile's structures do not.
    let e = Decoder::new().max_memory(64 * 48 * 4 + 100).decode(&bytes).unwrap_err();
    assert!(matches!(e, Error::ResourceExhausted(_)), "{e:?}");
}

/// A tiny file whose header declares a 131 x 2^30 single-tile image: a small
/// region of it would make the decoder build code-block structures for the
/// whole tile (tens of gigabytes). The bound stops it before allocating.
#[test]
fn max_memory_stops_huge_declared_tile() {
    let img = gradient(131, 8);
    let mut bytes = Encoder::new().code_block_size(4, 4).encode(&img).unwrap();
    assert_eq!(&bytes[2..4], &[0xFF, 0x51]);
    for off in [12usize, 28] {
        bytes[off..off + 4].copy_from_slice(&(1u32 << 30).to_be_bytes());
    }
    let t = std::time::Instant::now();
    let e = Decoder::new()
        .max_memory(256 << 20)
        .region(0, 0, 131, 8)
        .decode(&bytes)
        .unwrap_err();
    assert!(matches!(e, Error::ResourceExhausted(_)), "{e:?}");
    assert!(e.to_string().contains("tile"), "per-tile check expected: {e}");
    assert!(t.elapsed() < std::time::Duration::from_secs(5));
}

/// A header declaring 16,384 2x2 tiles: the per-tile parameters alone
/// exceed a modest bound, so the decode is refused before any tile is read.
#[test]
fn max_memory_counts_declared_tiles() {
    let img = gradient(256, 256);
    let mut bytes = Encoder::new().encode(&img).unwrap();
    for off in [24usize, 28] {
        bytes[off..off + 4].copy_from_slice(&2u32.to_be_bytes());
    }
    // About 1.3 KB of parameters per declared tile.
    let e = Decoder::new().max_memory(16 << 20).decode(&bytes).unwrap_err();
    assert!(matches!(e, Error::ResourceExhausted(_)), "{e:?}");
    assert!(Decoder::new().max_memory(16 << 20).inspect(&bytes).is_ok());
}

#[test]
fn jpx_opacity_uses_mapped_channels_and_direct_depth() {
    use openjp2::ChannelType;
    let index = ImageComponent::new(8, 8, 8, false, vec![0; 64]).unwrap();
    let direct = ImageComponent::new(8, 8, 16, false, vec![0x1234; 64]).unwrap();
    let image = Image::new(8, 8, ColorSpace::Unknown, vec![index, direct]).unwrap();
    let base = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let file = |opct: &[u8]| rewrite_jp2(
        &base,
        append_children(vec![
            pclr_box(),
            cmap_box(&[(0, 1, 0), (0, 1, 1), (0, 1, 2), (1, 0, 0)]),
        ]),
        &[jp2_box(b"jplh", &jp2_box(b"opct", opct))],
    );
    let alpha = decode_jp2(&file(&[0])).unwrap();
    assert_eq!(alpha.components[3].channel_type, ChannelType::Opacity);
    let keyed = decode_jp2(&file(&[2, 4, 10, 20, 30, 0x12, 0x34])).unwrap();
    assert_eq!(keyed.components[4].data, vec![0; 64]);
}

#[test]
fn jpx_chroma_key_replaces_inherited_channel_definitions() {
    use openjp2::ChannelType;
    let mut image = make_image(8, 8, 4, 8);
    image.color_space = ColorSpace::Srgb;
    image.components[3].channel_type = ChannelType::Opacity;
    let base = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let layer = jp2_box(b"jplh", &jp2_box(b"opct", &[2, 4, 1, 2, 3, 4]));
    let file = rewrite_jp2(&base, <[u8]>::to_vec, &[layer]);
    for apply in [false, true] {
        let out = Decoder::new().apply_chroma_key(apply).decode(&file).unwrap();
        assert_eq!(out.components.len(), 4 + usize::from(apply));
        assert!(out.components[..4].iter().all(|c| c.channel_type == ChannelType::Color));
        if apply {
            assert_eq!(out.components[4].channel_type, ChannelType::Opacity);
        }
    }
}

#[test]
fn jpx_opacity_follows_first_layer_registration() {
    let (_, base) = index_jp2();
    let stream = top_level_boxes(&base).into_iter().find(|(t, _)| t == b"jp2c").unwrap().1;
    for (refs, selected) in [(vec![], Some(0)), (vec![1], Some(1)), (vec![0, 1], None)] {
        let mut layer = jp2_box(b"opct", &[2, 1, 0]);
        if !refs.is_empty() {
            let mut registration = vec![0, 1, 0, 1];
            for index in refs {
                registration.extend([0, index, 1, 1, 0, 0]);
            }
            layer.extend(jp2_box(b"creg", &registration));
        }
        let file = rewrite_jp2(&base, <[u8]>::to_vec, &[jp2_box(b"jplh", &layer), stream.clone()]);
        for i in [0, 1] {
            let decoder = Decoder::new().codestream(i);
            let applies = Some(i) == selected;
            assert_eq!(decoder.inspect(&file).unwrap().chroma_key.is_some(), applies);
            assert_eq!(decoder.decode(&file).unwrap().components.len(), 1 + usize::from(applies));
        }
    }
}

#[test]
fn max_memory_counts_only_materialized_output_planes() {
    // Each plane needs 1 MiB. The limit fits one plane and tile bookkeeping.
    let planes = (0..3)
        .map(|v| ImageComponent::new(512, 512, 8, false, vec![v; 512 * 512]).unwrap())
        .collect();
    let img = Image::new(512, 512, ColorSpace::Srgb, planes).unwrap();
    let dec = Decoder::new().max_memory(2 << 20);
    for enc in [Encoder::new(), Encoder::new().format(Format::Jp2).tile_size(256, 256)] {
        let data = enc.encode(&img).unwrap();
        assert!(matches!(dec.decode(&data), Err(Error::ResourceExhausted(_))));
        let selected = dec.clone().components(&[1]).decode(&data).unwrap();
        assert_eq!(selected.components, img.components[1..2]);
    }
}

#[test]
fn max_memory_selection_distinguishes_wide_and_reconstructed_planes() {
    // Five wide output planes require 2.5 MiB. Independent decoding only
    // allocates one, even when the tile uses 64-bit arithmetic.
    let plane = ImageComponent::new_i64(256, 256, 32, false, vec![1 << 31; 256 * 256]).unwrap();
    let wide = Image::new(256, 256, ColorSpace::Unknown, vec![plane; 5]).unwrap();
    let bytes = Encoder::new().tile_size(128, 128).encode(&wide).unwrap();
    let dec = Decoder::new().components(&[3]).max_memory(2 << 20);
    assert_eq!(dec.decode(&bytes).unwrap().components, wide.components[3..4]);

    // A Part 2 dependency transform materializes all reconstructed planes
    // before selection. Check the header-stage rejection.
    let c = ImageComponent::new(256, 256, 8, false, vec![128; 256 * 256]).unwrap();
    let img = Image::new(256, 256, ColorSpace::Unknown, vec![c; 5]).unwrap();
    let p2 = openjp2::Part2::new()
        .component_transform(openjp2::ComponentTransform::Dependency(vec![0.0; 10]));
    let bytes = Encoder::new().part2(Some(p2)).encode(&img).unwrap();
    let err = dec.max_memory(1 << 20).decode(&bytes).unwrap_err();
    assert!(matches!(err, Error::ResourceExhausted(ref msg) if msg.contains("decoding needs at least")), "{err}");
}
