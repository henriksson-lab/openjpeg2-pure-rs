use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
enum CodecFormat {
    J2k,
    Jp2,
}

fn detect_format(path: &Path, data: &[u8]) -> Result<CodecFormat, String> {
    if data.starts_with(&[0x00, 0x00, 0x00, 0x0c, 0x6a, 0x50, 0x20, 0x20]) {
        return Ok(CodecFormat::Jp2);
    }
    if data.starts_with(&[0xff, 0x4f]) {
        return Ok(CodecFormat::J2k);
    }

    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .as_deref()
    {
        Some("jp2") | Some("jpf") | Some("jpx") => Ok(CodecFormat::Jp2),
        Some("j2k") | Some("j2c") | Some("jpc") => Ok(CodecFormat::J2k),
        _ => Err(format!(
            "cannot detect JPEG 2000 format for {}",
            path.display()
        )),
    }
}

fn write_pnm(image: &openjp2::Image, output: &Path) -> Result<(), String> {
    if image.components.is_empty() {
        return Err("decoded image has no components".to_string());
    }

    let comps = &image.components;
    let width = comps[0].width as usize;
    let height = comps[0].height as usize;
    if width == 0 || height == 0 {
        return Err("decoded image has empty dimensions".to_string());
    }

    // Only .ppm with at least three components writes RGB. Otherwise
    // write the first plane as grayscale, ignoring unused components.
    let rgb = comps.len() >= 3
        && output
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("ppm"));
    let planes = &comps[..if rgb { 3 } else { 1 }];
    let first = &planes[0];
    let prec = first.precision;
    if !(1..=16).contains(&prec) {
        return Err(format!(
            "component precision {prec} is not supported for PNM output (1..=16)"
        ));
    }
    let pixels = width.checked_mul(height).ok_or("PNM image is too large")?;
    let mut channels = Vec::with_capacity(planes.len());
    for c in planes {
        if (c.width, c.height, c.dx, c.dy, c.precision)
            != (first.width, first.height, first.dx, first.dy, prec)
        {
            return Err(
                "PPM requires matching component dimensions, sampling and precision".into(),
            );
        }
        let samples = c
            .data
            .as_i32()
            .filter(|data| data.len() >= pixels)
            .ok_or("invalid PNM component data for image dimensions")?;
        let adjust = if c.signed { 1i32 << (prec - 1) } else { 0 };
        channels.push((samples, adjust));
    }

    let max = (1i32 << prec) - 1;
    let bytes_per_sample = if prec > 8 { 2 } else { 1 };
    let row_bytes = width
        .checked_mul(channels.len() * bytes_per_sample)
        .ok_or("PNM row is too large")?;
    let mut row = Vec::new();
    row.try_reserve_exact(row_bytes)
        .map_err(|_| "cannot allocate PNM row")?;

    // Finish validation before opening and truncating an existing output.
    let mut file = fs::File::create(output)
        .map_err(|err| format!("failed to create {}: {err}", output.display()))?;
    let magic = if rgb { "P6" } else { "P5" };
    writeln!(file, "{magic}\n{width} {height}\n{max}")
        .map_err(|err| format!("failed to write {}: {err}", output.display()))?;
    for start in (0..pixels).step_by(width) {
        row.clear();
        for idx in start..start + width {
            for &(samples, adjust) in &channels {
                let v = samples[idx].saturating_add(adjust).clamp(0, max);
                if prec > 8 {
                    row.push((v >> 8) as u8);
                }
                row.push(v as u8);
            }
        }
        file.write_all(&row)
            .map_err(|err| format!("failed to write {}: {err}", output.display()))?;
    }

    Ok(())
}

