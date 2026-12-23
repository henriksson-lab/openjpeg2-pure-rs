//! JPX (ITU-T T.801 Annex M) reading: several codestreams, fragment
//! tables (in the file and in caller-supplied local files), the Reader
//! Requirements box and the Opacity / Channel Definition boxes of a
//! Compositing Layer Header box. The files are assembled from JP2 output.

use openjp2::{AlphaMode, ChannelType, ColorSpace, Decoder, Encoder, Format, Image, ImageComponent, LayerOpacity, OutputFormat};

fn image(w: u32, h: u32, n: u32, seed: i32) -> Image {
    let comps = (0..n)
        .map(|c| {
            let data = (0..w * h).map(|i| (i as i32 * 7 + seed * 31 + c as i32 * 50) % 251).collect();
            ImageComponent::new(w, h, 8, false, data).unwrap()
        })
        .collect();
    Image::new(w, h, if n >= 3 { ColorSpace::Srgb } else { ColorSpace::Greyscale }, comps).unwrap()
}

fn bx(ty: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(ty);
    v.extend_from_slice(body);
    v
}

/// Top-level boxes of a file: (type, whole box bytes).
fn boxes(f: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + 8 <= f.len() {
        let mut l = u32::from_be_bytes(f[p..p + 4].try_into().unwrap()) as usize;
        if l == 0 {
            l = f.len() - p;
        }
        out.push((f[p + 4..p + 8].try_into().unwrap(), f[p..p + l].to_vec()));
        p += l;
    }
    out
}

fn jp2(img: &Image) -> Vec<u8> {
    Encoder::new().format(Format::Jp2).resolutions(3).encode(img).unwrap()
}

/// The codestream inside a JP2 file.
fn codestream(f: &[u8]) -> Vec<u8> {
    boxes(f).into_iter().find(|(t, _)| t == b"jp2c").unwrap().1[8..].to_vec()
}

/// Signature, ftyp (brand jpx) and jp2h of `f`, then `rest`.
fn jpx(f: &[u8], extra_after_ftyp: &[u8], rest: &[Vec<u8>]) -> Vec<u8> {
    let b = boxes(f);
    let mut out = b[0].1.clone();
    out.extend(bx(b"ftyp", b"jpx \0\0\0\0jpx jp2 "));
    out.extend_from_slice(extra_after_ftyp);
    out.extend(b.iter().find(|(t, _)| t == b"jp2h").unwrap().1.clone());
    for r in rest {
        out.extend_from_slice(r);
    }
    out
}

#[test]
fn second_codestream_is_selectable() {
    let (a, b) = (image(24, 16, 1, 1), image(24, 16, 1, 2));
    let (fa, fb) = (jp2(&a), jp2(&b));
    let f = jpx(&fa, &[], &[bx(b"jp2c", &codestream(&fa)), bx(b"jp2c", &codestream(&fb))]);
    assert_eq!(Decoder::new().decode(&f).unwrap().components, a.components);
    assert_eq!(Decoder::new().codestream(1).decode(&f).unwrap().components, b.components);
    let e = Decoder::new().codestream(2).decode(&f).unwrap_err().to_string();
    assert!(e.contains("2 codestream"), "{e}");
    // A raw codestream has only codestream 0.
    assert!(Decoder::new().codestream(1).decode(&codestream(&fa)).is_err());
}

/// Fragment Table box: `frags` (offset, length, data reference).
fn ftbl(frags: &[(u64, u32, u16)]) -> Vec<u8> {
    let mut l = (frags.len() as u16).to_be_bytes().to_vec();
    for &(o, n, d) in frags {
        l.extend_from_slice(&o.to_be_bytes());
        l.extend_from_slice(&n.to_be_bytes());
        l.extend_from_slice(&d.to_be_bytes());
    }
    bx(b"ftbl", &bx(b"flst", &l))
}

