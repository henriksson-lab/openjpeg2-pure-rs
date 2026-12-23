//! T.801 Annex I.4 (TSSO): overlapping tiles, encoded and decoded.

use openjp2::{ColorSpace, Decoder, Encoder, Format, Image, ImageComponent, Part2};

fn image(w: u32, h: u32, n: u32, x0: u32, y0: u32) -> Image {
    let comps = (0..n)
        .map(|c| {
            let data = (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    ((x * 5 + y * 3 + c * 30 + (x * y) % 23) % 256) as i32
                })
                .collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    let mut img = Image::new(w, h, ColorSpace::Unknown, comps).unwrap();
    img.x0 = x0;
    img.y0 = y0;
    img
}

fn peak(a: &Image, b: &Image) -> i32 {
    a.components
        .iter()
        .zip(&b.components)
        .flat_map(|(x, y)| x.data.as_i32().unwrap().iter().zip(y.data.as_i32().unwrap()).map(|(p, q)| (p - q).abs()))
        .max()
        .unwrap()
}

#[test]
fn overlapping_tiles_round_trip() {
    for (h, v, x0, y0) in [(true, true, 0, 0), (false, false, 1, 1), (true, false, 0, 1)] {
        let img = image(70, 50, 2, x0, y0);
        let enc = Encoder::new().format(Format::J2k).resolutions(3).tile_size(16, 16).part2(Some(Part2::new().tile_overlap(h, v)));
        let cs = enc.clone().encode(&img).unwrap();
        // SSO field: TSSO, Vovlp, Hovlp bits.
        assert_eq!(u16::from_be_bytes([cs[6], cs[7]]) & 0x8010, 0x8010);
        let out = Decoder::new().decode(&cs).unwrap();
        assert_eq!(peak(&img, &out), 0, "{h} {v}");
        // Region and reduced decodes agree with the full decode.
        let r = Decoder::new().region(x0 + 13, y0 + 9, 30, 21).decode(&cs).unwrap();
        for y in 0..21 {
            for x in 0..30 {
                assert_eq!(r.components[1].data.as_i32().unwrap()[y * 30 + x], out.components[1].data.as_i32().unwrap()[(y + 9) * 70 + x + 13]);
            }
        }
        let red = Decoder::new().reduce(1).decode(&cs).unwrap();
        assert_eq!(red.components[0].width, (x0 + 70).div_ceil(2) - x0.div_ceil(2));
        // Irreversible: close to the source.
        let cs = enc.irreversible(true).encode(&img).unwrap();
        let out = Decoder::new().decode(&cs).unwrap();
        assert!(peak(&img, &out) <= 2, "{}", peak(&img, &out));
    }
}

#[test]
fn overlapping_tiles_need_aligned_tiles() {
    let img = image(70, 50, 1, 0, 0);
    let enc = Encoder::new().format(Format::J2k).resolutions(3);
    // Tile size not a multiple of 2^NL.
    assert!(enc.clone().tile_size(18, 16).part2(Some(Part2::new().tile_overlap(true, true))).encode(&img).is_err());
    // Hovlp = 0 needs x0 = 1 mod 4.
    assert!(enc.tile_size(16, 16).part2(Some(Part2::new().tile_overlap(false, true))).encode(&img).is_err());
}

#[test]
fn overlapping_tiles_reject_incompatible_component_grids() {
    // All planes cover the same reference area but have no common
    // alignment that can fit in a JPEG 2000 tile dimension.
    let components = [251, 241, 239, 233, 229, 227, 223, 211, 199]
        .into_iter()
        .map(|dx| ImageComponent::new(1, 8, 8, false, vec![0; 8]).unwrap().with_subsampling(dx, 1))
        .collect();
    let img = Image::new(128, 8, ColorSpace::Unknown, components).unwrap();
    let result = Encoder::new()
        .resolutions(1)
        .tile_size(256, 8)
        .part2(Some(Part2::new().tile_overlap(true, true)))
        .encode(&img);
    assert!(matches!(result, Err(openjp2::Error::InvalidParameter(_))));
}
