//! JPX (ITU-T T.801 Annex M) file structure for callers that composite:
//! codestreams, compositing layers (their codestreams and registration,
//! channel definitions, opacity) and the composition / animation
//! instructions, read from the top-level boxes without decoding.
//!
//! The rendering itself is left to the caller: M.5.3 leaves the resampling
//! for scaled instructions and the colour conversion between layers in
//! different colourspaces unspecified, so a decoder library cannot produce
//! "the" rendered result. Each layer's codestreams decode with
//! [`crate::Decoder::codestream`].

use crate::jp2::{parse_rreq, ReaderRequirements};
use crate::{Error, Result};

/// One codestream of a compositing layer and its registration
/// (Codestream Registration box, M.11.7.7, Table M.35).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LayerCodestream {
    /// Codestream index (Contiguous Codestream and Fragment Table boxes in
    /// file order, M.11.3), as for [`crate::Decoder::codestream`].
    pub codestream: u16,
    /// Reference-grid sample spacing on the registration grid (XR, YR).
    pub resolution: (u8, u8),
    /// Offset of the reference grid's top-left point (XO, YO).
    pub offset: (u8, u8),
}

/// The opacity of a compositing layer (Opacity box, M.11.7.6).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LayerOpacity {
    /// Otyp 0: the last channel is an opacity channel.
    LastChannel,
    /// Otyp 1: the last channel is a premultiplied opacity channel.
    LastChannelPremultiplied,
    /// Otyp 2: samples equal to these values in every channel are
    /// transparent (raw CV fields, sign-extended by the caller's depth).
    ChromaKey(Vec<Vec<u8>>),
}

/// One compositing layer (Compositing Layer Header box, M.11.7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompositingLayer {
    /// The codestreams making up the layer, in channel order (M.5.1.2).
    /// Without a Codestream Registration box: codestream `i` for layer `i`
    /// (M.5.1.1), at resolution (1, 1) and offset (0, 0).
    pub codestreams: Vec<LayerCodestream>,
    /// Registration grid size (XS, YS); (1, 1) without a registration box.
    pub grid: (u16, u16),
    /// Channel definitions (cn, typ, asoc), T.800 I.5.3.6. For the first
    /// layer using codestream 0 alone, includes JP2 header defaults unless
    /// overridden by a layer CDEF or OPCT. Other layers report explicit entries.
    pub channels: Vec<(u16, u16, u16)>,
    pub opacity: Option<LayerOpacity>,
    /// Label box text (M.11.13).
    pub label: Option<String>,
}

/// One render instruction (M.11.10.2.1, Table M.40) with the defaults of
/// absent parameters applied (None: "the layer's size").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Instruction {
    /// Placement of the (cropped) layer's top-left corner (XO, YO).
    pub offset: (u32, u32),
    /// Size the layer is scaled to on the render area (WIDTH, HEIGHT).
    pub size: Option<(u32, u32)>,
    /// PERSIST (true when absent).
    pub persist: bool,
    /// LIFE in timer ticks (0 when absent; 2^31 - 1: indefinite).
    pub life: u32,
    /// NEXT-USE (0 when absent).
    pub next_use: u32,
    /// Crop rectangle (XC, YC, WC, HC); None: the whole layer.
    pub crop: Option<(u32, u32, u32, u32)>,
}

/// An Instruction Set box (M.11.10.2, Table M.39).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct InstructionSet {
    /// Ityp flags as signalled.
    pub ityp: u16,
    /// REPT: repetitions after the first execution (65535: indefinitely).
    pub repeat: u16,
    /// TICK: timer tick in milliseconds.
    pub tick: u32,
    pub instructions: Vec<Instruction>,
}

/// The Composition box (M.11.10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Composition {
    /// Render area (WIDTH, HEIGHT) of the Composition Options box.
    pub width: u32,
    pub height: u32,
    /// LOOP (255: indefinitely).
    pub loop_count: u8,
    pub sets: Vec<InstructionSet>,
}

