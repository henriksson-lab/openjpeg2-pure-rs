//! Differential-test hook (tools/diff_c.sh): mirrors cenc.c through the crate-internal
//! opj_* API. Compiled into a wrapper crate in the work dir, never into the library.
use crate::image as image_mod;
use crate::openjpeg::{self as o, opj_prog_order as P};

fn prog(v: i32) -> P {
    match v { 0 => P::Lrcp, 1 => P::Rlcp, 2 => P::Rpcl, 3 => P::Pcrl, 4 => P::Cprl, _ => P::Unknown }
}
fn cs(v: i32) -> o::opj_color_space {
    use o::opj_color_space as C;
    match v { 1 => C::Srgb, 2 => C::Gray, 3 => C::Sycc, 4 => C::EycC, 5 => C::Cmyk, _ => C::Unknown }
}

pub fn encode_spec(spec: &str, samples: &[u8]) -> Result<Vec<u8>, String> {
    let mut p = o::opj_cparameters::default();
    o::opj_set_default_encoder_parameters(&mut p);
    let (mut w, mut h, mut x0, mut y0, mut csv) = (0u32, 0u32, 0u32, 0u32, 0i32);
    let mut parms: Vec<o::opj_image_comptparm> = vec![];
    let mut jp2 = false;
    let mut threads = 0i32;
    let mut extra: Vec<String> = vec![];
    for line in spec.lines() {
        let (key, val) = line.split_once(' ').unwrap_or((line, ""));
        let ints = || val.split_whitespace().map(|s| s.parse::<i64>().unwrap()).collect::<Vec<_>>();
        let list_f = || val.split(',').map(|s| s.trim().parse::<f64>().unwrap() as f32).collect::<Vec<f32>>();
        let list_i = || val.split(',').map(|s| s.trim().parse::<i32>().unwrap()).collect::<Vec<i32>>();
        match key {
            "" => {}
            "image" => { let v = ints(); w = v[0] as u32; h = v[1] as u32; x0 = v[2] as u32; y0 = v[3] as u32; csv = v[5] as i32; }
            "comp" => {
                let v = ints();
                let (dx, dy) = (v[0] as u32, v[1] as u32);
                let cx0 = x0.div_ceil(dx); let cy0 = y0.div_ceil(dy);
                parms.push(o::opj_image_comptparm { dx, dy, x0: cx0, y0: cy0,
                    w: (x0 + w).div_ceil(dx) - cx0, h: (y0 + h).div_ceil(dy) - cy0,
                    prec: v[2] as u32, bpp: 0, sgnd: v[3] as u32 });
            }
            "jp2" => jp2 = val.trim() == "1",
            "threads" => threads = val.trim().parse().unwrap(),
            "tiles" => { let v = ints(); p.tile_size_on = true; p.cp_tx0 = v[0] as i32; p.cp_ty0 = v[1] as i32; p.cp_tdx = v[2] as i32; p.cp_tdy = v[3] as i32; }
            "tileorigin" => { let v = ints(); p.cp_tx0 = v[0] as i32; p.cp_ty0 = v[1] as i32; }
            "rates" => { let v = list_f(); p.tcp_numlayers = v.len() as i32; p.tcp_rates[..v.len()].copy_from_slice(&v); p.cp_disto_alloc = true; }
            "quality" => { let v = list_f(); p.tcp_numlayers = v.len() as i32; p.tcp_distoratio[..v.len()].copy_from_slice(&v); p.cp_fixed_quality = true; }
            "csty" => p.csty = val.trim().parse().unwrap(),
            "prog" => p.prog_order = prog(val.trim().parse().unwrap()),
            "numres" => p.numresolution = val.trim().parse().unwrap(),
            "cblk" => { let v = ints(); p.cblockw_init = v[0] as i32; p.cblockh_init = v[1] as i32; }
            "mode" => p.mode = val.trim().parse().unwrap(),
            "irrev" => p.irreversible = val.trim() == "1",
            "roi" => { let v = ints(); p.roi_compno = v[0] as i32; p.roi_shift = v[1] as i32; }
            "prcw" => { let v = list_i(); p.res_spec = v.len() as i32; p.prcw_init[..v.len()].copy_from_slice(&v); p.csty |= 1; }
            "prch" => { let v = list_i(); p.prch_init[..v.len()].copy_from_slice(&v); }
            "tp" => { p.tp_on = 1; p.tp_flag = val.as_bytes()[0] as i8; }
            "mct" => p.tcp_mct = val.trim().parse().unwrap(),
            "rsiz" => p.rsiz = val.trim().parse().unwrap(),
            "max_cs_size" => p.max_cs_size = val.trim().parse().unwrap(),
            "max_comp_size" => p.max_comp_size = val.trim().parse().unwrap(),
            "comment" => p.cp_comment = Some(val.to_string()),
            "poc" => {
                let v = ints();
                let q = &mut p.poc[p.numpocs as usize];
                q.tile = v[0] as u32; q.resno0 = v[1] as u32; q.compno0 = v[2] as u32;
                q.layno1 = v[3] as u32; q.resno1 = v[4] as u32; q.compno1 = v[5] as u32; q.prg1 = prog(v[6] as i32);
                p.numpocs += 1;
            }
            "extra" => extra.push(val.to_string()),
            k => return Err(format!("bad key {k}")),
        }
    }
    let mut im = image_mod::opj_image_create(&parms, cs(csv)).map_err(|e| format!("{e:?}"))?;
    im.x0 = x0; im.y0 = y0; im.x1 = x0 + w; im.y1 = y0 + h;
    let mut off = 0usize;
    for c in im.comps_storage.iter_mut() {
        for v in c.data_storage.iter_mut() {
            *v = i32::from_le_bytes(samples[off..off + 4].try_into().unwrap());
            off += 4;
        }
    }
    let fmt = if jp2 { o::CodecFormat::Jp2 } else { o::CodecFormat::J2k };
    let mut codec = o::opj_create_compress(fmt).map_err(|e| format!("create {e:?}"))?;
    if std::env::var("RDUMP_VERBOSE").is_ok() { o::opj_set_event_reporter(&mut codec, StderrRep); }
    if threads != 0 { o::opj_codec_set_threads(&mut codec, threads).map_err(|e| format!("threads {e:?}"))?; }
    o::opj_setup_encoder(&mut codec, &mut p, &im).map_err(|e| format!("setup {e:?}"))?;
    if !extra.is_empty() {
        let refs: Vec<&str> = extra.iter().map(|s| s.as_str()).collect();
        o::opj_encoder_set_extra_options(&mut codec, &refs).map_err(|e| format!("extra {e:?}"))?;
    }
    let mut stream = std::io::Cursor::new(Vec::<u8>::new());
    o::opj_start_compress(&mut codec, &mut im, &mut stream).map_err(|e| format!("start {e:?}"))?;
    o::opj_encode(&mut codec, &mut stream).map_err(|e| format!("encode {e:?}"))?;
    o::opj_end_compress(&mut codec, &mut stream).map_err(|e| format!("end {e:?}"))?;
    Ok(stream.into_inner())
}

struct StderrRep;
impl crate::event::EventReporter for StderrRep {
    fn emit(&mut self, k: crate::event::EventKind, msg: &str) { eprint!("R[{k:?}]: {msg}"); if !msg.ends_with('\n') { eprintln!(); } }
}
