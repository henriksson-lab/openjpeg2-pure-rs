//! Unit tests for the public API module (packing internals plus end-to-end
//! decoder/encoder behaviour that needs crate-private access).

use super::*;
use core::num::NonZeroUsize;

fn nz(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}

/// `validate_packing` against the header components of `img`.
fn vp(img: &opj_image, out: &OutputFormat) -> Result<()> {
    let (width, height) = image_dims(img)?;
    let area = Area {
        x0: img.x0,
        y0: img.y0,
        width,
        height,
    };
    let comps: Vec<CompGeom> = img.comps_storage.iter().map(CompGeom::of).collect();
    validate_packing(area, &comps, out)
}

/// Build a synthetic decoded image. `comps` = (comp_w, comp_h, data).
fn mk_image(w: u32, h: u32, comps: Vec<(u32, u32, Vec<i32>)>) -> opj_image {
    let mut img = opj_image {
        x1: w,
        y1: h,
        numcomps: comps.len() as u32,
        ..Default::default()
    };
    img.comps_storage = comps
        .into_iter()
        .map(|(cw, ch, data)| opj_image_comp {
            w: cw,
            h: ch,
            dx: w / cw,
            dy: h / ch,
            prec: 8,
            data_storage: data,
            ..Default::default()
        })
        .collect();
    img
}

fn gray(w: u32, h: u32, f: impl Fn(u32) -> i32) -> Image {
    let data = (0..w * h).map(f).collect();
    Image::new(
        w,
        h,
        ColorSpace::Greyscale,
        vec![ImageComponent::new(w, h, 8, false, data).unwrap()],
    )
    .unwrap()
}

