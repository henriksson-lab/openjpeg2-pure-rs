//! Generate small seed codestreams with the crate's own encoder.
//! Usage: cargo run --release -- <outdir>
use openjp2::{ColorSpace, EncodeOptions, Encoder, Format, Image, ImageComponent};

fn main() {
    let out = std::env::args().nth(1).expect("outdir");
    std::fs::create_dir_all(&out).unwrap();
    let mut n = 0;
    for &(w, h) in &[(1u32, 1u32), (7, 5), (16, 16), (33, 17), (64, 48)] {
        for &ncomp in &[1usize, 3, 4] {
            for &prec in &[1u8, 8, 12, 16] {
                for &signed in &[false, true] {
                    for &sub in &[false, true] {
                        for &(irr, ref rates) in &[(false, vec![0.0f32]), (true, vec![20.0, 5.0]), (false, vec![10.0, 0.0])] {
                            for &fmt in &[Format::J2k, Format::Jp2] {
                                n += 1;
                                // keep the matrix sparse
                                if n % 3 != 0 { continue; }
                                let comps: Vec<_> = (0..ncomp)
                                    .map(|c| {
                                        let (dx, dy) = if sub && c > 0 { (2, 2) } else { (1, 1) };
                                        let cw = w.div_ceil(dx);
                                        let ch = h.div_ceil(dy);
                                        let max = (1i64 << prec) - 1;
                                        let off = if signed { 1i64 << (prec - 1) } else { 0 };
                                        let data = (0..cw * ch)
                                            .map(|i| ((i as i64 * 37 + c as i64 * 11) % (max + 1) - off) as i32)
                                            .collect();
                                        ImageComponent { width: cw, height: ch, dx, dy, precision: prec, signed, data }
                                    })
                                    .collect();
                                let cs = if ncomp == 1 { ColorSpace::Greyscale } else { ColorSpace::Srgb };
                                let img = Image { width: w, height: h, x0: 0, y0: 0, color_space: cs, components: comps };
                                let opts = EncodeOptions {
                                    format: fmt,
                                    threads: 0,
                                    irreversible: irr,
                                    use_mct: ncomp >= 3 && !sub,
                                    rates: rates.clone(),
                                    num_resolutions: None,
                                };
                                if let Ok(bytes) = Encoder::encode(&img, &opts) {
                                    let ext = if fmt == Format::Jp2 { "jp2" } else { "j2k" };
                                    std::fs::write(format!("{out}/gen_{n:04}.{ext}"), bytes).unwrap();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
