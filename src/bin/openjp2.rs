use openjp2::openjp2::{cio, event, j2k, jp2, openjpeg};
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

fn create_decoder(format: CodecFormat) -> Result<Box<openjpeg::opj_codec_private>, String> {
    let payload = unsafe {
        match format {
            CodecFormat::J2k => {
                let j2k = j2k::opj_j2k_create_decompress()
                    .ok_or("failed to create J2K decoder".to_string())?;
                openjpeg::CodecPayload::J2k(j2k)
            }
            CodecFormat::Jp2 => {
                let jp2 =
                    jp2::opj_jp2_create(true).ok_or("failed to create JP2 decoder".to_string())?;
                openjpeg::CodecPayload::Jp2(jp2)
            }
        }
    };

    Ok(Box::new(openjpeg::opj_codec_private {
        codec: payload,
        m_event_reporter: Box::new(event::CallbackEventReporter {
            callback: |kind, message| {
                if matches!(kind, event::EventKind::Error | event::EventKind::Warning) {
                    eprint!("{message}");
                }
            },
        }),
        is_decompressor: true,
    }))
}

fn create_input_stream(data: Vec<u8>) -> Box<dyn cio::CodecStream> {
    Box::new(cio::MemoryInputStream::new(data))
}

fn component_data(comp: &openjpeg::opj_image_comp) -> &[i32] {
    if !comp.data_storage.is_empty() {
        &comp.data_storage
    } else if !comp.data.is_null() && comp.w != 0 && comp.h != 0 {
        unsafe { std::slice::from_raw_parts(comp.data, (comp.w as usize) * (comp.h as usize)) }
    } else {
        &[]
    }
}

fn write_pnm(image: &openjpeg::opj_image, output: &Path) -> Result<(), String> {
    if image.numcomps == 0 || image.comps.is_null() {
        return Err("decoded image has no components".to_string());
    }

    let comps = unsafe { std::slice::from_raw_parts(image.comps, image.numcomps as usize) };
    let width = comps[0].w as usize;
    let height = comps[0].h as usize;
    if width == 0 || height == 0 {
        return Err("decoded image has empty dimensions".to_string());
    }

    let mut file = fs::File::create(output)
        .map_err(|err| format!("failed to create {}: {err}", output.display()))?;

    // Mirror the reference `opj_decompress`: `.ppm` writes an interleaved RGB
    // triple, any other extension (`.pgm`) writes the first component only.
    let want_ppm = output
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ppm"));

    if image.numcomps >= 3 && want_ppm {
        // C `imagetopnm` PPM path: full precision, 16-bit big-endian when prec > 8.
        let prec = comps[0].prec;
        let max = ((1u32 << prec) - 1) as i32;
        let two_bytes = prec > 8;
        let chans = [&comps[0], &comps[1], &comps[2]];
        let data: Vec<&[i32]> = chans.iter().map(|c| component_data(c)).collect();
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
                    let adjust = if comp.sgnd != 0 {
                        1i32 << (prec - 1)
                    } else {
                        0
                    };
                    let v = (data[c][idx] + adjust).clamp(0, max);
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
        let prec = comp.prec;
        let max = ((1u32 << prec) - 1) as i32;
        let adjust = if comp.sgnd != 0 {
            1i32 << (prec - 1)
        } else {
            0
        };
        let gray = component_data(comp);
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
                let v = (gray[y * width + x] + adjust).clamp(0, max);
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

fn decode(input_path: &Path, output_path: Option<&Path>, threads: i32) -> Result<(), String> {
    let data = fs::read(input_path)
        .map_err(|err| format!("failed to read {}: {err}", input_path.display()))?;
    let format = detect_format(input_path, &data)?;
    let mut stream = create_input_stream(data);
    let mut codec = create_decoder(format)?;
    let mut parameters = openjpeg::opj_dparameters::default();
    openjpeg::opj_set_default_decoder_parameters(&mut parameters);
    openjpeg::opj_setup_decoder(&mut codec, &parameters).map_err(|err| format!("{err:?}"))?;
    if threads != 0 {
        openjpeg::opj_codec_set_threads(&mut codec, threads).map_err(|err| format!("{err:?}"))?;
    }

    let mut image = openjpeg::opj_read_header(stream.as_mut(), &mut codec)
        .map_err(|err| format!("header read failed: {err:?}"))?
        .ok_or_else(|| "decoder returned no image".to_string())?;

    openjpeg::opj_decode(&mut codec, stream.as_mut(), &mut image)
        .map_err(|err| format!("decode failed: {err:?}"))?;
    openjpeg::opj_end_decompress(&mut codec, stream.as_mut())
        .map_err(|err| format!("end decompress failed: {err:?}"))?;

    if let Some(output_path) = output_path {
        write_pnm(&image, output_path)?;
    } else {
        println!(
            "{}: {}x{}, {} component(s), {:?}",
            input_path.display(),
            image.x1.saturating_sub(image.x0),
            image.y1.saturating_sub(image.y0),
            image.numcomps,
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

fn parse_threads(args: &[String]) -> Result<i32, String> {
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
