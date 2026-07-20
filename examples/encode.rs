//! Encode a synthetic image to a **lossless** JPEG 2000 codestream, then decode
//! it back and verify the round-trip is bit-exact. Self-contained — no input
//! file needed — so it doubles as a smoke test of the encode + decode API.
//!
//! ```sh
//! cargo run --release --example encode            # encode + verify in memory
//! cargo run --release --example encode out.j2k    # also write the codestream
//! ```

use openjp2::openjp2::api::{Decoder, Encoder, Format};
use openjp2::openjp2::image::opj_image_create;
use openjp2::openjp2::openjpeg::{
    opj_color_space, opj_cparameters, opj_image, opj_image_comptparm,
    opj_set_default_encoder_parameters,
};

/// Build a `w x h` image of `ncomp` components filled with a per-channel gradient.
fn make_gradient(w: u32, h: u32, ncomp: u32, prec: u32) -> Box<opj_image> {
    // One component descriptor per channel (all same size, 1:1 sampling).
    let parms: Vec<opj_image_comptparm> = (0..ncomp)
        .map(|_| opj_image_comptparm {
            dx: 1,
            dy: 1,
            w,
            h,
            x0: 0,
            y0: 0,
            prec,
            bpp: prec,
            sgnd: 0,
        })
        .collect();
    let clrspc = if ncomp >= 3 {
        opj_color_space::Srgb
    } else {
        opj_color_space::Gray
    };
    let mut image = opj_image_create(&parms, clrspc).expect("create image");
    image.x0 = 0;
    image.y0 = 0;
    image.x1 = w;
    image.y1 = h;

    let max = (1u32 << prec) - 1;
    for c in 0..ncomp as usize {
        let data: Vec<i32> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let v = match c {
                    0 => x * max / w.max(1),          // red  ramps left->right
                    1 => y * max / h.max(1),          // green ramps top->bottom
                    _ => (x + y) * max / (w + h).max(1), // blue is the diagonal
                };
                v as i32
            })
            .collect();
        // `comps_storage[c]` owns the samples; `.data` is the raw view the codec
        // walks. Set both, as the codec constructors expect.
        image.comps_storage[c].data_storage = data;
        image.comps_storage[c].data = image.comps_storage[c].data_storage.as_mut_ptr();
    }
    image.comps = image.comps_storage.as_mut_ptr();
    image
}

fn main() {
    let (w, h, ncomp, prec) = (256u32, 256, 3, 8);
    let mut image = make_gradient(w, h, ncomp, prec);
    let original: Vec<Vec<i32>> = (0..ncomp as usize)
        .map(|c| image.comps_storage[c].data_storage.clone())
        .collect();

    // --- Encode: lossless (reversible 5/3 + reversible RGB->YCC) ---
    let mut params = opj_cparameters::default();
    opj_set_default_encoder_parameters(&mut params);
    params.tcp_numlayers = 1;
    params.tcp_rates[0] = 0.0; // rate 0 => lossless (no rate cap)
    params.cp_disto_alloc = true;
    params.irreversible = false; // false => reversible => exact round-trip
    params.tcp_mct = 1; // apply the multi-component (colour) transform
    let min_dim = w.min(h).max(1);
    params.numresolution = (min_dim.ilog2() as i32 + 1).clamp(1, 6);

    let codestream: Vec<u8> = Encoder::new_j2k()
        .encode(&mut params, &mut image)
        .expect("encode");
    println!(
        "encoded {w}x{h} {ncomp}-component image -> {} bytes",
        codestream.len()
    );

    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(&path, &codestream).expect("write codestream");
        println!("wrote codestream to {path}");
    }

    // --- Decode it back and confirm losslessness ---
    let format = Format::detect(&codestream).unwrap_or(Format::J2k);
    let decoded = Decoder::new(format)
        .expect("create decoder")
        .decode(codestream)
        .expect("decode");
    assert_eq!(decoded.numcomps, ncomp, "component count changed");

    let mismatches: usize = (0..ncomp as usize)
        .map(|c| {
            original[c]
                .iter()
                .zip(&decoded.comps_storage[c].data_storage)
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
