//! Header-only parsing of arbitrary bytes for all three format selectors,
//! plus header consistency checks: the ImageInfo must be self-consistent,
//! independent of thread count and of every non-format Decoder setting, and
//! Format::Auto must agree with the detected explicit format.
use openjp2::{Decoder, ExpectedImage, Format, Upsampling};

#[path = "check.rs"]
mod check;

pub fn run(data: &[u8]) {
    let detected = Format::detect(data);
    let mut infos = Vec::new();
    for f in [Format::Auto, Format::J2k, Format::Jp2] {
        infos.push(Decoder::new().format(f).inspect(data));
    }
    // Settings derived from the input itself (keeps the raw-bytes layout).
    let hsh = data.iter().fold(0x811c9dc5u32, |a, &b| (a ^ b as u32).wrapping_mul(0x01000193));
    let b = hsh.to_le_bytes();
    let dfull = Decoder::new()
        .format(Format::Auto)
        .threads([1usize, 3][(b[0] & 1) as usize])
        .reduce(b[1] as u32 % 40)
        .region(b[2] as u32, b[3] as u32, (hsh >> 20) & 0xff, 0)
        .layers(hsh >> 28)
        .components(&[(b[0] >> 1) as u16 % 4, (b[0] >> 3) as u16 % 4])
        .upsampling(Upsampling::Nearest)
        .expect_image(ExpectedImage { width: Some(b[1] as u32), height: None, components: Some(1) });
    let other = dfull.inspect(data);
    match (&infos[0], &other) {
        (Ok(a), Ok(o)) => assert_eq!(a, o, "inspect depends on threads or non-format settings"),
        (Ok(_), Err(e)) => panic!("inspect fails ({e:?}) only with extra settings"),
        (Err(_), Ok(_)) => panic!("inspect succeeds only with extra settings"),
        _ => {}
    }
    if let Ok(info) = &infos[0] {
        check::info_consistent(info);
        let explicit = match detected {
            Some(Format::J2k) => &infos[1],
            Some(Format::Jp2) => &infos[2],
            _ => panic!("Auto inspect succeeded but Format::detect is {detected:?}"),
        };
        match explicit {
            Ok(e) => assert_eq!(e, info, "Auto vs explicit format inspect differ"),
            Err(_) => panic!("Auto inspect succeeded but explicit {detected:?} failed"),
        }
    }
}
