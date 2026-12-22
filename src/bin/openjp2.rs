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

    // Decoded precision comes from the file (up to 38 from SIZ, up to 128
    // after palette expansion); PNM samples are at most 16 bits (maxval
    // 65535), so refuse anything wider, as the reference `imagetopnm` does.
    if let Some(c) = comps
        .iter()
        .take(3)
        .find(|c| c.precision == 0 || c.precision > 16)
    {
        return Err(format!(
            "component precision {} is not supported for PNM output (1..=16)",
            c.precision
        ));
    }

    let mut file = fs::File::create(output)
        .map_err(|err| format!("failed to create {}: {err}", output.display()))?;

    // Mirror the reference `opj_decompress`: `.ppm` writes an interleaved RGB
    // triple, any other extension (`.pgm`) writes the first component only.
    let want_ppm = output
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ppm"));

    if image.components.len() >= 3 && want_ppm {
        // C `imagetopnm` PPM path: full precision, 16-bit big-endian when prec > 8.
        let prec = u32::from(comps[0].precision);
        let max = ((1u32 << prec) - 1) as i32;
        let two_bytes = prec > 8;
        let chans = [&comps[0], &comps[1], &comps[2]];
        // Components of at most 16 bits (checked above) hold `i32` samples.
        let data: Vec<&[i32]> = chans
            .iter()
            .map(|c| c.data.as_i32().unwrap_or(&[]))
            .collect();
        let pixels = width * height;
        if data.iter().any(|d| d.len() < pixels) {
            return Err("decoded RGB component data is shorter than image dimensions".to_string());
        }
        writeln!(file, "P6\n{width} {height}\n{max}")
            .map_err(|err| format!("failed to write {}: {err}", output.display()))?;
        let mut row = Vec::with_capacity(width * 3 * if two_bytes { 2 } else { 1 });
        for y in 0..height {
            row.clear();
            for x in 0..width {
                let idx = y * width + x;
                for (c, comp) in chans.iter().enumerate() {
                    let adjust = if comp.signed { 1i32 << (prec - 1) } else { 0 };
                    let v = data[c][idx].saturating_add(adjust).clamp(0, max);
                    if two_bytes {
                        row.push((v >> 8) as u8);
                    }
                    row.push(v as u8);
                }
            }
            file.write_all(&row)
                .map_err(|err| format!("failed to write {}: {err}", output.display()))?;
        }
    } else {
        // Mirror the reference `imagetopnm`: full-precision samples, 16-bit
        // big-endian when prec > 8, with the true maxval in the header.
        let comp = &comps[0];
        let prec = comp.precision as u32;
        let max = ((1u32 << prec) - 1) as i32;
        let adjust = if comp.signed { 1i32 << (prec - 1) } else { 0 };
        let gray = comp.data.as_i32().unwrap_or(&[]);
        let pixels = width * height;
        if gray.len() < pixels {
            return Err(
                "decoded grayscale component data is shorter than image dimensions".to_string(),
            );
        }
        writeln!(file, "P5\n{width} {height}\n{max}")
            .map_err(|err| format!("failed to write {}: {err}", output.display()))?;
        let two_bytes = prec > 8;
        let mut row = Vec::with_capacity(width * if two_bytes { 2 } else { 1 });
        for y in 0..height {
            row.clear();
            for x in 0..width {
                let v = gray[y * width + x].saturating_add(adjust).clamp(0, max);
                if two_bytes {
                    row.push((v >> 8) as u8);
                }
                row.push(v as u8);
            }
            file.write_all(&row)
                .map_err(|err| format!("failed to write {}: {err}", output.display()))?;
        }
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
