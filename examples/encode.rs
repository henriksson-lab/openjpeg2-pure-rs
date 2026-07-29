//! Encode a synthetic image to a lossless JPEG 2000 codestream, then decode it
//! back and verify the round-trip is bit-exact.
//!
//! ```sh
//! cargo run --release --example encode            # encode + verify in memory
//! cargo run --release --example encode out.j2k    # also write the codestream
//! ```

use openjp2::{ColorSpace, Decoder, EncodeOptions, Encoder, Format, Image, ImageComponent};

fn make_gradient(w: u32, h: u32, ncomp: u32, prec: u8) -> Image {
    let max = (1u32 << prec) - 1;
    let components = (0..ncomp)
        .map(|c| {
            let data = (0..w * h)
                .map(|i| {
                    let (x, y) = (i % w, i / w);
                    let v = match c {
                        0 => x * max / w.max(1),
                        1 => y * max / h.max(1),
                        _ => (x + y) * max / (w + h).max(1),
                    };
                    v as i32
                })
                .collect();
            ImageComponent::new(w, h, prec, false, data).unwrap()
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

fn main() {
    let (w, h, ncomp, prec) = (256u32, 256, 3, 8);
    let image = make_gradient(w, h, ncomp, prec);
    let original: Vec<Vec<i32>> = image.components.iter().map(|c| c.data.clone()).collect();

    let options = EncodeOptions {
        use_mct: true,
        ..EncodeOptions::default()
    };
    let codestream: Vec<u8> = Encoder::encode(&image, &options).expect("encode");
    println!(
        "encoded {w}x{h} {ncomp}-component image -> {} bytes",
        codestream.len()
    );

    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(&path, &codestream).expect("write codestream");
        println!("wrote codestream to {path}");
    }

    let format = Format::detect(&codestream).unwrap_or(Format::J2k);
    let decoded = Decoder::new(format)
        .expect("create decoder")
        .decode(codestream)
        .expect("decode");
    assert_eq!(decoded.components.len(), ncomp as usize);

    let mismatches: usize = (0..ncomp as usize)
        .map(|c| {
            original[c]
                .iter()
                .zip(&decoded.components[c].data)
                .filter(|(a, b)| a != b)
                .count()
        })
        .sum();
    if mismatches == 0 {
        println!("round-trip verified: decoded image is bit-identical to the original");
    } else {
        eprintln!("round-trip MISMATCH: {mismatches} differing samples");
        std::process::exit(1);
    }
}
