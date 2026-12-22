// Shared silent-wrong-output checks for the API fuzz targets.
// Every assertion here encodes a documented property of the public API; a
// failure is a finding (panic location = this file, message says which one).
#![allow(dead_code)]
use openjp2::{AlphaMode, Image, ImageInfo, OutputFormat};

/// `ceil(v / 2^r)` as the API documents for the reduced grid.
pub fn red(v: u32, r: u32) -> u32 {
    (v as u64).div_ceil(1u64 << r.min(32)) as u32
}

/// Expected sub-sampled, reduced extent of a component with factor `d`
/// covering reference-grid `[a, b)`: ceil(ceil(b/d)/2^r) - ceil(ceil(a/d)/2^r).
pub fn comp_extent(a: u32, b: u32, d: u32, r: u32) -> u32 {
    red(b.div_ceil(d), r).wrapping_sub(red(a.div_ceil(d), r))
}

/// Header self-consistency: component extents follow from the image area and
/// the sub-sampling factors, the tile grid covers the image, counts in range.
pub fn info_consistent(info: &ImageInfo) {
    let (x0, y0) = (info.x0, info.y0);
    let x1 = x0 as u64 + info.width as u64;
    let y1 = y0 as u64 + info.height as u64;
    assert!(x1 <= u32::MAX as u64 && y1 <= u32::MAX as u64, "info: image area overflows u32");
    let (x1, y1) = (x1 as u32, y1 as u32);
    assert!(!info.components.is_empty(), "info: no components");
    for (i, c) in info.components.iter().enumerate() {
        assert!(c.dx >= 1 && c.dy >= 1, "info: comp {i} sub-sampling {}x{}", c.dx, c.dy);
        assert_eq!(c.width, comp_extent(x0, x1, c.dx, 0), "info: comp {i} width vs image area/dx");
        assert_eq!(c.height, comp_extent(y0, y1, c.dy, 0), "info: comp {i} height vs image area/dy");
        assert!((1..=38).contains(&c.precision), "info: comp {i} precision {}", c.precision);
    }
    assert!((1..=33).contains(&info.num_resolutions), "info: num_resolutions {}", info.num_resolutions);
    assert!((1..=65535).contains(&info.num_layers), "info: num_layers {}", info.num_layers);
    let t = &info.tiles;
    assert!(t.width >= 1 && t.height >= 1, "info: tile size {}x{}", t.width, t.height);
    assert!(t.x0 <= x0 && t.y0 <= y0, "info: tile origin after image origin");
    let cols = (x1 - t.x0).div_ceil(t.width);
    let rows = (y1 - t.y0).div_ceil(t.height);
    assert_eq!((t.columns, t.rows), (cols, rows), "info: tile grid does not match image area");
}

/// Decoded image geometry vs. the request. `area` is the full-resolution
/// reference-grid area that was decoded (region or whole image), `r` reduce.
pub fn image_geometry(img: &Image, area: (u32, u32, u32, u32), r: u32) {
    let (ax0, ay0, ax1, ay1) = area;
    assert!(!img.components.is_empty(), "decoded image has no components");
    assert_eq!((img.x0, img.y0), (red(ax0, r), red(ay0, r)), "decoded origin vs request");
    assert_eq!(
        (img.width, img.height),
        (red(ax1, r) - red(ax0, r), red(ay1, r) - red(ay0, r)),
        "decoded size vs request"
    );
    for (i, c) in img.components.iter().enumerate() {
        assert_eq!(
            c.data.len() as u64,
            c.width as u64 * c.height as u64,
            "comp {i}: data.len() != width*height"
        );
        assert!(c.dx >= 1 && c.dy >= 1, "comp {i}: zero sub-sampling");
        assert_eq!(
            (c.width, c.height),
            (comp_extent(ax0, ax1, c.dx, r), comp_extent(ay0, ay1, c.dy, r)),
            "comp {i}: size vs area/sub-sampling/reduce"
        );
    }
}

