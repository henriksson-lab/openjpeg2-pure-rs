//! Header-only parsing of arbitrary bytes for all three format selectors.
use openjp2::{Decoder, Format};

pub fn run(data: &[u8]) {
    let _ = Format::detect(data);
    for f in [Format::Auto, Format::J2k, Format::Jp2] {
        let _ = Decoder::new().format(f).inspect(data);
    }
}
