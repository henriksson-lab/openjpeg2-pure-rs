// Rust side of tools/diff_c.sh. Modes:
//   rdump.bin IN OUT reduce layers region(x0,y0,x1,y1|-) comps(a,b|-) threads   decode + dump
//   rdump.bin info IN | enc SPEC SAMPLES OUT | pubenc IN.pgm/ppm OUT ...   (see below)
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "info" {
        let data = std::fs::read(&a[2]).unwrap();
        match openjp2::Decoder::new().inspect(&data) {
            Ok(i) => println!("{} {} {} {} {} {} {}", i.x0, i.y0, i.width, i.height, i.components.len(), i.num_resolutions, i.num_layers),
            Err(e) => { println!("ERR {e}"); std::process::exit(1); }
        }
        return;
    }
    if a[1] == "pubenc" {
        // pubenc in.pgm|ppm out irrev numres(0=default) cbw cbh prog(0-4) tw th(0=none) rates mct jp2
        let raw = std::fs::read(&a[2]).unwrap();
        let mut fields = vec![]; let mut pos = 0;
        while fields.len() < 4 {
            while raw[pos].is_ascii_whitespace() { pos += 1; }
            if raw[pos] == b'#' { while raw[pos] != b'\n' { pos += 1; } continue; }
            let st = pos; while !raw[pos].is_ascii_whitespace() { pos += 1; }
            fields.push(String::from_utf8_lossy(&raw[st..pos]).to_string());
        }
        pos += 1;
        let (w, h, maxv): (u32, u32, u32) = (fields[1].parse().unwrap(), fields[2].parse().unwrap(), fields[3].parse().unwrap());
        let nc = if fields[0] == "P6" { 3 } else { 1 };
        let prec = (32 - maxv.leading_zeros()).max(8); // opj_compress pnmtoimage forces >= 8
        let bps = if maxv > 255 { 2 } else { 1 };
        let mut comps = vec![];
        for c in 0..nc {
            let mut d = vec![];
            for i in 0..(w * h) as usize {
                let o = pos + (i * nc + c) * bps;
                d.push(if bps == 2 { (raw[o] as i32) << 8 | raw[o + 1] as i32 } else { raw[o] as i32 });
            }
            comps.push(openjp2::ImageComponent::new(w, h, prec as u8, false, d).unwrap());
        }
        let cs = if nc == 3 { openjp2::ColorSpace::Srgb } else { openjp2::ColorSpace::Greyscale };
        let img = openjp2::Image::new(w, h, cs, comps).unwrap();
        let p = |k: usize| a[k].parse::<u32>().unwrap();
        let mut e = openjp2::Encoder::new().irreversible(p(4) == 1).code_block_size(p(6), p(7))
            .progression([openjp2::Progression::Lrcp, openjp2::Progression::Rlcp, openjp2::Progression::Rpcl, openjp2::Progression::Pcrl, openjp2::Progression::Cprl][p(8) as usize])
            .mct(p(12) == 1);
        if p(5) != 0 { e = e.resolutions(p(5)); }
        if p(9) != 0 { e = e.tile_size(p(9), p(10)); }
        let rates: Vec<f32> = a[11].split(',').map(|s| s.parse().unwrap()).collect();
        e = e.quality_layers(&rates);
        if p(13) == 1 { e = e.format(openjp2::Format::Jp2); }
        match e.encode(&img) {
            Ok(b) => { std::fs::write(&a[3], b).unwrap(); println!("OK"); }
            Err(er) => { println!("ERR {er}"); std::process::exit(1); }
        }
        return;
    }
    if a[1] == "enc" {
        let spec = std::fs::read_to_string(&a[2]).unwrap();
        let samples = std::fs::read(&a[3]).unwrap();
        match openjp2::diffhook::encode_spec(&spec, &samples) {
            Ok(b) => { std::fs::write(&a[4], b).unwrap(); println!("OK"); }
            Err(e) => { println!("ERR {e}"); std::process::exit(1); }
        }
        return;
    }
    let data = std::fs::read(&a[1]).unwrap();
    let reduce: u32 = a[3].parse().unwrap();
    let layers: u32 = a[4].parse().unwrap();
    let threads: usize = a[7].parse().unwrap();
    let mut d = openjp2::Decoder::new().reduce(reduce).layers(layers).threads(threads);
    if a[5] != "-" {
        let v: Vec<u32> = a[5].split(',').map(|s| s.parse().unwrap()).collect();
        d = d.region(v[0], v[1], v[2] - v[0], v[3] - v[1]);
    }
    if a[6] != "-" {
        let v: Vec<u16> = a[6].split(',').map(|s| s.parse().unwrap()).collect();
        d = d.components(&v);
    }
    let im = match d.decode(&data) {
        Ok(im) => im,
        Err(e) => {
            println!("ERR {e}");
            std::process::exit(1);
        }
    };
    let mut o = std::fs::File::create(&a[2]).unwrap();
    writeln!(o, "img {} {} {} {} n={} cs={:?}", im.x0, im.y0, im.width, im.height, im.components.len(), im.color_space).unwrap();
    for (i, k) in im.components.iter().enumerate() {
        writeln!(o, "comp {} w={} h={} dx={} dy={} prec={} sgnd={} ct={:?}", i, k.width, k.height, k.dx, k.dy, k.precision, k.signed as u8, k.channel_type).unwrap();
    }
    for k in &im.components {
        let mut buf = Vec::with_capacity(k.data.len() * 4);
        // The C dump writes 32-bit samples (C cannot decode wider ones).
        for v in &k.data { buf.extend_from_slice(&(v as i32).to_le_bytes()); }
        o.write_all(&buf).unwrap();
    }
    println!("OK");
}
