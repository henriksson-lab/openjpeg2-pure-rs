//! Reference-grid coordinates up to 2^32 - 1 (ITU-T T.800 Table A.9: Xsiz,
//! XOsiz, XTOsiz ... are 32-bit unsigned).

use openjp2::{ColorSpace, Decoder, Encoder, Image, ImageComponent};

fn image_at(x0: u32, y0: u32, w: u32, h: u32, sub: bool) -> Image {
    let comps = (0..3u32)
        .map(|c| {
            let (dx, dy) = if sub && c > 0 { (2, 3) } else { (1, 1) };
            let cw = (x0 + w).div_ceil(dx) - x0.div_ceil(dx);
            let ch = (y0 + h).div_ceil(dy) - y0.div_ceil(dy);
            let data = (0..cw * ch)
                .map(|i| ((i * 37 + (i / cw) * 11 + c * 50) % 256) as i32)
                .collect();
            ImageComponent::new(cw, ch, 8, false, data)
                .unwrap()
                .with_subsampling(dx, dy)
        })
        .collect();
    Image::new(w, h, ColorSpace::Srgb, comps)
        .unwrap()
        .with_origin(x0, y0)
}

/// Images whose origin is near the end of the reference grid: lossless,
/// tiled, sub-sampled, region / reduced / threaded decodes consistent.
#[test]
fn origin_near_end_of_grid_round_trips() {
    for (x0, y0, sub) in [
        (u32::MAX - 300, u32::MAX - 200, false),
        ((1 << 31) - 77, (1 << 31) + 5, true),
        (3_000_000_001, 7, true),
    ] {
        let (w, h) = (250, 150);
        let img = image_at(x0, y0, w, h, sub);
        for (enc, lossless) in [
            (Encoder::new(), true),
            (Encoder::new().tile_size(64, 48).resolutions(4), true),
            (Encoder::new().irreversible(true).tile_size(100, 100), false),
        ] {
            let bytes = enc.encode(&img).unwrap();
            let out = Decoder::new().decode(&bytes).unwrap();
            assert_eq!((out.x0, out.y0, out.width, out.height), (x0, y0, w, h));
            for (a, b) in img.components.iter().zip(&out.components) {
                assert_eq!((a.width, a.height), (b.width, b.height));
                if lossless {
                    assert_eq!(a.data, b.data, "{x0} {y0} {enc:?}");
                }
            }
            let thr = Decoder::new().threads(3).decode(&bytes).unwrap();
            assert_eq!(thr.components, out.components);
            let (rx, ry, rw, rh) = (x0 + 31, y0 + 17, 101, 77);
            let reg = Decoder::new()
                .region(rx, ry, rw, rh)
                .decode(&bytes)
                .unwrap();
            let (c0, r0) = (&out.components[0], &reg.components[0]);
            assert_eq!((r0.width, r0.height), (rw, rh));
            for y in 0..rh {
                for x in 0..rw {
                    assert_eq!(
                        r0.data.get((y * rw + x) as usize),
                        c0.data.get(((y + 17) * w + x + 31) as usize)
                    );
                }
            }
            let red = Decoder::new().reduce(1).decode(&bytes).unwrap();
            assert_eq!(
                red.components[0].width,
                (x0 + w).div_ceil(2) - x0.div_ceil(2)
            );
        }
    }
}

/// Patch a single-tile codestream into tile `index` of an image declared
/// `xsiz` wide (tile grid and image origin at 0).
fn relocate(cs: &[u8], xsiz: u32, index: u16) -> Vec<u8> {
    let mut b = cs.to_vec();
    assert_eq!(&b[2..4], &[0xff, 0x51]);
    let siz = 4;
    b[siz + 4..siz + 8].copy_from_slice(&xsiz.to_be_bytes());
    b[siz + 12..siz + 16].copy_from_slice(&0u32.to_be_bytes()); // XOsiz
    b[siz + 28..siz + 32].copy_from_slice(&0u32.to_be_bytes()); // XTOsiz
    let sot = b.windows(2).position(|w| w == [0xff, 0x90]).unwrap();
    b[sot + 4..sot + 6].copy_from_slice(&index.to_be_bytes());
    b
}