impl Composition {
    /// The instructions in execution order (each set repeated REPT times;
    /// an indefinite repeat counts once), each with the compositing layer
    /// it renders by the assignment rule of M.5.3.2.2: the first instruction
    /// takes layer 0, an instruction with NEXT-USE n hands its layer on to
    /// the instruction n later, and any other instruction takes the next
    /// layer not used yet. The sequence ends at the first instruction
    /// without a layer (`num_layers` layers exist, M.5.3) and after at most
    /// 2^20 instructions.
    pub fn schedule(&self, num_layers: usize) -> Vec<(Instruction, usize)> {
        const CAP: usize = 1 << 20;
        let mut flat: Vec<&Instruction> = Vec::new();
        'sets: for set in &self.sets {
            let reps = if set.repeat == 65535 { 1 } else { usize::from(set.repeat) + 1 };
            for _ in 0..reps {
                for ins in &set.instructions {
                    if flat.len() >= CAP {
                        break 'sets;
                    }
                    flat.push(ins);
                }
                if set.instructions.is_empty() {
                    break;
                }
            }
        }
        let mut assigned: Vec<Option<usize>> = vec![None; flat.len()];
        let mut next_layer = 0usize;
        let mut out = Vec::new();
        for (k, ins) in flat.iter().enumerate() {
            let layer = match assigned[k] {
                Some(l) => l,
                None => {
                    if next_layer >= num_layers {
                        break;
                    }
                    next_layer += 1;
                    next_layer - 1
                }
            };
            if ins.next_use > 0 {
                if let Some(slot) = k.checked_add(ins.next_use as usize).and_then(|i| assigned.get_mut(i)) {
                    *slot = Some(layer);
                }
            }
            out.push(((*ins).clone(), layer));
        }
        out
    }
}

/// The JPX structure of a file (see the module documentation).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct JpxInfo {
    /// Number of codestreams (Contiguous Codestream and Fragment Table
    /// boxes).
    pub codestreams: usize,
    /// The compositing layers: one per Compositing Layer Header box, or,
    /// without any, one per codestream (M.5.1.1).
    pub layers: Vec<CompositingLayer>,
    /// The layers come from Compositing Layer Header boxes.
    pub explicit_layers: bool,
    pub composition: Option<Composition>,
    pub reader_requirements: Option<ReaderRequirements>,
}

fn be(d: &[u8], at: usize, n: usize) -> Option<u64> {
    d.get(at..at + n).map(|s| s.iter().fold(0u64, |a, &b| a << 8 | u64::from(b)))
}

/// Boxes `(type, body)` of `d`; None on a malformed box length.
fn boxes(d: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    let mut out = Vec::new();
    let mut p = 0usize;
    while p < d.len() {
        let len = be(d, p, 4)? as usize;
        let ty: [u8; 4] = d.get(p + 4..p + 8)?.try_into().ok()?;
        let (start, end) = match len {
            0 => (p + 8, d.len()),
            1 => {
                let l = usize::try_from(be(d, p + 8, 8)?).ok()?;
                (p + 16, p.checked_add(l)?)
            }
            l => (p + 8, p.checked_add(l)?),
        };
        if start > end || end > d.len() {
            return None;
        }
        out.push((ty, &d[start..end]));
        p = end;
    }
    Some(out)
}