fn rgb(w: u32, h: u32) -> Image {
    let comps = (0..3)
        .map(|c| {
            let data = (0..w * h)
                .map(|i| ((i * 7 + c * 50) % 256) as i32)
                .collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    Image::new(w, h, ColorSpace::Srgb, comps).unwrap()
}

#[test]
fn interleaved8_4x4x4_direct() {
    // 2x2 image, three full-res components -> direct interleave.
    let img = mk_image(
        2,
        2,
        vec![
            (2, 2, vec![10, 20, 30, 40]),
            (2, 2, vec![11, 21, 31, 41]),
            (2, 2, vec![12, 22, 32, 42]),
        ],
    );
    let out_fmt = OutputFormat::Interleaved8 { channels: nz(3) };
    let mut out = vec![0u8; 2 * 2 * 3];
    pack(&img, &out_fmt, &mut out).unwrap();
    assert_eq!(out, vec![10, 11, 12, 20, 21, 22, 30, 31, 32, 40, 41, 42]);
}

#[test]
fn interleaved8_422_nearest_upsampling() {
    // 4x2 image: full-res luma, 2x2 chroma (dx=2) -> horizontal replication.
    let y = vec![0, 1, 2, 3, 4, 5, 6, 7]; // 4x2
    let cb = vec![100, 101, 110, 111]; // 2x2
    let cr = vec![200, 201, 210, 211]; // 2x2
    let img = mk_image(4, 2, vec![(4, 2, y), (2, 2, cb), (2, 2, cr)]);
    let mut out = vec![0u8; 4 * 2 * 3];
    pack(
        &img,
        &OutputFormat::Interleaved8 { channels: nz(3) },
        &mut out,
    )
    .unwrap();
    // row 0: x=0,1 share cb/cr[0]=100/200; x=2,3 share cb/cr[1]=101/201
    assert_eq!(&out[0..3], &[0, 100, 200]);
    assert_eq!(&out[3..6], &[1, 100, 200]);
    assert_eq!(&out[6..9], &[2, 101, 201]);
    assert_eq!(&out[9..12], &[3, 101, 201]);
    // row 1: cb/cr[2]=110/210, cb/cr[3]=111/211
    assert_eq!(&out[12..15], &[4, 110, 210]);
    assert_eq!(&out[15..18], &[5, 110, 210]);
    assert_eq!(&out[18..21], &[6, 111, 211]);
    assert_eq!(&out[21..24], &[7, 111, 211]);
}

#[test]
fn gray8_selects_channel_and_upsamples() {
    // Gray8{channel:1} on a subsampled chroma component.
    let img = mk_image(4, 1, vec![(4, 1, vec![0, 1, 2, 3]), (2, 1, vec![50, 60])]);
    let mut out = vec![0u8; 4];
    pack(&img, &OutputFormat::Gray8 { channel: 1 }, &mut out).unwrap();
    assert_eq!(out, vec![50, 50, 60, 60]);
}

#[test]
fn rgba8_opaque_and_from_component() {
    let img = mk_image(
        1,
        2,
        vec![
            (1, 2, vec![10, 40]),
            (1, 2, vec![11, 41]),
            (1, 2, vec![12, 42]),
            (1, 2, vec![13, 43]),
        ],
    );
    let mut out = vec![0u8; 8];
    pack(
        &img,
        &OutputFormat::Rgba8 {
            alpha: AlphaMode::Opaque,
        },
        &mut out,
    )
    .unwrap();
    assert_eq!(out, vec![10, 11, 12, 0xFF, 40, 41, 42, 0xFF]);

    let mut out2 = vec![0u8; 8];
    pack(
        &img,
        &OutputFormat::Rgba8 {
            alpha: AlphaMode::FromComponent(3),
        },
        &mut out2,
    )
    .unwrap();
    assert_eq!(out2, vec![10, 11, 12, 13, 40, 41, 42, 43]);
}

#[test]
fn clamp_to_u8() {
    let img = mk_image(3, 1, vec![(3, 1, vec![-5, 300, 128])]);
    let mut out = vec![0u8; 3];
    pack(&img, &OutputFormat::Gray8 { channel: 0 }, &mut out).unwrap();
    assert_eq!(out, vec![0, 255, 128]);
}

#[test]
fn subsampling_guard_rejects_inconsistent_geometry() {
    // comp wider than the image -> rejected.
    let img = mk_image(4, 1, vec![(5, 1, vec![0; 5])]);
    assert!(matches!(
        vp(&img, &OutputFormat::Gray8 { channel: 0 }),
        Err(Error::Unsupported(_))
    ));
    // 2 samples at dx = 1 cannot span 3 pixels.
    let mut img2 = mk_image(3, 1, vec![(2, 1, vec![0, 1])]);
    assert!(matches!(
        vp(&img2, &OutputFormat::Gray8 { channel: 0 }),
        Err(Error::Unsupported(_))
    ));
    // ... but at dx = 2 they do (odd width, ceil(3 / 2) = 2).
    img2.comps_storage[0].dx = 2;
    let mut out = [0u8; 3];
    pack(&img2, &OutputFormat::Gray8 { channel: 0 }, &mut out).unwrap();
    assert_eq!(out, [0, 0, 1]);
}

#[test]
fn upsampling_follows_subsampling_factor_and_origin() {
    // 6 pixels, dx = 4: samples sit at x = 0 and 4.
    let mut img = mk_image(6, 1, vec![(2, 1, vec![10, 20])]);
    img.comps_storage[0].dx = 4;
    let mut out = [0u8; 6];
    pack(&img, &OutputFormat::Gray8 { channel: 0 }, &mut out).unwrap();
    assert_eq!(out, [10, 10, 10, 10, 20, 20]);
    // Area [1, 6) x [1, 4), dx = dy = 2: sample columns at x = 2, 4 and rows
    // at y = 2; pixel x = 1 / y = 1 precede the first sample and take it.
    let mut img = mk_image(5, 3, vec![(2, 1, vec![1, 2])]);
    img.x0 = 1;
    img.y0 = 1;
    img.x1 = 6;
    img.y1 = 4;
    img.comps_storage[0].dx = 2;
    img.comps_storage[0].dy = 2;
    let mut out = [0u8; 15];
    pack(&img, &OutputFormat::Gray8 { channel: 0 }, &mut out).unwrap();
    assert_eq!(out, [1, 1, 1, 2, 2, 1, 1, 1, 2, 2, 1, 1, 1, 2, 2]);
}

#[test]
fn component_count_guard() {
    let img = mk_image(2, 2, vec![(2, 2, vec![0; 4])]);
    let missing = |r: Result<()>| matches!(r, Err(Error::InvalidParameter(_)));
    assert!(missing(vp(
        &img,
        &OutputFormat::Interleaved8 { channels: nz(3) }
    )));
    assert!(missing(vp(
        &img,
        &OutputFormat::Rgba8 {
            alpha: AlphaMode::Opaque
        }
    )));
    // Huge channel counts / indices are rejected without allocating.
    assert!(missing(vp(
        &img,
        &OutputFormat::Interleaved8 {
            channels: nz(usize::MAX)
        }
    )));
    let img3 = mk_image(1, 1, vec![(1, 1, vec![0]); 3]);
    assert!(missing(vp(
        &img3,
        &OutputFormat::Rgba8 {
            alpha: AlphaMode::FromComponent(usize::MAX)
        }
    )));
}

#[test]
fn expected_validation() {
    let all = ExpectedImage {
        width: Some(4),
        height: Some(3),
        components: Some(1),
    };
    assert!(validate_expected(4, 3, 1, &ExpectedImage::default()).is_ok());
    assert!(validate_expected(4, 3, 1, &all).is_ok());
    let wrong_w = ExpectedImage {
        width: Some(5),
        ..Default::default()
    };
    assert_eq!(
        validate_expected(4, 3, 1, &wrong_w),
        Err(Error::UnexpectedImage("expected width 5, found 4".into()))
    );
    assert!(matches!(
        validate_expected(4, 3, 2, &all),
        Err(Error::UnexpectedImage(_))
    ));
}

#[test]
fn output_channels() {
    assert_eq!(OutputFormat::Gray8 { channel: 0 }.channels(), 1);
    assert_eq!(OutputFormat::Interleaved8 { channels: nz(3) }.channels(), 3);
    assert_eq!(
        OutputFormat::Rgba8 {
            alpha: AlphaMode::Opaque
        }
        .channels(),
        4
    );
}

#[test]
fn inspect_tolerates_cod_length_that_consumes_next_marker_prefix() {
    // Produced by dicom-toolkit-jpeg2000 0.5 for a 1x1 RGB lossless
    // codestream. Its COD marker declares one byte more than its actual
    // payload, so strict marker reading consumes the following QCD marker's
    // 0xff prefix and fails with HeaderReadFailed.
    let data = [
        0xff, 0x4f, 0xff, 0x51, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00,
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x07, 0x01, 0x01,
        0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0xff, 0x52, 0x00, 0x0d, 0x00, 0x00, 0x00, 0x01, 0x01,
        0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x20, 0x40, 0xff, 0x90, 0x00, 0x0a,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x1f, 0x00, 0x01, 0xff, 0x93, 0xdf, 0x68, 0x18, 0x08, 0x1f,
        0xff, 0xc3, 0xe4, 0x04, 0x02, 0xff, 0xc3, 0xe4, 0x06, 0x05, 0x7f, 0x00, 0xff, 0xd9,
    ];

    let info = Decoder::new().format(Format::J2k).inspect(&data).unwrap();
    assert_eq!(info.width, 1);
    assert_eq!(info.height, 1);
    assert_eq!(info.components.len(), 3);
}

#[test]
fn inspect_reports_resolutions_layers_tiles() {
    let image = gray(40, 30, |i| (i % 200) as i32).with_origin(5, 7);
    let bytes = Encoder::new()
        .resolutions(3)
        .quality_layers(&[30.0, 10.0, 0.0])
        .tile_size(16, 16)
        .encode(&image)
        .unwrap();
    let info = Decoder::new().inspect(&bytes).unwrap();
    assert_eq!((info.width, info.height, info.x0, info.y0), (40, 30, 5, 7));
    assert_eq!(info.num_resolutions, 3);
    assert_eq!(info.num_layers, 3);
    assert_eq!(
        info.tiles,
        TileGrid {
            x0: 5,
            y0: 7,
            width: 16,
            height: 16,
            columns: 3,
            rows: 2,
        }
    );
    assert_eq!(info.icc_profile, None);
    // The maximum reduce is num_resolutions - 1.
    let d = Decoder::new().reduce(info.num_resolutions - 1);
    assert_eq!(d.decode(&bytes).unwrap().width, 10);
    assert!(matches!(
        Decoder::new().reduce(info.num_resolutions).decode(&bytes),
        Err(Error::InvalidParameter(_))
    ));
}

#[test]
fn region_matches_full_decode_crop() {
    for levels in [1, 2, 3, 4] {
        for irreversible in [false, true] {
            check_region(levels, irreversible);
        }
    }
}

#[test]
fn native_resolution_uses_wavelet_samples_and_rounded_bounds() {
    let image = gray(17, 13, |i| ((i % 2) * 200) as i32);
    let data = Encoder::new().resolutions(3).encode(&image).unwrap();
    for (reduce, w, h) in [(1, 9, 7), (2, 5, 4)] {
        let im = Decoder::new().reduce(reduce).decode(&data).unwrap();
        assert_eq!((im.width, im.height), (w, h));
        let c = &im.components[0];
        assert_eq!((c.width, c.height), (w, h));
        assert_eq!(c.data, vec![100; (w * h) as usize]);
    }
    assert!(Decoder::new().reduce(32).decode(&data).is_err());
}

fn check_region(levels: u32, irreversible: bool) {
    let (width, height) = (65, 49);
    let image = gray(width, height, |i| (i % 251) as i32);
    let encoded = Encoder::new()
        .resolutions(levels)
        .irreversible(irreversible)
        .encode(&image)
        .unwrap();

    let full = Decoder::new().decode(&encoded).unwrap();
    for (x, y, w, h) in [
        (0, 0, 1, 1),
        (3, 2, 7, 5),
        (24, 21, 17, 15),
        (63, 45, 2, 4),
        (64, 48, 1, 1),
    ] {
        let region = Decoder::new()
            .format(Format::J2k)
            .region(x, y, w, h)
            .decode(&encoded)
            .unwrap();
        assert_eq!((region.width, region.height), (w, h));
        assert_eq!((region.x0, region.y0), (x, y));
        for row in 0..h {
            let start = ((y + row) * width + x) as usize;
            assert_eq!(
                &region.components[0].data.as_i32().unwrap()[(row * w) as usize..((row + 1) * w) as usize],
                &full.components[0].data.as_i32().unwrap()[start..start + w as usize],
                "levels={levels}, irreversible={irreversible}, rect={x},{y},{w},{h}, row={row}"
            );
        }
    }
}

/// A region combined with reduce equals the matching crop of the reduced
/// full decode, including for a shifted image origin and sub-sampled
/// components.
#[test]
fn region_with_reduce_matches_reduced_crop() {
    let (w, h) = (70u32, 52u32);
    let (ox, oy) = (3u32, 5u32);
    let comps = vec![
        ImageComponent::new(
            w,
            h,
            8,
            false,
            (0..w * h).map(|i| (i % 253) as i32).collect(),
        )
        .unwrap(),
        // dx = dy = 2 over [3, 73) x [5, 57): ceil(73/2) - ceil(3/2) = 35, 29 - 3 = 26.
        ImageComponent::new(
            35,
            26,
            8,
            false,
            (0..35 * 26).map(|i| i % 97).collect(),
        )
        .unwrap()
        .with_subsampling(2, 2),
    ];
    let image = Image::new(w, h, ColorSpace::Unknown, comps)
        .unwrap()
        .with_origin(ox, oy);
    for irreversible in [false, true] {
        let bytes = Encoder::new()
            .resolutions(4)
            .irreversible(irreversible)
            .encode(&image)
            .unwrap();
        for reduce in 0..4u32 {
            let full = Decoder::new().reduce(reduce).decode(&bytes).unwrap();
            for (x, y, rw, rh) in [
                (ox, oy, w, h),
                (ox + 1, oy + 2, 17, 9),
                (20, 23, 33, 21),
                (ox + w - 5, oy + h - 3, 5, 3),
                (40, 30, 1, 1),
            ] {
                let r = |v: u32| reduce_coord(v, reduce);
                let decoder = Decoder::new().reduce(reduce).region(x, y, rw, rh);
                // A region can be empty in a sub-sampled component at a
                // reduced resolution; that is rejected as a bad request.
                let empty = full.components.iter().any(|c| {
                    let d = c.dx;
                    r((x + rw).div_ceil(d)) == r(x.div_ceil(d))
                        || r((y + rh).div_ceil(d)) == r(y.div_ceil(d))
                });
                if empty {
                    assert!(matches!(decoder.decode(&bytes), Err(Error::InvalidParameter(_))));
                    continue;
                }
                let part = decoder.decode(&bytes).unwrap();
                assert_eq!((part.x0, part.y0), (r(x), r(y)));
                assert_eq!(
                    (part.width, part.height),
                    (r(x + rw) - r(x), r(y + rh) - r(y))
                );
                for (ci, (pc, fc)) in part.components.iter().zip(&full.components).enumerate() {
                    let d = fc.dx; // == dy
                                   // Component-grid bounds of the region and of the full image.
                    let cx0 = r(x.div_ceil(d));
                    let cy0 = r(y.div_ceil(d));
                    let fx0 = r(ox.div_ceil(d));
                    let fy0 = r(oy.div_ceil(d));
                    assert_eq!(
                        pc.width,
                        r((x + rw).div_ceil(d)) - cx0,
                        "comp {ci} width, reduce {reduce}"
                    );
                    assert_eq!(pc.height, r((y + rh).div_ceil(d)) - cy0);
                    for row in 0..pc.height {
                        let src = ((cy0 - fy0 + row) * fc.width + (cx0 - fx0)) as usize;
                        let dst = (row * pc.width) as usize;
                        assert_eq!(
                            &pc.data.as_i32().unwrap()[dst..dst + pc.width as usize],
                            &fc.data.as_i32().unwrap()[src..src + pc.width as usize],
                            "irr={irreversible} reduce={reduce} rect={x},{y},{rw},{rh} comp={ci} row={row}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn region_and_reduce_work_with_packed_output() {
    let image = rgb(48, 40);
    let bytes = Encoder::new().resolutions(3).encode(&image).unwrap();
    let planes = Decoder::new()
        .reduce(1)
        .region(8, 4, 30, 20)
        .decode(&bytes)
        .unwrap();
    let packed = Decoder::new()
        .reduce(1)
        .region(8, 4, 30, 20)
        .expect_image(ExpectedImage {
            width: Some(15),
            height: Some(10),
            components: Some(3),
        })
        .decode_to_u8(&bytes, OutputFormat::Interleaved8 { channels: nz(3) })
        .unwrap();
    assert_eq!((packed.width, packed.height), (15, 10));
    let want: Vec<u8> = (0..15 * 10)
        .flat_map(|i| planes.components.iter().map(move |c| c.data.as_i32().unwrap()[i] as u8))
        .collect();
    assert_eq!(packed.pixels, want);
    // Wrong expectations are reported before decoding.
    assert!(matches!(
        Decoder::new()
            .reduce(1)
            .expect_image(ExpectedImage {
                width: Some(48),
                ..Default::default()
            })
            .decode(&bytes),
        Err(Error::UnexpectedImage(_))
    ));
}

#[test]
fn invalid_regions_are_rejected() {
    let image = gray(16, 16, |i| i as i32 % 256).with_origin(4, 4);
    let bytes = Encoder::new().encode(&image).unwrap();
    for (x, y, w, h) in [
        (0, 0, 4, 4),        // before the origin
        (10, 10, 11, 1),     // past the right edge
        (4, 4, 0, 1),        // empty
        (u32::MAX, 4, 2, 2), // overflow
        (4, u32::MAX - 1, 1, 2),
    ] {
        assert!(
            matches!(
                Decoder::new().region(x, y, w, h).decode(&bytes),
                Err(Error::InvalidParameter(_))
            ),
            "{x},{y},{w},{h}"
        );
    }
    assert!(Decoder::new().region(4, 4, 16, 16).decode(&bytes).is_ok());
}

#[test]
fn layers_limit_quality() {
    let image = rgb(64, 64);
    let bytes = Encoder::new()
        .quality_layers(&[80.0, 20.0, 0.0])
        .encode(&image)
        .unwrap();
    let all = Decoder::new().decode(&bytes).unwrap();
    assert_eq!(all, Decoder::new().layers(3).decode(&bytes).unwrap());
    assert_eq!(all, Decoder::new().layers(99).decode(&bytes).unwrap());
    assert_eq!(all.components, image.components, "last layer is lossless");
    let err = |im: &Image| -> i64 {
        im.components
            .iter()
            .zip(&image.components)
            .flat_map(|(a, b)| a.data.iter().zip(&b.data))
            .map(|(a, b)| (a - b).abs())
            .sum()
    };
    let one = Decoder::new().layers(1).decode(&bytes).unwrap();
    let two = Decoder::new().layers(2).decode(&bytes).unwrap();
    assert!(err(&one) > err(&two), "{} vs {}", err(&one), err(&two));
    assert!(err(&two) > 0);
}

#[test]
fn component_selection() {
    let image = rgb(20, 12);
    let bytes = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let sel = Decoder::new().components(&[2, 0]).decode(&bytes).unwrap();
    assert_eq!(sel.components.len(), 2);
    assert_eq!(sel.components[0], image.components[2]);
    assert_eq!(sel.components[1], image.components[0]);
    let packed = Decoder::new()
        .components(&[1])
        .decode_to_u8(&bytes, OutputFormat::Gray8 { channel: 0 })
        .unwrap();
    let want: Vec<u8> = image.components[1].data.iter().map(|v| v as u8).collect();
    assert_eq!(packed.pixels, want);
    assert!(matches!(
        Decoder::new()
            .components(&[1])
            .decode_to_u8(&bytes, OutputFormat::Gray8 { channel: 1 }),
        Err(Error::InvalidParameter(_))
    ));
    // Empty selection = all components.
    assert_eq!(
        Decoder::new().components(&[]).decode(&bytes).unwrap(),
        Decoder::new().decode(&bytes).unwrap()
    );
    for bad in [&[3u16][..], &[0, 0], &[u16::MAX]] {
        assert!(
            matches!(
                Decoder::new().components(bad).decode(&bytes),
                Err(Error::InvalidParameter(_))
            ),
            "{bad:?}"
        );
    }
    // With a selection the colour transform is not inverted (as in C): the
    // samples are the transformed components.
    let mct = Encoder::new().mct(true).encode(&image).unwrap();
    assert!(Decoder::new().components(&[0]).decode(&mct).is_ok());
    let all = Decoder::new().components(&[0, 1, 2]).decode(&mct).unwrap();
    assert_eq!(all.components.len(), 3);
    assert_ne!(all.components, image.components);
}

#[test]
fn icc_profile_roundtrips_through_jp2() {
    let icc: Vec<u8> = (0..200u32).map(|i| (i * 13) as u8).collect();
    let image = rgb(8, 8).with_icc_profile(icc.clone());
    let jp2 = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    assert_eq!(
        Decoder::new().inspect(&jp2).unwrap().icc_profile,
        Some(icc.clone())
    );
    let decoded = Decoder::new().decode(&jp2).unwrap();
    assert_eq!(decoded.icc_profile, Some(icc));
    assert_eq!(decoded.components, image.components);
    // A raw codestream cannot carry it.
    let j2k = Encoder::new().encode(&image).unwrap();
    assert_eq!(Decoder::new().decode(&j2k).unwrap().icc_profile, None);
    // Empty profile is rejected.
    assert!(matches!(
        Encoder::new()
            .format(Format::Jp2)
            .encode(&rgb(8, 8).with_icc_profile(vec![])),
        Err(Error::InvalidImage(_))
    ));
}

#[test]
fn alpha_channel_roundtrips_through_jp2() {
    let mut image = rgb(8, 8);
    let alpha = ImageComponent::new(8, 8, 8, false, (0..64).map(|i| i * 4).collect())
        .unwrap()
        .with_channel_type(ChannelType::Opacity);
    image.components.push(alpha);
    let jp2 = Encoder::new().format(Format::Jp2).encode(&image).unwrap();
    let decoded = Decoder::new().decode(&jp2).unwrap();
    let types: Vec<ChannelType> = decoded.components.iter().map(|c| c.channel_type).collect();
    assert_eq!(
        types,
        [
            ChannelType::Color,
            ChannelType::Color,
            ChannelType::Color,
            ChannelType::Opacity
        ]
    );
    assert_eq!(decoded.components, image.components);

    // Layouts the JP2 writer cannot signal are errors, not silently dropped.
    let enc = |im: &Image| Encoder::new().format(Format::Jp2).encode(im);
    let mut two = image.clone();
    two.components[2].channel_type = ChannelType::Opacity;
    assert!(matches!(enc(&two), Err(Error::Unsupported(_))));
    let mut premul = image.clone();
    premul.components[3].channel_type = ChannelType::PremultipliedOpacity;
    assert!(matches!(enc(&premul), Err(Error::Unsupported(_))));
    let mut cmyk = image.clone();
    cmyk.color_space = ColorSpace::Cmyk;
    assert!(matches!(enc(&cmyk), Err(Error::Unsupported(_))));
    let mut first = image.clone();
    first.components[3].channel_type = ChannelType::Color;
    first.components[0].channel_type = ChannelType::Opacity;
    assert!(matches!(enc(&first), Err(Error::InvalidImage(_))));
    // Raw codestreams ignore channel types.
    assert!(Encoder::new().encode(&two).is_ok());
}

#[test]
fn encoder_options_are_validated() {
    let image = gray(32, 32, |i| (i % 256) as i32);
    let invalid = |e: Encoder| matches!(e.encode(&image), Err(Error::InvalidParameter(_)));
    for (w, h) in [(2, 64), (64, 2), (48, 64), (128, 64), (2048, 2), (64, 128)] {
        assert!(invalid(Encoder::new().code_block_size(w, h)), "{w}x{h}");
    }
    for (w, h) in [(4, 1024), (1024, 4), (16, 256), (32, 32)] {
        let bytes = Encoder::new().code_block_size(w, h).encode(&image).unwrap();
        assert_eq!(
            Decoder::new().decode(&bytes).unwrap().components,
            image.components
        );
    }
    assert!(invalid(Encoder::new().tile_size(0, 8)));
    assert!(invalid(Encoder::new().tile_size(8, u32::MAX)));
    assert!(invalid(Encoder::new().threads(1025)));
    assert!(invalid(Encoder::new().format(Format::Auto)));
    // Too many resolutions for the tile size: rejected by the codec, with
    // its diagnostic in the message.
    match Encoder::new().tile_size(8, 8).resolutions(5).encode(&image) {
        Err(Error::InvalidParameter(m)) => assert!(m.contains("resolution"), "{m}"),
        other => panic!("{other:?}"),
    }
    // The default resolution count adapts to the tile size.
    assert!(Encoder::new().tile_size(8, 8).encode(&image).is_ok());
}

#[test]
fn every_progression_roundtrips() {
    let image = rgb(33, 21);
    for p in [
        Progression::Lrcp,
        Progression::Rlcp,
        Progression::Rpcl,
        Progression::Pcrl,
        Progression::Cprl,
    ] {
        let bytes = Encoder::new()
            .progression(p)
            .tile_size(16, 16)
            .quality_layers(&[10.0, 0.0])
            .encode(&image)
            .unwrap();
        assert_eq!(
            Decoder::new().decode(&bytes).unwrap().components,
            image.components,
            "{p:?}"
        );
    }
}

#[test]
fn decode_errors_carry_codec_diagnostics() {
    let bytes = Encoder::new().encode(&gray(16, 16, |i| i as i32)).unwrap();
    match Decoder::new().decode(&bytes[..20]) {
        Err(Error::InvalidData(m)) => assert!(m.contains(": "), "no diagnostics in {m:?}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(Decoder::new().decode(&[1, 2, 3]), Err(Error::UnknownFormat));
    assert!(matches!(
        Decoder::new().format(Format::Jp2).decode(&bytes),
        Err(Error::InvalidData(_))
    ));
    assert!(matches!(
        Decoder::new().threads(5000).decode(&bytes),
        Err(Error::InvalidParameter(_))
    ));
}

// --- convert::ycbcr_to_rgb8_in_place ---

/// Independent transcription of the OpenSlide shim's `osr_write_ycbcr`,
/// used as the reference oracle for the convert helper.
fn shim_ycbcr(y: i32, cb: i32, cr: i32) -> [u8; 3] {
    let r = (1.402_f64 * f64::from(cr - 128)).round() as i32;
    let g_cb = (65536.0_f64 * (0.5 - 0.34414 * f64::from(cb - 128))).round() as i32;
    let g_cr = (65536.0_f64 * (-0.71414 * f64::from(cr - 128))).round() as i32;
    let g = (g_cb + g_cr) >> 16;
    let b = (1.772_f64 * f64::from(cb - 128)).round() as i32;
    let c = |v: i32| v.clamp(0, 255) as u8;
    [c(y + r), c(y + g), c(y + b)]
}

#[test]
fn convert_neutral_chroma_is_grayscale() {
    // cb == cr == 128 -> zero chroma -> R == G == B == clamp(y).
    for y in 0..256i32 {
        let mut px = [y as u8, 128, 128];
        convert::ycbcr_to_rgb8_in_place(
            &mut px,
            1,
            1,
            convert::YCbCrTransform::Bt601OpenSlideRounding,
        );
        let g = y.clamp(0, 255) as u8;
        assert_eq!(px, [g, g, g], "y={y}");
    }
}

#[test]
fn convert_known_anchors() {
    // Hand-computed against the shim formula.
    let cases = [
        (0i32, 128i32, 128i32, [0u8, 0, 0]),
        (255, 128, 128, [255, 255, 255]),
        (128, 128, 160, [173, 105, 128]),
    ];
    for (y, cb, cr, want) in cases {
        let mut px = [y as u8, cb as u8, cr as u8];
        convert::ycbcr_to_rgb8_in_place(
            &mut px,
            1,
            1,
            convert::YCbCrTransform::Bt601OpenSlideRounding,
        );
        assert_eq!(px, want, "y={y} cb={cb} cr={cr}");
    }
}

#[test]
fn convert_matches_shim_over_sweep() {
    // Dense sweep over cb/cr at several luma, vs the transcribed reference.
    let mut px = Vec::new();
    let mut refs = Vec::new();
    for &y in &[0i32, 40, 128, 200, 255] {
        for cb in 0..256i32 {
            for cr in 0..256i32 {
                px.extend_from_slice(&[y as u8, cb as u8, cr as u8]);
                refs.push(shim_ycbcr(y, cb, cr));
            }
        }
    }
    let px_len = px.len();
    convert::ycbcr_to_rgb8_in_place(
        &mut px,
        (px_len / 3) as u32,
        1,
        convert::YCbCrTransform::Bt601OpenSlideRounding,
    );
    for (i, want) in refs.iter().enumerate() {
        assert_eq!(&px[i * 3..i * 3 + 3], &want[..], "triple {i}");
    }
}

// --- end-to-end on a real fixture (skipped if testdata is absent) ---

#[test]
fn end_to_end_gray8_matches_raw_decode() {
    let path = "testdata/htj2k/kodim23_mono.j2c";
    let Ok(bytes) = std::fs::read(path) else {
        eprintln!("skip: {path} not present");
        return;
    };
    let decoder = Decoder::new();
    let info = decoder.inspect(&bytes).unwrap();
    let raw = decoder.decode(&bytes).unwrap();
    // Only meaningful when component 0 is full-resolution.
    if raw.components[0].width != info.width || raw.components[0].height != info.height {
        eprintln!("skip: component 0 is sub-sampled");
        return;
    }
    let gray8 = OutputFormat::Gray8 { channel: 0 };
    let decoded = decoder.decode_to_u8(&bytes, gray8).unwrap();
    assert_eq!(decoded.width, info.width);
    assert_eq!(decoded.height, info.height);
    let want: Vec<u8> = raw.components[0]
        .data
        .iter()
        .map(|v| v.clamp(0, 255) as u8)
        .collect();
    assert_eq!(decoded.pixels, want);

    // decode_into_u8 must produce identical bytes and reject a wrong length.
    let mut buf = vec![0u8; decoded.pixels.len()];
    decoder.decode_into_u8(&bytes, gray8, &mut buf).unwrap();
    assert_eq!(buf, decoded.pixels);
    let mut short = vec![0u8; decoded.pixels.len() - 1];
    assert_eq!(
        decoder.decode_into_u8(&bytes, gray8, &mut short),
        Err(Error::OutputBufferSize {
            expected: buf.len(),
            actual: buf.len() - 1
        })
    );
}

#[test]
fn mixed_plane_memory_counts_storage_width_and_saturates() {
    let mut img = mk_image(4, 2, vec![(4, 2, vec![]), (2, 2, vec![])]);
    img.comps_storage[1].prec = 32;
    assert_eq!(crate::j2k::opj_image_sample_bytes(&img), 8 * 4 + 4 * 8);
    img.comps_storage[1].w = u32::MAX;
    img.comps_storage[1].h = u32::MAX;
    assert_eq!(crate::j2k::opj_image_sample_bytes(&img), u64::MAX);
}

#[test]
fn pack_wide_samples_clamps_before_narrowing() {
    for dx in [1, 2] {
        let mut img = mk_image(3 * dx, 1, vec![(3, 1, vec![])]);
        img.comps_storage[0].prec = 38;
        img.comps_storage[0].sgnd = 1;
        img.comps_storage[0].data64_storage = vec![-(1 << 35), 42, 1 << 35];
        let mut out = vec![0; (3 * dx) as usize];
        pack(&img, &OutputFormat::Gray8 { channel: 0 }, &mut out).unwrap();
        for (row, value) in out.chunks_exact(dx as usize).zip([0, 42, 255]) {
            assert!(row.iter().all(|&v| v == value));
        }
    }
}