#[test]
fn fragments_in_the_file_and_in_local_files() {
    let (a, b) = (image(32, 20, 3, 3), image(32, 20, 3, 4));
    let (fa, fb) = (jp2(&a), jp2(&b));
    let (ca, cb) = (codestream(&fa), codestream(&fb));
    // Codestream 0 contiguous; codestream 1 in three pieces: the first and
    // last in this file (in a free box), the middle one in another file.
    let k1 = cb.len() / 3;
    let k2 = 2 * cb.len() / 3;
    let head = jpx(&fa, &[], &[bx(b"jp2c", &ca)]);
    let table_len = ftbl(&[(0, 0, 0); 3]).len();
    let mut url = vec![0u8; 4];
    url.extend_from_slice(b"file:part.bin\0");
    let dtbl = bx(b"dtbl", &[&1u16.to_be_bytes()[..], &bx(b"url ", &url)].concat());
    let free_at = (head.len() + table_len + dtbl.len() + 8) as u64;
    let p0 = (free_at, k1 as u32, 0u16);
    let p2 = (free_at + k1 as u64, (cb.len() - k2) as u32, 0u16);
    let p1 = (5u64, (k2 - k1) as u32, 1u16);
    let mut f = head.clone();
    f.extend(ftbl(&[p0, p1, p2]));
    f.extend(dtbl);
    f.extend(bx(b"free", &[&cb[..k1], &cb[k2..]].concat()));
    let dir = std::env::temp_dir().join(format!("openjp2_jpx_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let part = dir.join("part.bin");
    std::fs::write(&part, [&[9u8; 5][..], &cb[k1..k2]].concat()).unwrap();

    assert_eq!(Decoder::new().decode(&f).unwrap().components, a.components);
    let e = Decoder::new().codestream(1).decode(&f).unwrap_err().to_string();
    assert!(e.contains("data reference 1") && e.contains("file:part.bin"), "{e}");
    let out = Decoder::new().codestream(1).data_reference(1, &part).decode(&f).unwrap();
    assert_eq!(out.components, b.components);
    // A fragment beyond the end of its file.
    std::fs::write(&part, &cb[k1..k2 - 1]).unwrap();
    assert!(Decoder::new().codestream(1).data_reference(1, &part).decode(&f).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reader_requirements_are_reported() {
    let a = image(16, 16, 1, 5);
    let fa = jp2(&a);
    // ML 1, FUAM 0x80, DCM 0x40, NSF 2: (5, 0x80), (12, 0x40), NVF 0.
    let rreq = bx(b"rreq", &[1, 0x80, 0x40, 0, 2, 0, 5, 0x80, 0, 12, 0x40, 0, 0]);
    let f = jpx(&fa, &rreq, &[bx(b"jp2c", &codestream(&fa))]);
    let info = Decoder::new().inspect(&f).unwrap();
    let r = info.reader_requirements.unwrap();
    assert_eq!((r.fully_understand_mask, r.decode_completely_mask), (0x80, 0x40));
    assert_eq!(r.standard_features, vec![(5, 0x80), (12, 0x40)]);
    // A malformed box is ignored with a warning.
    let f = jpx(&fa, &bx(b"rreq", &[3, 0]), &[bx(b"jp2c", &codestream(&fa))]);
    assert!(Decoder::new().inspect(&f).unwrap().reader_requirements.is_none());
    assert_eq!(Decoder::new().decode(&f).unwrap().components, a.components);
}

#[test]
fn opacity_box_sets_channel_types() {
    let a = image(16, 16, 4, 6);
    let fa = jp2(&a);
    for (otyp, want) in [(0u8, ChannelType::Opacity), (1, ChannelType::PremultipliedOpacity)] {
        let jplh = bx(b"jplh", &bx(b"opct", &[otyp]));
        let f = jpx(&fa, &[], &[jplh, bx(b"jp2c", &codestream(&fa))]);
        let out = Decoder::new().decode(&f).unwrap();
        let types: Vec<_> = out.components.iter().map(|c| c.channel_type).collect();
        assert_eq!(types, vec![ChannelType::Color, ChannelType::Color, ChannelType::Color, want]);
    }
    // Chroma key: four 8-bit values.
    let jplh = bx(b"jplh", &bx(b"opct", &[2, 4, 1, 2, 3, 4]));
    let f = jpx(&fa, &[], &[jplh, bx(b"jp2c", &codestream(&fa))]);
    assert_eq!(Decoder::new().inspect(&f).unwrap().chroma_key, Some(vec![1, 2, 3, 4]));
    // Malformed opacity boxes.
    for body in [&[][..], &[3], &[0, 1], &[2, 4, 1, 2, 3]] {
        let jplh = bx(b"jplh", &bx(b"opct", body));
        let f = jpx(&fa, &[], &[jplh, bx(b"jp2c", &codestream(&fa))]);
        assert!(Decoder::new().decode(&f).is_err(), "{body:?}");
    }
    // A channel definition in the compositing layer header.
    let cdef = [&4u16.to_be_bytes()[..], &[0, 0, 0, 0, 0, 1], &[0, 1, 0, 0, 0, 2], &[0, 2, 0, 0, 0, 3], &[0, 3, 0, 1, 0, 0]].concat();
    let f = jpx(&fa, &[], &[bx(b"jplh", &bx(b"cdef", &cdef)), bx(b"jp2c", &codestream(&fa))]);
    let out = Decoder::new().decode(&f).unwrap();
    assert_eq!(out.components[3].channel_type, ChannelType::Opacity);
}

#[test]
fn chroma_key_becomes_opacity() {
    let a = image(24, 16, 3, 3);
    let fa = jp2(&a);
    let key: Vec<u8> = (0..3).map(|c| a.components[c].data.as_i32().unwrap()[5] as u8).collect();
    let jplh = bx(b"jplh", &bx(b"opct", &[&[2u8, 3][..], &key].concat()));
    let f = jpx(&fa, &[], &[jplh, bx(b"jp2c", &codestream(&fa))]);
    let out = Decoder::new().decode(&f).unwrap();
    assert_eq!(out.components.len(), 4);
    assert_eq!(out.components[..3], a.components[..]);
    assert_eq!(out.components[3].channel_type, ChannelType::Opacity);
    let alpha = out.components[3].data.as_i32().unwrap();
    for (i, &v) in alpha.iter().enumerate() {
        let keyed = (0..3).all(|c| a.components[c].data.as_i32().unwrap()[i] == i32::from(key[c]));
        assert_eq!(v, if keyed { 0 } else { 255 }, "{i}");
    }
    assert_eq!(alpha[5], 0);
    // Packed RGBA takes the key as alpha.
    let px = Decoder::new().decode_to_u8(&f, OutputFormat::Rgba8 { alpha: AlphaMode::FromComponent(3) }).unwrap();
    assert_eq!(px.pixels[5 * 4 + 3], 0);
    assert_eq!(px.pixels[6 * 4 + 3], 255);
    // Turned off: the channels only.
    let out = Decoder::new().apply_chroma_key(false).decode(&f).unwrap();
    assert_eq!(out.components, a.components);
    let info = Decoder::new().inspect(&f).unwrap();
    assert_eq!(info.chroma_key, Some(key.iter().map(|&v| i64::from(v)).collect()));
    let j = info.jpx.unwrap();
    assert!(j.explicit_layers);
    assert_eq!(j.layers[0].opacity, Some(LayerOpacity::ChromaKey(key.iter().map(|&v| vec![v]).collect())));
}

#[test]
fn chroma_key_preserves_wide_samples_and_opacity_precision() {
    let key = 0x8000_0012u32;
    let mut samples = vec![i64::from(key); 64];
    samples[2] += 1;
    let wide = ImageComponent::new_i64(8, 8, 32, false, samples).unwrap();
    let mut gray = vec![7; 64];
    gray[1] = 8;
    let narrow = ImageComponent::new(8, 8, 8, false, gray).unwrap();
    for wide_first in [true, false] {
        let mut components = vec![wide.clone(), narrow.clone()];
        let mut values = [key.to_be_bytes().to_vec(), vec![7]];
        if !wide_first {
            components.reverse();
            values.reverse();
        }
        let a = Image::new(8, 8, ColorSpace::Greyscale, components).unwrap();
        let fa = jp2(&a);
        let body = [vec![2, 2], values.concat()].concat();
        let jplh = bx(b"jplh", &bx(b"opct", &body));
        let f = jpx(&fa, &[], &[jplh, bx(b"jp2c", &codestream(&fa))]);
        let layers = Decoder::new().inspect(&f).unwrap().jpx.unwrap().layers;
        assert_eq!(layers[0].opacity, Some(LayerOpacity::ChromaKey(values.to_vec())));
        let out = Decoder::new().decode(&f).unwrap();
        assert_eq!(out.components.len(), 3);
        let alpha = &out.components[2];
        assert_eq!(alpha.channel_type, ChannelType::Opacity);
        assert_eq!(alpha.precision, a.components[0].precision);
        assert_eq!(alpha.data.get(0), Some(0));
        assert_eq!(alpha.data.get(1), Some((1i64 << alpha.precision) - 1));
        let packed = Decoder::new().decode_to_u8(&f, OutputFormat::Gray8 { channel: 2 }).unwrap();
        assert_eq!(packed.pixels[..3], [0, 255, 255]);
    }
}

#[test]
fn compositing_layers_and_instructions() {
    let (a, b) = (image(24, 16, 1, 1), image(24, 16, 1, 2));
    let (fa, fb) = (jp2(&a), jp2(&b));
    // Layer 0: codestream 1; layer 1: codestreams 0 and 1 registered on a
    // 2 x 2 grid.
    let creg0 = [&1u16.to_be_bytes()[..], &1u16.to_be_bytes(), &1u16.to_be_bytes(), &[1, 1, 0, 0]].concat();
    let creg1 = [&2u16.to_be_bytes()[..], &2u16.to_be_bytes(), &0u16.to_be_bytes(), &[2, 2, 0, 0], &1u16.to_be_bytes(), &[2, 2, 1, 1]].concat();
    let copt = [&100u32.to_be_bytes()[..], &200u32.to_be_bytes(), &[255]].concat();
    // Ityp 0x05: XO/YO plus LIFE/PERSIST/NEXT-USE; REPT 1, TICK 40.
    let inst = |xo: u32, persist_life: u32, next: u32| [xo.to_be_bytes(), 7u32.to_be_bytes(), persist_life.to_be_bytes(), next.to_be_bytes()].concat();
    let iset = [&5u16.to_be_bytes()[..], &1u16.to_be_bytes(), &40u32.to_be_bytes(), &inst(3, 0x8000_0002, 2), &inst(9, 1, 0)].concat();
    let comp = bx(b"comp", &[bx(b"copt", &copt), bx(b"inst", &iset)].concat());
    let f = jpx(
        &fa,
        &[],
        &[bx(b"jplh", &[bx(b"lbl ", b"top"), bx(b"creg", &creg0)].concat()), bx(b"jplh", &bx(b"creg", &creg1)), comp, bx(b"jp2c", &codestream(&fa)), bx(b"jp2c", &codestream(&fb))],
    );
    let j = Decoder::new().inspect(&f).unwrap().jpx.unwrap();
    assert_eq!(j.codestreams, 2);
    assert_eq!(j.layers.len(), 2);
    assert_eq!(j.layers[0].label.as_deref(), Some("top"));
    assert_eq!(j.layers[0].codestreams[0].codestream, 1);
    assert_eq!(j.layers[1].grid, (2, 2));
    assert_eq!(j.layers[1].codestreams.iter().map(|c| (c.codestream, c.offset)).collect::<Vec<_>>(), vec![(0, (0, 0)), (1, (1, 1))]);
    let c = j.composition.as_ref().unwrap();
    assert_eq!((c.width, c.height, c.loop_count), (200, 100, 255));
    assert_eq!(c.sets[0].instructions.len(), 2);
    let i0 = &c.sets[0].instructions[0];
    assert_eq!((i0.offset, i0.persist, i0.life, i0.next_use), ((3, 7), true, 2, 2));
    assert!(!c.sets[0].instructions[1].persist);
    // Four instructions (REPT 1). M.5.3.2.2: instruction 0 takes layer 0
    // and hands it to instruction 2; instruction 1 takes layer 1;
    // instruction 2 reuses layer 0 and hands it on again; instruction 3
    // has none left: the sequence ends there.
    let sched: Vec<usize> = c.schedule(j.layers.len()).iter().map(|s| s.1).collect();
    assert_eq!(sched, vec![0, 1, 0]);
    // Each layer's codestreams decode by index.
    assert_eq!(Decoder::new().codestream(usize::from(j.layers[0].codestreams[0].codestream) as u32).decode(&f).unwrap().components, b.components);
    // A plain JP2 file has no JPX report.
    assert!(Decoder::new().inspect(&fa).unwrap().jpx.is_none());
    // Malformed composition boxes.
    for comp in [bx(b"comp", &bx(b"inst", &iset)), bx(b"comp", &[bx(b"copt", &copt[..5]), bx(b"inst", &iset)].concat())] {
        let f = jpx(&fa, &[], &[comp, bx(b"jp2c", &codestream(&fa))]);
        assert!(openjp2::JpxInfo::parse(&f).is_err());
    }
}

#[test]
fn chroma_key_uses_uniform_ihdr_precision_and_sign() {
    for (prec, signed, value, cv) in [(16, false, 0x1234, vec![0x12, 0x34]), (8, true, -1, vec![255])] {
        let plane = ImageComponent::new(8, 8, prec, signed, vec![value; 64]).unwrap();
        let base = jp2(&Image::new(8, 8, ColorSpace::Greyscale, vec![plane]).unwrap());
        let opct = [vec![2, 1], cv].concat();
        let layer = bx(b"jplh", &bx(b"opct", &opct));
        let f = jpx(&base, &[], &[layer, bx(b"jp2c", &codestream(&base))]);
        assert_eq!(Decoder::new().inspect(&f).unwrap().chroma_key, Some(vec![i64::from(value)]));
        assert_eq!(Decoder::new().decode(&f).unwrap().components[1].data, vec![0; 64]);
    }
}

#[test]
fn layer_channels_inherit_header_unless_overridden() {
    let mut gray = image(16, 8, 2, 1);
    gray.components[1].channel_type = ChannelType::Opacity;
    let base = jp2(&gray);
    let default = [(0, 0, 1), (1, 1, 0)];
    let plain = openjp2::JpxInfo::parse(&base).unwrap();
    assert_eq!(plain.layers[0].channels, default);
    let stream = bx(b"jp2c", &codestream(&base));
    let layer = bx(b"jplh", &bx(b"lbl ", b"gray"));
    let file = jpx(&base, &[], &[layer, stream.clone()]);
    assert_eq!(Decoder::new().inspect(&file).unwrap().jpx.unwrap().layers[0].channels, default);
    let override_channels = bx(b"cdef", &[0, 2, 0, 0, 0, 0, 0, 1, 0, 1, 0, 2, 0, 0]);
    let file = jpx(&base, &[], &[bx(b"jplh", &override_channels), stream.clone()]);
    let info = openjp2::JpxInfo::parse(&file).unwrap();
    assert_eq!(info.layers[0].channels, [(0, 0, 1), (1, 2, 0)]);
    let other = bx(b"creg", &[0, 1, 0, 1, 0, 1, 1, 1, 0, 0]);
    let file = jpx(&base, &[], &[bx(b"jplh", &other), stream.clone(), stream.clone()]);
    assert!(openjp2::JpxInfo::parse(&file).unwrap().layers[0].channels.is_empty());
    let file = jpx(&base, &[], &[bx(b"jplh", &bx(b"opct", &[0])), stream]);
    let info = openjp2::JpxInfo::parse(&file).unwrap();
    assert!(info.layers[0].channels.is_empty());
}

#[test]
fn schedule_ignores_next_use_beyond_sequence() {
    let mut composition = openjp2::Composition::default();
    let mut set = openjp2::InstructionSet::default();
    set.instructions.resize(3, Default::default());
    set.instructions[1].next_use = u32::MAX;
    composition.sets.push(set);
    let layers: Vec<_> = composition.schedule(3).into_iter().map(|(_, i)| i).collect();
    assert_eq!(layers, [0, 1, 2]);
}

#[test]
fn memory_limit_includes_chroma_key_opacity_plane() {
    let a = image(512, 512, 1, 0);
    let fa = jp2(&a);
    let layer = bx(b"jplh", &bx(b"opct", &[2, 1, 0]));
    let data = jpx(&fa, &[], &[layer, bx(b"jp2c", &codestream(&fa))]);
    // The source plane and the new opacity plane each use 1 MiB.
    let dec = Decoder::new().max_memory(1800 * 1024);
    assert!(matches!(dec.decode(&data), Err(openjp2::Error::ResourceExhausted(_))));
    assert_eq!(dec.apply_chroma_key(false).decode(&data).unwrap().components, a.components);
}

#[test]
fn fragment_lists_support_extended_lengths_and_report_memory_limits() {
    let source = image(16, 8, 1, 3);
    let base = jp2(&source);
    let bytes = codestream(&base);
    let mut prefix = jpx(&base, &[], &[]);
    let offset = prefix.len() as u64 + 8;
    prefix.extend(bx(b"free", &bytes));
    let table = ftbl(&[(offset, bytes.len() as u32, 0)]);
    let normal = [prefix.as_slice(), &table].concat();
    for limit in [0, bytes.len() as u64 - 1] {
        let dec = Decoder::new().max_memory(limit);
        assert!(matches!(dec.inspect(&normal), Err(openjp2::Error::ResourceExhausted(_))));
        assert!(matches!(dec.decode(&normal), Err(openjp2::Error::ResourceExhausted(_))));
    }
    assert!(Decoder::new().max_memory(bytes.len() as u64).inspect(&normal).is_ok());

    // Find the contiguous decode budget without assuming platform-specific
    // structure sizes. Fragment assembly needs the codestream in addition.
    let (mut low, mut high) = (0, 1 << 20);
    while low + 1 < high {
        let mid = (low + high) / 2;
        match Decoder::new().max_memory(mid).decode(&base) {
            Ok(_) => high = mid,
            Err(openjp2::Error::ResourceExhausted(_)) => low = mid,
            Err(e) => panic!("unexpected contiguous decode failure: {e}"),
        }
    }
    let required = high + bytes.len() as u64;
    assert!(matches!(Decoder::new().max_memory(required - 1).decode(&normal), Err(openjp2::Error::ResourceExhausted(_))));
    assert!(Decoder::new().max_memory(required).decode(&normal).is_ok());

    // The extended FLST header adds eight bytes to the child box.
    let mut extended = 1u32.to_be_bytes().to_vec();
    extended.extend_from_slice(b"flst");
    extended.extend_from_slice(&(table.len() as u64).to_be_bytes());
    extended.extend_from_slice(&table[16..]);
    let file = [prefix.as_slice(), &bx(b"ftbl", &extended)].concat();
    assert_eq!(Decoder::new().decode(&file).unwrap().components, source.components);

    let invalid = [prefix.as_slice(), &ftbl(&[(offset + 1, bytes.len() as u32 + 64, 0)])].concat();
    assert!(matches!(Decoder::new().inspect(&invalid), Err(openjp2::Error::InvalidData(_))));
}