fn parse_inst(b: &[u8]) -> Option<InstructionSet> {
    let ityp = be(b, 0, 2)? as u16;
    let repeat = be(b, 2, 2)? as u16;
    let tick = be(b, 4, 4)? as u32;
    // Ityp: bit 0 XO/YO, bit 1 WIDTH/HEIGHT, bit 2 LIFE/PERSIST/NEXT-USE
    // (Table M.38; Table M.40 prints bit 3), bit 5 crop.
    let size = 8 * usize::from(ityp & 1 != 0)
        + 8 * usize::from(ityp & 2 != 0)
        + 8 * usize::from(ityp & 4 != 0)
        + 16 * usize::from(ityp & 0x20 != 0);
    let mut instructions = Vec::new();
    let mut p = 8usize;
    if size > 0 {
        while p < b.len() {
            let s = b.get(p..p + size)?;
            let mut q = 0usize;
            let mut take = || {
                q += 4;
                be(s, q - 4, 4).map(|v| v as u32)
            };
            let mut ins = Instruction { persist: true, ..Default::default() };
            if ityp & 1 != 0 {
                ins.offset = (take()?, take()?);
            }
            if ityp & 2 != 0 {
                ins.size = Some((take()?, take()?));
            }
            if ityp & 4 != 0 {
                let v = take()?;
                ins.persist = v >> 31 != 0;
                ins.life = v & 0x7fff_ffff;
                ins.next_use = take()?;
            }
            if ityp & 0x20 != 0 {
                ins.crop = Some((take()?, take()?, take()?, take()?));
            }
            instructions.push(ins);
            p += size;
        }
    }
    Some(InstructionSet { ityp, repeat, tick, instructions })
}

// The default JP2 header describes the first layer's channels. Each
// chroma-key field occupies a whole number of bytes at its own depth.
fn key_fields(header: &[u8], n: usize, mut data: &[u8]) -> Option<Vec<Vec<u8>>> {
    let children = boxes(header)?;
    let get = |kind: &[u8; 4]| children.iter().find(|(t, _)| t == kind).map(|(_, b)| *b);
    let bpc = *get(b"ihdr")?.get(10)?;
    let bpcc = get(b"bpcc");
    let palette = get(b"pclr");
    let component = |i| if bpc == 255 { bpcc?.get(i).copied() } else { Some(bpc) };
    let cmap = get(b"cmap");
    let mut fields = Vec::with_capacity(n);
    for i in 0..n {
        let code = if let Some(map) = cmap {
            let entry = map.get(i * 4..i * 4 + 4)?;
            match entry[2] {
                0 => component(be(entry, 0, 2)? as usize)?,
                1 => *palette?.get(3 + usize::from(entry[3]))?,
                _ => return None,
            }
        } else {
            component(i)?
        };
        let (field, rest) = data.split_at_checked(usize::from(code & 127) / 8 + 1)?;
        fields.push(field.to_vec());
        data = rest;
    }
    data.is_empty().then_some(fields)
}

fn parse_cdef(d: &[u8]) -> Option<Vec<(u16, u16, u16)>> {
    let n = be(d, 0, 2)? as usize;
    if d.len() != 2 + 6 * n {
        return None;
    }
    Some(d[2..]
        .as_chunks::<6>()
        .0
        .iter()
        .map(|e| (u16::from_be_bytes([e[0], e[1]]), u16::from_be_bytes([e[2], e[3]]), u16::from_be_bytes([e[4], e[5]])))
        .collect())
}

fn parse_layer(body: &[u8], header: Option<&[u8]>) -> Option<CompositingLayer> {
    let mut layer = CompositingLayer { grid: (1, 1), ..Default::default() };
    let children = boxes(body)?;
    // Registration may follow OPCT. Only stream 0 alone is described by
    // the JP2 header depths we use to split the chroma key.
    let header = header.filter(|_| children.iter().all(|(ty, d)| {
        ty != b"creg" || (d.len() == 10 && d[4..6] == [0, 0])
    }));
    for (ty, d) in children {
        match &ty {
            b"creg" => {
                layer.grid = (be(d, 0, 2)? as u16, be(d, 2, 2)? as u16);
                if (d.len() - 4) % 6 != 0 {
                    return None;
                }
                for e in d[4..].as_chunks::<6>().0 {
                    layer.codestreams.push(LayerCodestream {
                        codestream: u16::from_be_bytes([e[0], e[1]]),
                        resolution: (e[2], e[3]),
                        offset: (e[4], e[5]),
                    });
                }
            }
            b"cdef" => layer.channels = parse_cdef(d)?,
            b"opct" => {
                layer.opacity = Some(match *d.first()? {
                    0 => LayerOpacity::LastChannel,
                    1 => LayerOpacity::LastChannelPremultiplied,
                    2 => {
                        let n = usize::from(*d.get(1)?);
                        let rest = &d[2..];
                        if n == 0 || rest.len() < n {
                            return None;
                        }
                        if let Some(fields) = header.and_then(|h| key_fields(h, n, rest)) {
                            LayerOpacity::ChromaKey(fields)
                        } else if rest.len() % n == 0 {
                            LayerOpacity::ChromaKey(rest.chunks(rest.len() / n).map(<[u8]>::to_vec).collect())
                        } else {
                            LayerOpacity::ChromaKey(vec![rest.to_vec()])
                        }
                    }
                    _ => return None,
                });
            }
            b"lbl " => layer.label = Some(String::from_utf8_lossy(d).into_owned()),
            _ => {}
        }
    }
    Some(layer)
}