/// Reference implementation of the documented packed-u8 semantics.
/// Returns None when the API is documented to reject the request.
pub fn ref_pack(img: &Image, out: &OutputFormat) -> Option<Vec<u8>> {
    let (w, h) = (img.width as usize, img.height as usize);
    let n = out.channels();
    let mut buf = vec![0u8; w.checked_mul(h)?.checked_mul(n)?];
    let srcs: Vec<Option<usize>> = match *out {
        OutputFormat::Gray8 { channel } => vec![Some(channel)],
        OutputFormat::Interleaved8 { channels } => (0..channels.get()).map(Some).collect(),
        OutputFormat::Rgba8 { alpha } => {
            let a = match alpha {
                AlphaMode::Opaque => None,
                AlphaMode::FromComponent(k) => Some(k),
                _ => return None,
            };
            vec![Some(0), Some(1), Some(2), a]
        }
        _ => return None,
    };
    for (ch, src) in srcs.iter().enumerate() {
        match src {
            None => {
                for p in buf.iter_mut().skip(ch).step_by(n) {
                    *p = 0xff;
                }
            }
            Some(k) => {
                let c = img.components.get(*k)?;
                // Nearest upsampling as documented (and as `opj_decompress
                // -upsample`): pixel x takes sample floor((x0+x)/dx) - ceil(x0/dx),
                // clamped to the component.
                let sub = |o: u32, n: u32, d: u32| {
                    (o as u64 + n as u64).div_ceil(d as u64) - (o as u64).div_ceil(d as u64)
                };
                if c.dx == 0
                    || c.dy == 0
                    || c.width == 0
                    || c.height == 0
                    || c.width as u64 != sub(img.x0, img.width, c.dx)
                    || c.height as u64 != sub(img.y0, img.height, c.dy)
                {
                    return None;
                }
                let cw = c.width as usize;
                for y in 0..h {
                    let row = (((img.y0 as u64 + y as u64) / c.dy as u64)
                        .saturating_sub((img.y0 as u64).div_ceil(c.dy as u64)))
                    .min(c.height as u64 - 1) as usize;
                    for x in 0..w {
                        let col = (((img.x0 as u64 + x as u64) / c.dx as u64)
                            .saturating_sub((img.x0 as u64).div_ceil(c.dx as u64)))
                        .min(c.width as u64 - 1) as usize;
                        buf[(y * w + x) * n + ch] = c.data.get(row * cw + col).unwrap_or(0).clamp(0, 255) as u8;
                    }
                }
            }
        }
    }
    Some(buf)
}

/// Compare an Image to another (same request, different path / thread count).
pub fn same_image(a: &Image, b: &Image, what: &str) {
    assert_eq!((a.width, a.height, a.x0, a.y0), (b.width, b.height, b.x0, b.y0), "{what}: geometry differs");
    assert_eq!(a.components.len(), b.components.len(), "{what}: component count differs");
    for (i, (p, q)) in a.components.iter().zip(&b.components).enumerate() {
        assert_eq!(
            (p.width, p.height, p.dx, p.dy, p.precision, p.signed),
            (q.width, q.height, q.dx, q.dy, q.precision, q.signed),
            "{what}: comp {i} header differs"
        );
        if p.data != q.data {
            panic!("{what}: comp {i} samples differ");
        }
    }
}

/// `sub` must equal the crop of `full` (both decoded at the same reduce) to
/// the region `[rx0, rx1) x [ry0, ry1)` (full-resolution reference grid).
pub fn region_matches_crop(full: &Image, sub: &Image, region: (u32, u32, u32, u32), full_area: (u32, u32), r: u32) {
    let (rx0, ry0, _, _) = region;
    let (fx0, fy0) = full_area;
    assert_eq!(full.components.len(), sub.components.len(), "region: component count differs from full decode");
    for (i, (f, s)) in full.components.iter().zip(&sub.components).enumerate() {
        let ox = red(rx0.div_ceil(f.dx), r) - red(fx0.div_ceil(f.dx), r);
        let oy = red(ry0.div_ceil(f.dy), r) - red(fy0.div_ceil(f.dy), r);
        assert!(ox + s.width <= f.width && oy + s.height <= f.height, "region: comp {i} crop outside full decode");
        for y in 0..s.height as usize {
            let sw = s.width as usize;
            let srow = s.data.iter().skip(y * sw).take(sw);
            let frow = f.data.iter().skip((oy as usize + y) * f.width as usize + ox as usize).take(sw);
            if !srow.eq(frow) {
                panic!("region: comp {i} row {y} differs from crop of full decode");
            }
        }
    }
}
