//! Decode a JPEG 2000 file with the high-level [`Decoder`] API, print its
//! properties, and optionally write it out as an 8-bit PNM (`.pgm`/`.ppm`).
//!
//! ```sh
//! cargo run --release --example decode -- input.jp2               # print info
//! cargo run --release --example decode -- input.jph out.ppm       # + write PNM
//! ```
//! (Generate an input first with `cargo run --example encode out.j2k`.)

use openjp2::{Decoder, Format};
use std::io::Write;

/// Map one codec sample (precision `prec`, possibly signed) to an 8-bit value.
/// Decoded precision comes from the file (1..=38, more after palette
/// expansion), so compute in `i64` with a clamped precision.
fn to_u8(sample: i64, prec: u32, sgnd: bool) -> u8 {
    let prec = prec.clamp(1, 62);
    let s = sample;
    // Shift signed samples into an unsigned [0, 2^prec) range first.
    let s = if sgnd { s + (1i64 << (prec - 1)) } else { s };
    // Scale the `prec`-bit value down (or up) to 8 bits.
    let v = if prec > 8 {
        s >> (prec - 8)
    } else {
        s << (8 - prec)
    };
    v.clamp(0, 255) as u8
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(input) = args.next() else {
        eprintln!("usage: decode <input.j2k|.jp2> [output.pgm|.ppm]");
        std::process::exit(2);
    };
    let output = args.next();

    let bytes = std::fs::read(&input).expect("read input file");

    // Sniff the container (JP2/JPH box vs. raw codestream) from the header bytes.
    let format = Format::detect(&bytes).unwrap_or_else(|| {
        eprintln!("note: unrecognized signature, assuming a raw J2K codestream");
        Format::J2k
    });
    let decoder = Decoder::new().format(format);

    // Header-only properties.
    let info = decoder.inspect(&bytes).expect("read header");
    println!(
        "{} resolution level(s), {} quality layer(s), {}x{} tile(s){}",
        info.num_resolutions,
        info.num_layers,
        info.tiles.columns,
        info.tiles.rows,
        if info.icc_profile.is_some() {
            ", ICC profile"
        } else {
            ""
        }
    );

    // Decode. Chain e.g. `.threads(4)`, `.reduce(1)` or `.region(x, y, w, h)`
    // onto the decoder for parallel, reduced-resolution or partial decoding.
    let image = decoder.decode(&bytes).expect("decode");

    let (w, h, n) = (image.width, image.height, image.components.len());
    println!("decoded {w}x{h}, {n} component(s) [{format:?}]");
    for c in 0..n {
        let comp = &image.components[c];
        println!(
            "  component {c}: {}x{}, {}-bit, {}, {:?}",
            comp.width,
            comp.height,
            comp.precision,
            if comp.signed { "signed" } else { "unsigned" },
            comp.channel_type
        );
    }

    let Some(output) = output else {
        return;
    };

    // Minimal 8-bit PNM writer: P5 (grey) for one component, P6 (RGB) for >=3.
    let comp0 = &image.components[0];
    let (cw, ch) = (comp0.width as usize, comp0.height as usize);
    let mut f = std::io::BufWriter::new(std::fs::File::create(&output).expect("create output"));
    // P6 needs three full-size planes; sub-sampled chroma falls back to P5.
    let same_size =
        |c: &openjp2::ImageComponent| (c.width, c.height) == (comp0.width, comp0.height);
    if n >= 3 && image.components[..3].iter().all(same_size) {
        write!(f, "P6\n{cw} {ch}\n255\n").unwrap();
        let mut row = Vec::with_capacity(cw * ch * 3);
        for i in 0..cw * ch {
            for c in 0..3usize {
                let comp = &image.components[c];
                row.push(to_u8(comp.data.get(i).unwrap_or(0), u32::from(comp.precision), comp.signed));
            }
        }
        f.write_all(&row).unwrap();
    } else {
        write!(f, "P5\n{cw} {ch}\n255\n").unwrap();
        let row: Vec<u8> = comp0
            .data
            .iter()
            .map(|s| to_u8(s, u32::from(comp0.precision), comp0.signed))
            .collect();
        f.write_all(&row).unwrap();
    }
    println!("wrote {output}");
}