impl JpxInfo {
    /// Reads the JPX structure of a JP2-family file (also a plain JP2 file:
    /// one codestream, one layer). Malformed boxes are errors.
    pub fn parse(data: &[u8]) -> Result<JpxInfo> {
        let bad = |m: &str| Error::InvalidData(format!("JPX: {m}"));
        let top = boxes(data).ok_or_else(|| bad("malformed box structure"))?;
        if top.first().map(|b| &b.0) != Some(b"jP  ") {
            return Err(bad("not a JP2-family file"));
        }
        let mut info = JpxInfo::default();
        let mut layers = Vec::new();
        let mut header = None;
        for (ty, d) in &top {
            match ty {
                b"jp2c" | b"ftbl" => info.codestreams += 1,
                b"rreq" => info.reader_requirements = parse_rreq(d),
                b"jp2h" => header = Some(*d),
                b"jplh" => {
                    let defaults = if layers.is_empty() { header } else { None };
                    layers.push(parse_layer(d, defaults).ok_or_else(|| bad("malformed Compositing Layer Header box"))?);
                }
                b"comp" => {
                    let sub = boxes(d).ok_or_else(|| bad("malformed Composition box"))?;
                    let Some((b"copt", o)) = sub.first().map(|(t, b)| (t, *b)) else {
                        return Err(bad("Composition box without Composition Options box"));
                    };
                    let (h, w, l) = (be(o, 0, 4), be(o, 4, 4), be(o, 8, 1));
                    let (Some(h), Some(w), Some(l)) = (h, w, l) else {
                        return Err(bad("malformed Composition Options box"));
                    };
                    let mut c = Composition { width: w as u32, height: h as u32, loop_count: l as u8, sets: Vec::new() };
                    for (t, b) in &sub[1..] {
                        if t == b"inst" {
                            c.sets.push(parse_inst(b).ok_or_else(|| bad("malformed Instruction Set box"))?);
                        }
                    }
                    info.composition = Some(c);
                }
                _ => {}
            }
        }
        info.explicit_layers = !layers.is_empty();
        if layers.is_empty() {
            layers = (0..info.codestreams).map(|_| CompositingLayer { grid: (1, 1), ..Default::default() }).collect();
        }
        for (i, l) in layers.iter_mut().enumerate() {
            if l.codestreams.is_empty() {
                l.codestreams.push(LayerCodestream { codestream: i.min(65535) as u16, resolution: (1, 1), offset: (0, 0) });
            }
        }
        if let (Some(first), Some(header)) = (layers.first_mut(), header) {
            if first.channels.is_empty() && first.opacity.is_none()
                && matches!(first.codestreams.as_slice(), [LayerCodestream { codestream: 0, .. }])
            {
                let children = boxes(header).ok_or_else(|| bad("malformed JP2 Header box"))?;
                if let Some((_, d)) = children.iter().find(|(t, _)| t == b"cdef") {
                    first.channels = parse_cdef(d).ok_or_else(|| bad("malformed Channel Definition box"))?;
                }
            }
        }
        info.layers = layers;
        Ok(info)
    }
}