fn decode(input_path: &Path, output_path: Option<&Path>, threads: usize) -> Result<(), String> {
    let data = fs::read(input_path)
        .map_err(|err| format!("failed to read {}: {err}", input_path.display()))?;
    let format = detect_format(input_path, &data)?;

    // Thin client of the safe facade (roadmap P5).
    let api_format = match format {
        CodecFormat::J2k => openjp2::Format::J2k,
        CodecFormat::Jp2 => openjp2::Format::Jp2,
    };
    let decoder = openjp2::Decoder::new().format(api_format).threads(threads);

    if let Some(output_path) = output_path {
        let image = decoder
            .decode(&data)
            .map_err(|err| format!("decode failed: {err}"))?;
        write_pnm(&image, output_path)?;
    } else {
        // Header only: `info` needs no pixel data.
        let info = decoder
            .inspect(&data)
            .map_err(|err| format!("decode failed: {err}"))?;
        println!(
            "{}: {}x{}, {} component(s), {:?}",
            input_path.display(),
            info.width,
            info.height,
            info.components.len(),
            format
        );
    }

    Ok(())
}

fn usage() -> ! {
    eprintln!(
        "usage:\n  openjp2 info <input.jp2|input.j2k|input.j2c> [--threads N]\n  openjp2 decode <input.jp2|input.j2k|input.j2c> <output.pgm|output.ppm> [--threads N]"
    );
    std::process::exit(2);
}

fn parse_threads(args: &[String]) -> Result<usize, String> {
    let mut threads = 0;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--threads" {
            if i + 1 >= args.len() {
                return Err("--threads requires a value".to_string());
            }
            threads = args[i + 1]
                .parse()
                .map_err(|_| "invalid --threads".to_string())?;
            i += 2;
        } else {
            return Err(format!("unexpected argument {}", args[i]));
        }
    }
    Ok(threads)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        usage();
    }

    let result = match args[1].as_str() {
        "info" => {
            let input = PathBuf::from(&args[2]);
            let threads = parse_threads(&args[3..]).unwrap_or_else(|err| {
                eprintln!("{err}");
                usage();
            });
            decode(&input, None, threads)
        }
        "decode" => {
            if args.len() < 4 {
                usage();
            }
            let input = PathBuf::from(&args[2]);
            let output = PathBuf::from(&args[3]);
            let threads = parse_threads(&args[4..]).unwrap_or_else(|err| {
                eprintln!("{err}");
                usage();
            });
            decode(&input, Some(&output), threads)
        }
        _ => usage(),
    };

    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openjp2::{ColorSpace, Image, ImageComponent};

    fn output_path(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("openjp2-{}-{name}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn invalid_rgb_preserves_existing_output() {
        let path = output_path("invalid.ppm");
        fs::write(&path, b"existing").unwrap();
        let plane = ImageComponent::new(2, 1, 8, false, vec![1, 2]).unwrap();
        let mut image = Image::new(2, 1, ColorSpace::Srgb, vec![plane.clone(); 3]).unwrap();
        let mut subsampled = plane.clone();
        subsampled.dx = 2;
        let mut short = plane;
        short.data = vec![0i32].into();
        for other in [
            ImageComponent::new(1, 1, 8, false, vec![0]).unwrap(),
            ImageComponent::new(1, 2, 8, false, vec![0; 2]).unwrap(),
            ImageComponent::new(2, 1, 12, false, vec![0; 2]).unwrap(),
            subsampled,
            short,
        ] {
            image.components[1] = other;
            assert!(write_pnm(&image, &path).is_err());
            assert_eq!(fs::read(&path).unwrap(), b"existing");
        }
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn grayscale_ignores_unused_wide_plane() {
        let path = output_path("gray.pgm");
        let gray = ImageComponent::new(2, 1, 8, false, vec![1, 255]).unwrap();
        let wide = ImageComponent::new(2, 1, 20, false, vec![0; 2]).unwrap();
        let image = Image::new(2, 1, ColorSpace::Unknown, vec![gray, wide]).unwrap();
        write_pnm(&image, &path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"P5\n2 1\n255\n\x01\xff");
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn ppm_interleaves_signed_samples_in_big_endian_order() {
        let path = output_path("rgb.PPM");
        let plane = |values| ImageComponent::new(1, 2, 10, true, values).unwrap();
        let image = Image::new(
            1,
            2,
            ColorSpace::Srgb,
            vec![
                plane(vec![-512, 511]),
                plane(vec![0, 1]),
                plane(vec![511, -512]),
            ],
        )
        .unwrap();
        write_pnm(&image, &path).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            b"P6\n1 2\n1023\n\x00\x00\x02\x00\x03\xff\x03\xff\x02\x01\x00\x00"
        );
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}