/// A small window of an image declared 2^32 - 1 samples wide (65,535 tiles,
/// one present): only that tile is decoded, within `max_memory`.
#[test]
fn region_of_huge_declared_image() {
    let tw = 65_538u32;
    let index = 50_000u16;
    let x0 = u32::from(index) * tw;
    assert!(x0 > 1 << 31);
    let h = 16;
    let comp = ImageComponent::new(
        tw,
        h,
        8,
        false,
        (0..tw * h)
            .map(|i| ((i * 7 + i / tw) % 251) as i32)
            .collect(),
    )
    .unwrap();
    let img = Image::new(tw, h, ColorSpace::Greyscale, vec![comp])
        .unwrap()
        .with_origin(x0, 0);
    let cs = Encoder::new()
        .tile_size(tw, h)
        .resolutions(3)
        .encode(&img)
        .unwrap();
    let huge = relocate(&cs, u32::MAX, index);
    let info = Decoder::new().inspect(&huge).unwrap();
    assert_eq!((info.x0, info.width), (0, u32::MAX));
    let (rx, ry, rw, rh) = (x0 + 1000, 3, 300, 9);
    let reg = Decoder::new()
        .max_memory(256 << 20)
        .region(rx, ry, rw, rh)
        .decode(&huge)
        .unwrap();
    let c = &reg.components[0];
    assert_eq!((c.width, c.height), (rw, rh));
    for y in 0..rh {
        for x in 0..rw {
            let want = img.components[0]
                .data
                .get(((y + ry) * tw + x + 1000) as usize);
            assert_eq!(c.data.get((y * rw + x) as usize), want, "({x}, {y})");
        }
    }
    // The whole image does not fit the memory limit: a clean error.
    assert!(Decoder::new().max_memory(1 << 30).decode(&huge).is_err());
}

/// The encoder rejects areas past 2^32 - 1.
#[test]
fn area_past_end_of_grid_is_rejected() {
    let img = image_at(u32::MAX - 100, 0, 100, 10, false);
    assert!(Encoder::new().encode(&img).is_ok());
    let comp = ImageComponent::new(101, 10, 8, false, vec![0; 1010]).unwrap();
    let bad = Image::new(101, 10, ColorSpace::Greyscale, vec![comp])
        .unwrap()
        .with_origin(u32::MAX - 100, 0);
    assert!(Encoder::new().encode(&bad).is_err());
}

/// Translation invariance: shifting a codestream's image and tile grid by a
/// large multiple of every sub-sampling and power-of-two step leaves the
/// decoded samples unchanged. Run with `OPJ_SHIFT_DIR=<dir of .j2k/.j2c>`.
#[test]
#[ignore]
fn shifted_streams_decode_identically() {
    let Ok(dir) = std::env::var("OPJ_SHIFT_DIR") else {
        return;
    };
    let (mut ok, mut skipped) = (0, 0);
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    paths.sort();
    for p in paths {
        let Ok(data) = std::fs::read(&p) else {
            continue;
        };
        if data.len() < 46 || data[..4] != [0xff, 0x4f, 0xff, 0x51] {
            continue;
        }
        let Ok(base) = Decoder::new().decode(&data) else {
            skipped += 1;
            continue;
        };
        let be = |o: usize| u32::from_be_bytes(data[o..o + 4].try_into().unwrap());
        let (xsiz, ysiz, xos, yos, xtos, ytos) = (be(8), be(12), be(16), be(20), be(32), be(36));
        let csiz = u16::from_be_bytes([data[40], data[41]]) as usize;
        let mut lcm = 1u64 << 20;
        for c in 0..csiz {
            let (dx, dy) = (
                u64::from(data[42 + 3 * c + 1]),
                u64::from(data[42 + 3 * c + 2]),
            );
            for d in [dx, dy] {
                let (mut a, mut b) = (lcm, d.max(1));
                while b != 0 {
                    (a, b) = (b, a % b);
                }
                lcm = (lcm / a).saturating_mul(d.max(1));
            }
        }
        let room = u64::from(u32::MAX) - u64::from(xsiz.max(ysiz));
        let delta = room / lcm * lcm;
        if delta < 1 << 31 {
            skipped += 1;
            continue;
        }
        let mut s = data.clone();
        let put = |s: &mut Vec<u8>, o: usize, v: u32| s[o..o + 4].copy_from_slice(&v.to_be_bytes());
        for (o, v) in [
            (8, xsiz),
            (12, ysiz),
            (16, xos),
            (20, yos),
            (32, xtos),
            (36, ytos),
        ] {
            put(&mut s, o, (u64::from(v) + delta) as u32);
        }
        let out = Decoder::new()
            .decode(&s)
            .unwrap_or_else(|e| panic!("{p:?}: {e}"));
        assert_eq!(out.components, base.components, "{p:?}");
        // A region decodes like the same region of the unshifted stream.
        let (rx, ry) = (out.width / 3, out.height / 4);
        let (rw, rh) = ((out.width / 2).max(1), (out.height / 2).max(1));
        let reg = Decoder::new()
            .threads(2)
            .region(out.x0 + rx, out.y0 + ry, rw, rh)
            .decode(&s);
        let reg0 = Decoder::new()
            .region(base.x0 + rx, base.y0 + ry, rw, rh)
            .decode(&data);
        match (reg, reg0) {
            (Ok(a), Ok(b)) => assert_eq!(a.components, b.components, "{p:?}"),
            (a, b) => assert_eq!(a.is_ok(), b.is_ok(), "{p:?}"),
        }
        ok += 1;
    }
    eprintln!("shifted: {ok} identical, {skipped} skipped");
    assert!(ok > 0);
}
