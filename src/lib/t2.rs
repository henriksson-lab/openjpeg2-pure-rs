//! Tier-2 coding: packet header/body encode and decode.
//!
//! Translated from the OpenJPEG core module `t2`.

use super::{bio, event, j2k, openjpeg, pi, tcd, tgt};
use core::{mem::size_of, ptr};
use openjpeg::opj_prog_order::Unknown;
const OPJ_PROFILE_CINEMA_4K: u16 = 0x0004;
const J2K_CP_CSTY_SOP: u32 = 0x02;
const J2K_CP_CSTY_EPH: u32 = 0x04;
const J2K_CCP_CBLKSTY_LAZY: u32 = 0x01;
const J2K_CCP_CBLKSTY_TERMALL: u32 = 0x04;
const J2K_CCP_CBLKSTY_HT: u32 = 0x40;
const J2K_CCP_CBLKSTY_HTMIXED: u32 = 0x80;
const OPJ_J2K_DEFAULT_NB_SEGS: u32 = 10;

// Translation scaffold for OpenJPEG core module `t2`.

/// Tier-2 packet encoding mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum T2Mode {
    ThresholdCalculation,
    FinalPass,
}

/// Errors returned while encoding or decoding tier-2 packets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum T2Error {
    PacketIterator,
    UnknownProgression,
    PacketHeader,
    SegmentTooLong,
    InsufficientOutputBuffer,
    InvalidPrecinct,
    ComponentSizeExceeded,
}

/// Result of parsing one packet header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PacketHeader {
    pub data_present: bool,
    pub bytes_read: u32,
}

/// Tier-2 packet coder state linking image geometry and coding parameters.
#[derive(Debug)]
pub struct T2<'a> {
    image: &'a mut openjpeg::opj_image,
    cp: &'a mut j2k::opj_cp,
}

/// Original C function: `opj_t2_putcommacode` (openjpeg/src/lib/openjp2/t2.c:167).
pub fn opj_t2_putcommacode(bio: &mut bio::Bio<'_>, mut n: i32) -> Result<(), bio::BioError> {
    n -= 1;
    while n >= 0 {
        bio.putbit(1)?;
        n -= 1;
    }
    bio.putbit(0)
}

/// Original C function: `opj_t2_getcommacode` (openjpeg/src/lib/openjp2/t2.c:175).
pub fn opj_t2_getcommacode(bio: &mut bio::Bio<'_>) -> Result<u32, bio::BioError> {
    let mut n = 0;
    while bio.read(1)? != 0 {
        n += 1;
    }
    Ok(n)
}

/// Original C function: `opj_t2_putnumpasses` (openjpeg/src/lib/openjp2/t2.c:184).
pub fn opj_t2_putnumpasses(bio: &mut bio::Bio<'_>, n: u32) -> Result<(), bio::BioError> {
    if n == 1 {
        bio.putbit(0)
    } else if n == 2 {
        bio.write(2, 2)
    } else if n <= 5 {
        bio.write(0xc | (n - 3), 4)
    } else if n <= 36 {
        bio.write(0x1e0 | (n - 6), 9)
    } else if n <= 164 {
        bio.write(0xff80 | (n - 37), 16)
    } else {
        Ok(())
    }
}

/// Original C function: `opj_t2_getnumpasses` (openjpeg/src/lib/openjp2/t2.c:199).
pub fn opj_t2_getnumpasses(bio: &mut bio::Bio<'_>) -> Result<u32, bio::BioError> {
    if bio.read(1)? == 0 {
        Ok(1)
    } else if bio.read(1)? == 0 {
        Ok(2)
    } else {
        let mut n = bio.read(2)?;
        if n != 3 {
            Ok(3 + n)
        } else {
            n = bio.read(5)?;
            if n != 31 {
                Ok(6 + n)
            } else {
                Ok(37 + bio.read(7)?)
            }
        }
    }
}

impl T2<'_> {
    /// Original C function: `opj_t2_encode_packets` (openjpeg/src/lib/openjp2/t2.c:219).
    ///
    /// Writes the packets of tile `p_tile_no` into `p_dest` and returns the
    /// number of bytes written. `cstr_info`, when given with `index_write`
    /// set, must carry a legacy tile/packet index array large enough for this
    /// tile (see [`cstr_packet`]).
    pub fn encode_packets(
        &mut self,
        p_tile_no: u32,
        p_tile: &mut tcd::opj_tcd_tile,
        p_maxlayers: u32,
        p_dest: &mut [u8],
        mut cstr_info: Option<&mut openjpeg::opj_codestream_info>,
        mut p_marker_info: Option<&mut tcd::opj_tcd_marker_info>,
        p_tp_num: u32,
        p_tp_pos: i32,
        p_pino: u32,
        p_t2_mode: T2Mode,
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, T2Error> {
        let l_image: &openjpeg::opj_image = self.image;
        let l_cp: &mut j2k::opj_cp = self.cp;
        let tileno = p_tile_no as usize;
        if tileno >= l_cp.tcps_storage.len() {
            return Err(T2Error::PacketIterator);
        }
        let mut cur = 0usize;
        let pocno = if l_cp.rsiz == OPJ_PROFILE_CINEMA_4K {
            2
        } else {
            1
        };
        let max_comp_size = l_cp.m_specific_param.m_enc.m_max_comp_size;
        let tp_on = l_cp.m_specific_param.m_enc.m_tp_on;
        let l_max_comp = if max_comp_size > 0 {
            l_image.numcomps
        } else {
            1
        };
        let mut l_pi =
            pi::opj_pi_initialise_encode(l_image, l_cp, p_tile_no, p_t2_mode, &mut *p_manager)
                .ok_or(T2Error::PacketIterator)?;

        if p_t2_mode == T2Mode::ThresholdCalculation {
            for compno in 0..l_max_comp {
                let mut l_comp_len = 0u32;
                for poc in 0..pocno {
                    if poc as usize >= l_pi.len() {
                        return Err(T2Error::PacketIterator);
                    }
                    let l_tp_num = compno;
                    pi::opj_pi_create_encode(
                        &mut l_pi[..],
                        l_cp,
                        p_tile_no,
                        poc,
                        l_tp_num,
                        p_tp_pos,
                        p_t2_mode,
                    );
                    pi::opj_pi_share_include(&mut l_pi, poc as usize);
                    let l_current_pi = &mut l_pi[poc as usize];
                    if l_current_pi.poc.prg == Unknown {
                        return Err(T2Error::UnknownProgression);
                    }
                    let l_tcp = &l_cp.tcps_storage[tileno];
                    while l_current_pi.next() {
                        if l_current_pi.layno < p_maxlayers {
                            let l_nb_bytes = opj_t2_encode_packet(
                                p_tile_no,
                                p_tile,
                                l_tcp,
                                l_current_pi,
                                &mut p_dest[cur..],
                                cstr_info.as_deref_mut(),
                                p_t2_mode,
                            )?;
                            l_comp_len = l_comp_len.wrapping_add(l_nb_bytes);
                            cur += l_nb_bytes as usize;
                        }
                    }
                    if max_comp_size != 0 && l_comp_len > max_comp_size {
                        return Err(T2Error::ComponentSizeExceeded);
                    }
                }
            }
        } else {
            // Packets of earlier progressions are already in the codestream
            // (see `opj_pi_mark_poc_included`).
            for prev in 0..p_pino {
                pi::opj_pi_mark_poc_included(&mut l_pi, l_cp, p_tile_no, prev);
            }
            pi::opj_pi_create_encode(
                &mut l_pi[..],
                l_cp,
                p_tile_no,
                p_pino,
                p_tp_num,
                p_tp_pos,
                p_t2_mode,
            );

            if p_pino as usize >= l_pi.len() {
                return Err(T2Error::PacketIterator);
            }
            pi::opj_pi_share_include(&mut l_pi, p_pino as usize);
            let l_current_pi = &mut l_pi[p_pino as usize];
            if l_current_pi.poc.prg == Unknown {
                return Err(T2Error::UnknownProgression);
            }

            if let Some(mi) = p_marker_info.as_deref_mut() {
                if mi.need_plt {
                    assert!(mi.packet_count == 0);
                    assert!(mi.p_packet_size.is_empty());
                    mi.p_packet_size = vec![
                        0;
                        pi::opj_get_encoding_packet_count(l_image, l_cp, p_tile_no)
                            as usize
                    ];
                }
            }

            let l_tcp = &l_cp.tcps_storage[tileno];
            while l_current_pi.next() {
                if l_current_pi.layno < p_maxlayers {
                    let l_nb_bytes = opj_t2_encode_packet(
                        p_tile_no,
                        p_tile,
                        l_tcp,
                        l_current_pi,
                        &mut p_dest[cur..],
                        cstr_info.as_deref_mut(),
                        p_t2_mode,
                    )?;
                    cur += l_nb_bytes as usize;

                    if let Some(mi) = p_marker_info.as_deref_mut() {
                        if mi.need_plt {
                            let Some(slot) = mi.p_packet_size.get_mut(mi.packet_count as usize)
                            else {
                                return Err(T2Error::PacketIterator);
                            };
                            *slot = l_nb_bytes;
                            mi.packet_count += 1;
                        }
                    }

                    if let Some(ci) = cstr_info.as_deref_mut() {
                        if ci.index_write != 0 {
                            let packno = ci.packno;
                            // SAFETY: see `cstr_packet`; the legacy index
                            // arrays are supplied by the caller (as in C).
                            unsafe {
                                let info_pk = cstr_packet(ci, p_tile_no, packno);
                                if packno == 0 {
                                    let info_tl = ci.tile.add(tileno);
                                    (*info_pk).start_pos = ((*info_tl).end_header + 1) as i64;
                                } else {
                                    let prev = cstr_packet(ci, p_tile_no, packno - 1);
                                    // C ternary: keep start_pos when (tp_on|POC) &&
                                    // start_pos != 0, else take prev.end_pos + 1.
                                    if !((tp_on || l_tcp.poc) && (*info_pk).start_pos != 0) {
                                        (*info_pk).start_pos = (*prev).end_pos + 1;
                                    }
                                }
                                (*info_pk).end_pos = (*info_pk).start_pos + l_nb_bytes as i64 - 1;
                                (*info_pk).end_ph_pos += (*info_pk).start_pos - 1;
                            }
                        }
                        ci.packno += 1;
                    }
                    p_tile.packno += 1;
                }
            }
        }

        Ok(cur as u32)
    }
}

/// Packet record `packno` of tile `tileno` in the legacy codestream index.
///
/// # Safety
///
/// `ci.tile` must point to at least `tileno + 1` tile records whose `packet`
/// array holds at least `packno + 1` entries. This index is only filled when
/// a caller passes `opj_codestream_info` (no caller in this crate does).
unsafe fn cstr_packet(
    ci: &mut openjpeg::opj_codestream_info,
    tileno: u32,
    packno: i32,
) -> *mut openjpeg::opj_packet_info {
    // SAFETY: guaranteed by the caller.
    unsafe { (*ci.tile.add(tileno as usize)).packet.add(packno as usize) }
}

/// Original C function: `opj_null_jas_fprintf` (openjpeg/src/lib/openjp2/t2.c:385).
pub fn opj_null_jas_fprintf() {}

/// Read-only packet-header bit reader.
///
/// Same semantics as C `opj_bio_read` / `opj_bio_inalign` /
/// `opj_bio_numbytes`, including the 0xff bit-stuffing rule and, like C,
/// yielding zero bits once the buffer is exhausted (the Rust `bio::Bio`
/// decoder fails instead, which made streams whose trailing packets are
/// missing undecodable where C reads them as empty packets).
///
/// It also borrows the codestream immutably: building a `&mut [u8]` over the
/// shared tile data, as `bio::Bio::decoder` requires, would be undefined
/// behaviour.
///
/// All header-parsing loops terminate on an endless stream of zero bits
/// (comma codes stop at the first 0, tag-tree decodes are bounded by their
/// threshold, and the zero-bitplane loop stops once `i` exceeds the 999 node
/// sentinel).
struct HeaderBits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    ct: u32,
}

impl<'a> HeaderBits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            buf: 0,
            ct: 0,
        }
    }

    /// C `opj_bio_bytein`: fails (after shifting) once the buffer is
    /// exhausted. Bit reads ignore that failure, like C `opj_bio_getbit`.
    #[inline]
    fn bytein(&mut self) -> Result<(), bio::BioError> {
        self.buf = (self.buf << 8) & 0xffff;
        self.ct = if self.buf == 0xff00 { 7 } else { 8 };
        let &b = self.data.get(self.pos).ok_or(bio::BioError::EndOfBuffer)?;
        self.buf |= u32::from(b);
        self.pos += 1;
        Ok(())
    }

    /// Reads `n` (0..=32) bits, MSB first. `n == 0` yields 0 like C.
    #[inline]
    fn read(&mut self, n: u32) -> Result<u32, bio::BioError> {
        debug_assert!(n <= 32);
        let mut v = 0u32;
        let mut remaining = n;
        while remaining != 0 {
            if self.ct == 0 {
                // Past the end C reads zero bits (the error is ignored).
                let _ = self.bytein();
            }
            let chunk = remaining.min(self.ct);
            self.ct -= chunk;
            let mask = (1u32 << chunk) - 1;
            v = (v << chunk) | ((self.buf >> self.ct) & mask);
            remaining -= chunk;
        }
        Ok(v)
    }

    /// C `opj_bio_inalign`: fails if a stuffed 0xff byte is the last byte
    /// of the buffer.
    fn inalign(&mut self) -> Result<(), bio::BioError> {
        if (self.buf & 0xff) == 0xff {
            self.bytein()?;
        }
        self.ct = 0;
        Ok(())
    }

    #[inline]
    fn numbytes(&self) -> usize {
        self.pos
    }

    fn getcommacode(&mut self) -> Result<u32, bio::BioError> {
        let mut n = 0u32;
        while self.read(1)? != 0 {
            n = n.saturating_add(1);
        }
        Ok(n)
    }

    fn getnumpasses(&mut self) -> Result<u32, bio::BioError> {
        if self.read(1)? == 0 {
            Ok(1)
        } else if self.read(1)? == 0 {
            Ok(2)
        } else {
            let n = self.read(2)?;
            if n != 3 {
                Ok(3 + n)
            } else {
                let n = self.read(5)?;
                if n != 31 {
                    Ok(6 + n)
                } else {
                    Ok(37 + self.read(7)?)
                }
            }
        }
    }
}

impl tgt::TgtBitReader for HeaderBits<'_> {
    #[inline]
    fn read_bit(&mut self) -> Result<u32, bio::BioError> {
        self.read(1)
    }
}

/// Upper bound on segments per code-block. Per ISO 15444-1 B.10.6 a
/// code-block has at most 3 * 37 - 2 = 109 coding passes (HT: far fewer
/// segments), so this is generous for valid streams while bounding memory
/// growth driven by corrupt packet headers (C has no bound).
const T2_MAX_SEGS_PER_CBLK: u32 = 8192;

/// Returns the first `cw * ch` decoder code-blocks of a precinct, or an error
/// if the precinct does not actually own that many.
#[inline]
fn prc_dec_cblks(
    cblks: &mut [tcd::opj_tcd_cblk_dec],
    cw: u32,
    ch: u32,
) -> Result<&mut [tcd::opj_tcd_cblk_dec], T2Error> {
    let nb = (cw as usize)
        .checked_mul(ch as usize)
        .ok_or(T2Error::InvalidPrecinct)?;
    cblks.get_mut(..nb).ok_or(T2Error::InvalidPrecinct)
}

/// Borrows resolution `resno` of component `compno` of the tile.
#[inline]
fn tile_res_mut(
    tile: &mut tcd::opj_tcd_tile,
    compno: u32,
    resno: u32,
) -> Result<&mut tcd::opj_tcd_resolution, T2Error> {
    tile.comps
        .get_mut(compno as usize)
        .and_then(|c| c.resolutions_storage.get_mut(resno as usize))
        .ok_or(T2Error::InvalidPrecinct)
}

/// Locates a PPM/PPT read cursor (`data`, `len`) inside its owning buffer
/// and returns it as a byte range, or `None` if the cursor does not lie
/// within `storage` (instead of trusting the raw pointer).
fn ppx_range(storage: &[u8], off: usize, len: u32) -> Option<core::ops::Range<usize>> {
    if len == 0 {
        // C reads zero bits from an empty buffer (an empty packet).
        return Some(0..0);
    }
    let end = off.checked_add(len as usize)?;
    (end <= storage.len()).then_some(off..end)
}

impl T2<'_> {
    /// Original C function: `opj_t2_decode_packets` (openjpeg/src/lib/openjp2/t2.c:393).
    pub fn decode_packets(
        &mut self,
        p_tile_no: u32,
        p_tile: &mut tcd::opj_tcd_tile,
        win_x0: u32,
        win_y0: u32,
        win_x1: u32,
        win_y1: u32,
        p_src: &[u8],
        p_manager: &mut dyn event::EventReporter,
    ) -> Result<u32, T2Error> {
        if p_tile_no as usize >= self.cp.tcps_storage.len()
            || self.cp.tcps != self.cp.tcps_storage.as_mut_ptr()
        {
            return Err(T2Error::PacketIterator);
        }
        let numcomps = self.image.numcomps as usize;
        let mut l_pi = pi::opj_pi_create_decode(self.image, self.cp, p_tile_no, p_manager)
            .ok_or(T2Error::PacketIterator)?;

        // SAFETY: `tcps` points at `tcps_storage` (checked above) and the index
        // is in bounds. The tcp lives in the Vec's heap buffer, disjoint from
        // the `opj_cp` fields (`ppm_*`, `strict`) that are accessed through
        // `self.cp` while this reference is alive; `tcps_storage` itself is not
        // touched (nor resized) until the reference is dropped.
        let l_tcp: &mut j2k::opj_tcp = unsafe { &mut *self.cp.tcps.add(p_tile_no as usize) };

        let mut cur = 0usize;
        let npocs = (l_tcp.numpocs as usize + 1).min(l_pi.len());
        for pino in 0..npocs {
            pi::opj_pi_share_include(&mut l_pi, pino);
            let l_current_pi = &mut l_pi[pino];

            if l_current_pi.poc.prg == Unknown {
                return Err(T2Error::UnknownProgression);
            }
            let mut first_pass_failed = vec![true; numcomps];

            while l_current_pi.next() {
                let compno = l_current_pi.compno;
                let resno = l_current_pi.resno;
                let precno = l_current_pi.precno as usize;
                if compno as usize >= numcomps.min(p_tile.comps.len()) {
                    return Err(T2Error::InvalidPrecinct);
                }

                let skip_packet = if l_current_pi.layno >= l_tcp.num_layers_to_decode {
                    true
                } else {
                    let tilec = &p_tile.comps[compno as usize];
                    if resno >= tilec.minimum_num_resolutions {
                        true
                    } else {
                        let res = tilec
                            .resolutions_storage
                            .get(resno as usize)
                            .ok_or(T2Error::InvalidPrecinct)?;
                        let mut skip = true;
                        for band in res.bands.iter().take(res.numbands as usize) {
                            let prec = band
                                .precincts_storage
                                .get(precno)
                                .ok_or(T2Error::InvalidPrecinct)?;
                            if tcd::opj_tcd_is_subband_area_of_interest(
                                l_tcp,
                                self.image,
                                p_tile,
                                win_x0,
                                win_y0,
                                win_x1,
                                win_y1,
                                compno,
                                resno,
                                band.bandno,
                                prec.x0 as u32,
                                prec.y0 as u32,
                                prec.x1 as u32,
                                prec.y1 as u32,
                            ) {
                                skip = false;
                                break;
                            }
                        }
                        skip
                    }
                };

                let remaining = &p_src[cur..];
                let l_nb_bytes_read = if !skip_packet {
                    first_pass_failed[compno as usize] = false;
                    let bytes_read = self.decode_packet(p_tile, l_tcp, l_current_pi, remaining)?;
                    if let Some(l_img_comp) = self.image.comps_storage.get_mut(compno as usize) {
                        l_img_comp.resno_decoded = resno.max(l_img_comp.resno_decoded);
                    }
                    bytes_read
                } else {
                    self.skip_packet(p_tile, l_tcp, l_current_pi, remaining)?
                };

                if first_pass_failed[compno as usize] {
                    if let Some(l_img_comp) = self.image.comps_storage.get_mut(compno as usize) {
                        if l_img_comp.resno_decoded == 0 {
                            l_img_comp.resno_decoded = p_tile.comps[compno as usize]
                                .minimum_num_resolutions
                                .saturating_sub(1);
                        }
                    }
                }

                if l_nb_bytes_read as usize > remaining.len() {
                    return Err(T2Error::SegmentTooLong);
                }
                cur += l_nb_bytes_read as usize;
            }
        }

        Ok(cur as u32)
    }
}

impl<'a> T2<'a> {
    /// Original C function: `opj_t2_create` (openjpeg/src/lib/openjp2/t2.c:599).
    pub fn create(p_image: &'a mut openjpeg::opj_image, p_cp: &'a mut j2k::opj_cp) -> Box<T2<'a>> {
        Box::new(T2 {
            image: p_image,
            cp: p_cp,
        })
    }
}

impl T2<'_> {
    /// Original C function: `opj_t2_decode_packet` (openjpeg/src/lib/openjp2/t2.c:620).
    pub fn decode_packet(
        &mut self,
        p_tile: &mut tcd::opj_tcd_tile,
        p_tcp: &mut j2k::opj_tcp,
        p_pi: &mut pi::PiIterator<'_>,
        p_src: &[u8],
    ) -> Result<u32, T2Error> {
        let header = self.read_packet_header(p_tile, p_tcp, p_pi, p_src)?;
        let mut l_nb_total_bytes_read = header.bytes_read;

        if header.data_present {
            let body = p_src
                .get(header.bytes_read as usize..)
                .ok_or(T2Error::PacketHeader)?;
            let l_nb_bytes_read = match self.read_packet_data(p_tile, p_pi, body) {
                Ok(bytes_read) => bytes_read,
                Err(_) => {
                    return Err(T2Error::SegmentTooLong);
                }
            };
            l_nb_total_bytes_read += l_nb_bytes_read;
        }

        Ok(l_nb_total_bytes_read)
    }
}

/// Original C function: `opj_t2_encode_packet` (openjpeg/src/lib/openjp2/t2.c:662).
///
/// Encodes the packet at the iterator position of `pi` into `dest` and
/// returns its length. Inconsistent tile structures (missing precincts,
/// code-blocks, layers or passes) are reported as errors instead of being
/// accessed out of bounds as in C.
pub fn opj_t2_encode_packet(
    tileno: u32,
    tile: &mut tcd::opj_tcd_tile,
    tcp: &j2k::opj_tcp,
    pi: &mut pi::PiIterator<'_>,
    dest: &mut [u8],
    mut cstr_info: Option<&mut openjpeg::opj_codestream_info>,
    p_t2_mode: T2Mode,
) -> Result<u32, T2Error> {
    let insufficient = |pi: &pi::PiIterator<'_>| {
        if p_t2_mode == T2Mode::FinalPass {
            pi.emit(
                event::EventKind::Error,
                "opj_t2_encode_packet(): insufficient output buffer",
            );
        }
        T2Error::InsufficientOutputBuffer
    };
    let invalid_precinct = |pi: &pi::PiIterator<'_>| {
        pi.emit(
            event::EventKind::Error,
            "opj_t2_encode_packet(): invalid precinct",
        );
        T2Error::InvalidPrecinct
    };
    // `c` is the write cursor into `dest` (C: `c - dest`).
    let mut c = 0usize;
    let compno = pi.compno;
    let resno = pi.resno;
    let precno = pi.precno;
    let layno = pi.layno as usize;
    let packet_empty = false;
    let packno = tile.packno;

    if (tcp.csty & J2K_CP_CSTY_SOP) != 0 {
        let Some(sop) = dest.get_mut(c..c + 6) else {
            return Err(insufficient(pi));
        };
        sop.copy_from_slice(&[
            255,
            145,
            0,
            4,
            ((packno >> 8) & 0xff) as u8,
            (packno & 0xff) as u8,
        ]);
        c += 6;
    }

    // HT code-blocks follow the T.814 B.2 / B.3 segment rules.
    let ht_cblksty = tcp
        .tccps_storage
        .get(compno as usize)
        .map_or(0, |tccp| tccp.cblksty)
        & (J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED);
    let ht_cblksty = if ht_cblksty & J2K_CCP_CBLKSTY_HT != 0 {
        ht_cblksty
    } else {
        0
    };
    let res = tile_res_mut(tile, compno, resno)?;
    let numbands = (res.numbands as usize).min(res.bands.len());
    // C checks `precno < pw * ph` before touching a precinct.
    let precno_ok = u64::from(precno) < u64::from(res.pw) * u64::from(res.ph);

    if layno == 0 {
        for band in res.bands[..numbands].iter_mut() {
            if tcd::opj_tcd_is_band_empty(band) {
                continue;
            }
            if !precno_ok {
                return Err(invalid_precinct(pi));
            }
            let band_numbps = band.numbps;
            let prc = band
                .precincts_storage
                .get_mut(precno as usize)
                .ok_or(T2Error::InvalidPrecinct)?;
            // T.801 QPD / QPC: M_b of the precinct's step sizes.
            let band_numbps = prc.p2_quant.map_or(band_numbps, |q| q.1);
            if let Some(t) = prc.incltree.as_mut() {
                t.reset();
            }
            let cblks = prc_enc_cblks(&mut prc.cblks_enc_storage, prc.cw, prc.ch)?;
            if let Some(t) = prc.imsbtree.as_mut() {
                t.reset();
            }
            for (cblkno, cblk) in cblks.iter_mut().enumerate() {
                cblk.numpasses = 0;
                if let Some(t) = prc.imsbtree.as_mut() {
                    // HT: the HT sets before the first one sent are folded
                    // into the zero bit-planes P rather than signalled as
                    // placeholder passes (T.814 B.3, S_blk = P + P0 +
                    // S_skip), which decoders without placeholder support
                    // (OpenJPEG, Grok) can read.
                    let skip = if ht_cblksty != 0 {
                        ht_first_set(cblk, tcp.numlayers) as i32
                    } else {
                        0
                    };
                    t.setvalue(cblkno as u32, band_numbps - cblk.numbps as i32 + skip);
                }
            }
        }
    }

    let hdr = |_| T2Error::PacketHeader;
    let mut bio = bio::Bio::encoder(&mut dest[c..]);
    bio.putbit(if packet_empty { 0 } else { 1 }).map_err(hdr)?;

    for band in res.bands[..numbands].iter_mut() {
        if packet_empty {
            break;
        }
        if tcd::opj_tcd_is_band_empty(band) {
            continue;
        }
        if !precno_ok {
            return Err(invalid_precinct(pi));
        }
        let prc = band
            .precincts_storage
            .get_mut(precno as usize)
            .ok_or(T2Error::InvalidPrecinct)?;
        let tcd::opj_tcd_precinct {
            cw,
            ch,
            incltree,
            imsbtree,
            cblks_enc_storage,
            ..
        } = prc;
        let cblks = prc_enc_cblks(cblks_enc_storage, *cw, *ch)?;
        if cblks.is_empty() {
            continue;
        }
        let (Some(incltree), Some(imsbtree)) = (incltree.as_mut(), imsbtree.as_mut()) else {
            return Err(T2Error::InvalidPrecinct);
        };

        for (cblkno, cblk) in cblks.iter().enumerate() {
            let layer = cblk
                .layers_storage
                .get(layno)
                .ok_or(T2Error::InvalidPrecinct)?;
            if cblk.numpasses == 0 && layer.numpasses != 0 {
                incltree.setvalue(cblkno as u32, layno as i32);
            }
        }

        for (cblkno, cblk) in cblks.iter_mut().enumerate() {
            let cblkno = cblkno as u32;
            let layer = *cblk
                .layers_storage
                .get(layno)
                .ok_or(T2Error::InvalidPrecinct)?;

            if cblk.numpasses == 0 {
                incltree
                    .encode(&mut bio, cblkno, layno as i32 + 1)
                    .map_err(hdr)?;
            } else {
                bio.putbit((layer.numpasses != 0) as u32).map_err(hdr)?;
            }

            if layer.numpasses == 0 {
                continue;
            }

            if cblk.numpasses == 0 {
                cblk.numlenbits = 3;
                imsbtree.encode(&mut bio, cblkno, 999).map_err(hdr)?;
            }

            let skipped = if ht_cblksty != 0 && cblk.numpasses == 0 {
                3 * ht_first_set(cblk, tcp.numlayers)
            } else {
                0
            };
            opj_t2_putnumpasses(&mut bio, layer.numpasses - skipped).map_err(hdr)?;
            if ht_cblksty != 0 && !cblk.ht_sets.is_empty() {
                opj_t2_put_ht_lengths(&mut bio, cblk, layer, ht_cblksty).map_err(hdr)?;
                continue;
            }
            let first_pass = cblk.numpasses as usize;
            let passes = first_pass
                .checked_add(layer.numpasses as usize)
                .and_then(|end| cblk.passes_storage.get(first_pass..end))
                .ok_or(T2Error::InvalidPrecinct)?;
            let last = passes.len() - 1;

            let mut increment = 0i32;
            let mut nump = 0u32;
            let mut len = 0u32;
            for (i, pass) in passes.iter().enumerate() {
                nump += 1;
                len = len.wrapping_add(pass.len);
                if pass.term != 0 || i == last {
                    increment = increment.max(
                        opj_int_floorlog2(len as i32) + 1
                            - (cblk.numlenbits as i32 + opj_int_floorlog2(nump as i32)),
                    );
                    len = 0;
                    nump = 0;
                }
            }
            opj_t2_putcommacode(&mut bio, increment).map_err(hdr)?;
            cblk.numlenbits = cblk.numlenbits.wrapping_add(increment as u32);

            for (i, pass) in passes.iter().enumerate() {
                nump += 1;
                len = len.wrapping_add(pass.len);
                if pass.term != 0 || i == last {
                    let nbits = cblk.numlenbits + opj_int_floorlog2(nump as i32) as u32;
                    if nbits == 0 || nbits > 32 {
                        return Err(T2Error::PacketHeader);
                    }
                    bio.write(len, nbits).map_err(hdr)?;
                    len = 0;
                    nump = 0;
                }
            }
        }
    }

    bio::opj_bio_flush(&mut bio).map_err(hdr)?;
    c += bio.numbytes() as usize;

    if (tcp.csty & J2K_CP_CSTY_EPH) != 0 {
        let Some(eph) = dest.get_mut(c..c + 2) else {
            return Err(insufficient(pi));
        };
        eph.copy_from_slice(&[255, 146]);
        c += 2;
    }

    if let Some(ci) = cstr_info.as_deref_mut() {
        if ci.index_write != 0 {
            let packno = ci.packno;
            // SAFETY: see `cstr_packet`.
            unsafe { (*cstr_packet(ci, tileno, packno)).end_ph_pos = c as i64 };
        }
    }

    for band in res.bands[..numbands].iter_mut() {
        if packet_empty {
            break;
        }
        if tcd::opj_tcd_is_band_empty(band) {
            continue;
        }
        let prc = band
            .precincts_storage
            .get_mut(precno as usize)
            .ok_or(T2Error::InvalidPrecinct)?;
        let cblks = prc_enc_cblks(&mut prc.cblks_enc_storage, prc.cw, prc.ch)?;
        for cblk in cblks.iter_mut() {
            let layer = *cblk
                .layers_storage
                .get(layno)
                .ok_or(T2Error::InvalidPrecinct)?;
            if layer.numpasses == 0 {
                continue;
            }
            let layer_len = layer.len as usize;
            let Some(out) = dest.get_mut(c..c + layer_len) else {
                return Err(insufficient(pi));
            };
            if p_t2_mode == T2Mode::FinalPass {
                // The layer's bytes live at `data_off` in the block's coded
                // data, which is `data_storage[1..]`.
                let start = 1 + layer.data_off;
                let Some(src) = start
                    .checked_add(layer_len)
                    .and_then(|end| cblk.data_storage.get(start..end))
                else {
                    return Err(T2Error::InsufficientOutputBuffer);
                };
                out.copy_from_slice(src);
            }
            cblk.numpasses += layer.numpasses;
            c += layer_len;

            if let Some(ci) = cstr_info.as_deref_mut() {
                if ci.index_write != 0 {
                    let packno = ci.packno;
                    // SAFETY: see `cstr_packet`.
                    unsafe {
                        let info_pk = cstr_packet(ci, tileno, packno);
                        (*info_pk).disto += layer.disto;
                        if ci.d_max < (*info_pk).disto {
                            ci.d_max = (*info_pk).disto;
                        }
                    }
                }
            }
        }
    }

    Ok(c as u32)
}

/// Writes the Lblock increment and the codeword segment lengths of an HT
/// code-block's contribution `layer` (whose passes follow the
/// `cblk.numpasses` passes of earlier layers), see
/// `tcd::ht_layer_contribution` for the pass layout.
///
/// ITU-T T.814 B.2: HT segments end at the cleanup pass of each HT set and
/// at the MagRef pass after it; the first contribution of a code-block puts
/// the placeholder passes before its (only, B.3) cleanup pass into that
/// cleanup pass's segment. Cleanup and refinement segments of HT sets that
/// the contribution skips have length 0. With HT|MIXED (A.4) the first
/// codeword segment length starts with a 0 bit and Lblock exceeds 3.
fn opj_t2_put_ht_lengths(
    bio: &mut bio::Bio<'_>,
    cblk: &mut tcd::opj_tcd_cblk_enc,
    layer: tcd::opj_tcd_layer,
    cblksty: u32,
) -> Result<(), bio::BioError> {
    let a = cblk.numpasses;
    let b = a + layer.numpasses;
    let j = (b - 1) / 3;
    let full = !(b - 1).is_multiple_of(3);
    let cont = a > 0 && (a - 1) / 3 == j;
    let set = cblk.ht_sets.get(j as usize).copied().unwrap_or_default();
    // (passes, length) per codeword segment; at most 2 per HT set.
    let mut segs: Vec<(u32, u32)> = Vec::with_capacity(4);
    let mut i = a;
    if a == 0 {
        // The HT sets before set `j` are folded into P (see the imsbtree
        // value): the contribution starts with set `j`'s cleanup pass.
        segs.push((1, set.cup_len));
        i = 3 * j + 1;
    }
    while i < b {
        let s = i / 3;
        if i.is_multiple_of(3) {
            let len = if s == j && !cont { set.cup_len } else { 0 };
            segs.push((1, len));
            i += 1;
        } else {
            let end = (3 * s + 3).min(b);
            let len = if s == j && full { set.ref_len } else { 0 };
            segs.push((end - i, len));
            i = end;
        }
    }
    debug_assert_eq!(segs.iter().map(|s| s.1).sum::<u32>(), layer.len);

    let mut increment = 0i32;
    for &(nump, len) in &segs {
        increment = increment.max(
            opj_int_floorlog2(len as i32) + 1
                - (cblk.numlenbits as i32 + opj_int_floorlog2(nump as i32)),
        );
    }
    if a == 0 && (cblksty & J2K_CCP_CBLKSTY_HTMIXED) != 0 {
        let (nump, len) = segs[0];
        increment = increment
            .max(4 - cblk.numlenbits as i32)
            .max(opj_int_floorlog2(len as i32) + 2
                - (cblk.numlenbits as i32 + opj_int_floorlog2(nump as i32)));
    }
    opj_t2_putcommacode(bio, increment)?;
    cblk.numlenbits = cblk.numlenbits.wrapping_add(increment as u32);
    for &(nump, len) in &segs {
        let nbits = cblk.numlenbits + opj_int_floorlog2(nump as i32) as u32;
        bio.write(len, nbits)?;
    }
    Ok(())
}

/// Index of the HT set that starts the first contribution of an HT
/// code-block (its first layer with coding passes), 0 if it has none.
fn ht_first_set(cblk: &tcd::opj_tcd_cblk_enc, numlayers: u32) -> u32 {
    if cblk.ht_sets.is_empty() {
        return 0;
    }
    cblk.layers_storage
        .iter()
        .take(numlayers as usize)
        .find(|l| l.numpasses != 0)
        .map_or(0, |l| (l.numpasses - 1) / 3)
}

/// C `opj_int_floorlog2`: 0 for `a <= 1`.
#[inline]
fn opj_int_floorlog2(a: i32) -> i32 {
    if a <= 1 {
        0
    } else {
        a.ilog2() as i32
    }
}

/// Returns the first `cw * ch` encoder code-blocks of a precinct, or an error
/// if the precinct does not actually own that many.
#[inline]
fn prc_enc_cblks(
    cblks: &mut [tcd::opj_tcd_cblk_enc],
    cw: u32,
    ch: u32,
) -> Result<&mut [tcd::opj_tcd_cblk_enc], T2Error> {
    let nb = (cw as usize)
        .checked_mul(ch as usize)
        .ok_or(T2Error::InvalidPrecinct)?;
    cblks.get_mut(..nb).ok_or(T2Error::InvalidPrecinct)
}

impl T2<'_> {
    /// Original C function: `opj_t2_skip_packet` (openjpeg/src/lib/openjp2/t2.c:1008).
    pub fn skip_packet(
        &mut self,
        p_tile: &mut tcd::opj_tcd_tile,
        p_tcp: &mut j2k::opj_tcp,
        p_pi: &mut pi::PiIterator<'_>,
        p_src: &[u8],
    ) -> Result<u32, T2Error> {
        let header = self.read_packet_header(p_tile, p_tcp, p_pi, p_src)?;
        let mut l_nb_total_bytes_read = header.bytes_read;
        let p_max_length = (p_src.len() as u32)
            .checked_sub(header.bytes_read)
            .ok_or(T2Error::PacketHeader)?;

        if header.data_present {
            let l_nb_bytes_read = match self.skip_packet_data(p_tile, p_pi, p_max_length) {
                Ok(bytes_read) => bytes_read,
                Err(_) => {
                    return Err(T2Error::SegmentTooLong);
                }
            };
            l_nb_total_bytes_read += l_nb_bytes_read;
        }
        Ok(l_nb_total_bytes_read)
    }
}

/// Where the packet header bits of the current packet come from.
#[derive(Clone, Copy)]
enum HeaderSource {
    /// Packed packet headers in PPM (main header).
    Ppm,
    /// Packed packet headers in PPT (tile-part header).
    Ppt,
    /// In-band, right after the (optional) SOP marker.
    InBand,
}

impl T2<'_> {
    /// Original C function: `opj_t2_read_packet_header` (openjpeg/src/lib/openjp2/t2.c:1050).
    pub fn read_packet_header(
        &mut self,
        p_tile: &mut tcd::opj_tcd_tile,
        p_tcp: &mut j2k::opj_tcp,
        p_pi: &mut pi::PiIterator<'_>,
        p_src_data: &[u8],
    ) -> Result<PacketHeader, T2Error> {
        let pi_view: &pi::PiIterator<'_> = p_pi;
        let emit = |kind: event::EventKind, msg: &str| pi_view.emit(kind, msg);
        let precno = p_pi.precno as usize;
        let layno = p_pi.layno;
        let cblksty = p_tcp
            .tccps_storage
            .get(p_pi.compno as usize)
            .ok_or(T2Error::PacketHeader)?
            .cblksty;
        let csty = p_tcp.csty;
        let l_res = tile_res_mut(p_tile, p_pi.compno, p_pi.resno)?;
        let numbands = (l_res.numbands as usize).min(l_res.bands.len());

        if layno == 0 {
            for l_band in l_res.bands[..numbands].iter_mut() {
                if tcd::opj_tcd_is_band_empty(l_band) {
                    continue;
                }
                let Some(l_prc) = l_band.precincts_storage.get_mut(precno) else {
                    emit(event::EventKind::Error, "Invalid precinct");
                    return Err(T2Error::PacketHeader);
                };
                if let Some(t) = l_prc.incltree.as_mut() {
                    t.reset();
                }
                if let Some(t) = l_prc.imsbtree.as_mut() {
                    t.reset();
                }
                for l_cblk in prc_dec_cblks(&mut l_prc.cblks_dec_storage, l_prc.cw, l_prc.ch)? {
                    l_cblk.numsegs = 0;
                    l_cblk.real_num_segs = 0;
                    // Also restart the chunk list: re-decoding a cached tile
                    // (decode area changed) re-runs t2 without init_tile and
                    // would otherwise append duplicate chunks on every call.
                    l_cblk.numchunks = 0;
                }
            }
        }

        // SOP markers are optional: just warn.
        let mut l_current = 0usize;
        if (csty & J2K_CP_CSTY_SOP) != 0 {
            if p_src_data.len() < 6 {
                emit(
                    event::EventKind::Warning,
                    "Not enough space for expected SOP marker",
                );
            } else if p_src_data[0] != 0xff || p_src_data[1] != 0x91 {
                emit(event::EventKind::Warning, "Expected SOP marker");
            } else {
                l_current = 6;
            }
        }

        // Select the packet-header byte range (C: l_header_data_start /
        // l_modified_length_ptr) as an index range into its owning buffer.
        let (source, range) = if self.cp.ppm {
            let r = ppx_range(
                &self.cp.ppm_buffer_storage,
                self.cp.ppm_data_off,
                self.cp.ppm_len,
            );
            (HeaderSource::Ppm, r)
        } else if p_tcp.ppt {
            let r = ppx_range(&p_tcp.ppt_buffer_storage, p_tcp.ppt_data_off, p_tcp.ppt_len);
            (HeaderSource::Ppt, r)
        } else {
            (HeaderSource::InBand, Some(l_current..p_src_data.len()))
        };
        let Some(range) = range else {
            emit(
                event::EventKind::Error,
                "opj_t2_decode_packet(): null packet header buffer",
            );
            return Err(T2Error::PacketHeader);
        };
        let header: &[u8] = match source {
            HeaderSource::Ppm => &self.cp.ppm_buffer_storage[range.clone()],
            HeaderSource::Ppt => &p_tcp.ppt_buffer_storage[range.clone()],
            HeaderSource::InBand => &p_src_data[range.clone()],
        };

        let mut l_bio = HeaderBits::new(header);
        let hb = |_| T2Error::PacketHeader;
        let l_present = l_bio.read(1).map_err(hb)? != 0;

        if l_present {
            for l_band in l_res.bands[..numbands].iter_mut() {
                if tcd::opj_tcd_is_band_empty(l_band) {
                    continue;
                }
                let mut band_numbps = l_band.numbps;
                let Some(l_prc) = l_band.precincts_storage.get_mut(precno) else {
                    emit(event::EventKind::Error, "Invalid precinct");
                    return Err(T2Error::PacketHeader);
                };
                // T.801 QPD / QPC: M_b of the band within this precinct.
                if let Some((_, numbps)) = l_prc.p2_quant {
                    band_numbps = numbps;
                }
                let tcd::opj_tcd_precinct {
                    cw,
                    ch,
                    incltree,
                    imsbtree,
                    cblks_dec_storage,
                    ..
                } = l_prc;
                let cblks = prc_dec_cblks(cblks_dec_storage, *cw, *ch)?;
                if cblks.is_empty() {
                    continue;
                }
                let (Some(incltree), Some(imsbtree)) = (incltree.as_mut(), imsbtree.as_mut())
                else {
                    return Err(T2Error::PacketHeader);
                };

                for (cblkno, l_cblk) in cblks.iter_mut().enumerate() {
                    let cblkno = cblkno as u32;
                    // if cblk not yet included before --> inclusion tagtree
                    let l_included = if l_cblk.numsegs == 0 {
                        incltree
                            .decode(&mut l_bio, cblkno, (layno as i32).wrapping_add(1))
                            .map_err(hb)?
                    } else {
                        l_bio.read(1).map_err(hb)? != 0
                    };

                    if !l_included {
                        l_cblk.numnewpasses = 0;
                        continue;
                    }

                    // if cblk not yet included --> zero-bitplane tagtree
                    if l_cblk.numsegs == 0 {
                        // Terminates: every decode either consumes bits or
                        // succeeds once i exceeds the 999 node sentinel.
                        let mut i = 0u32;
                        while !imsbtree.decode(&mut l_bio, cblkno, i as i32).map_err(hb)? {
                            i += 1;
                        }
                        l_cblk.mb = band_numbps as u32;
                        // C: unsigned wrap (see openjpeg PR #1488).
                        l_cblk.numbps = (band_numbps as u32).wrapping_add(1).wrapping_sub(i);
                        l_cblk.numlenbits = 3;
                    }

                    l_cblk.numnewpasses = l_bio.getnumpasses().map_err(hb)?;
                    let l_increment = l_bio.getcommacode().map_err(hb)?;
                    l_cblk.numlenbits = l_cblk.numlenbits.saturating_add(l_increment);

                    if (cblksty & J2K_CCP_CBLKSTY_HT) != 0
                        && (l_cblk.numsegs == 0 || !l_cblk.mixed_part1)
                    {
                        opj_t2_read_ht_lengths(&mut l_bio, l_cblk, cblksty, &emit)?;
                        continue;
                    }
                    // A Part 1 code-block of an HT|MIXED tile-component
                    // follows the Part 1 segment rules.
                    let cblksty = cblksty & !(J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED);

                    let mut l_segno = 0u32;
                    if l_cblk.numsegs == 0 {
                        opj_t2_init_seg(l_cblk, l_segno, cblksty, true)?;
                    } else {
                        l_segno = l_cblk.numsegs - 1;
                        let seg = l_cblk
                            .segs_storage
                            .get(l_segno as usize)
                            .ok_or(T2Error::PacketHeader)?;
                        if seg.numpasses == seg.maxpasses {
                            l_segno += 1;
                            opj_t2_init_seg(l_cblk, l_segno, cblksty, false)?;
                        }
                    }

                    let mut n = l_cblk.numnewpasses as i32;
                    let numlenbits = l_cblk.numlenbits;
                    loop {
                        let seg = l_cblk
                            .segs_storage
                            .get_mut(l_segno as usize)
                            .ok_or(T2Error::PacketHeader)?;
                        let newpasses = (seg.maxpasses.wrapping_sub(seg.numpasses) as i32).min(n);
                        if newpasses <= 0 {
                            // C would loop forever allocating segments here.
                            emit(
                                event::EventKind::Error,
                                "Invalid number of passes in opj_t2_read_packet_header()",
                            );
                            return Err(T2Error::PacketHeader);
                        }
                        seg.numnewpasses = newpasses as u32;
                        let bit_number = u64::from(numlenbits)
                            + u64::from(seg.numnewpasses.checked_ilog2().unwrap_or(0));
                        if bit_number > 32 {
                            emit(
                                event::EventKind::Error,
                                "Invalid bit number in opj_t2_read_packet_header()",
                            );
                            return Err(T2Error::PacketHeader);
                        }
                        seg.newlen = l_bio.read(bit_number as u32).map_err(hb)?;
                        n -= newpasses;
                        if n <= 0 {
                            break;
                        }
                        l_segno += 1;
                        opj_t2_init_seg(l_cblk, l_segno, cblksty, false)?;
                    }
                }
            }
        }

        // C ignores a failed byte alignment when the packet is empty.
        if l_bio.inalign().is_err() && l_present {
            return Err(T2Error::PacketHeader);
        }
        let mut l_header_length = l_bio.numbytes();

        // EPH markers are required.
        if (csty & J2K_CP_CSTY_EPH) != 0 {
            match header.get(l_header_length..l_header_length + 2) {
                None => {
                    emit(
                        event::EventKind::Error,
                        "Not enough space for required EPH marker",
                    );
                    return Err(T2Error::PacketHeader);
                }
                Some(m) if m != [0xff, 0x92] => {
                    emit(event::EventKind::Error, "Expected EPH marker");
                    return Err(T2Error::PacketHeader);
                }
                Some(_) => l_header_length += 2,
            }
        }

        if l_present && l_header_length == 0 {
            return Err(T2Error::PacketHeader);
        }

        // Advance the header cursor (C: *l_modified_length_ptr -= len;
        // *l_header_data_start += len). l_header_length <= range.len().
        let new_off = range.start + l_header_length;
        match source {
            HeaderSource::Ppm => {
                self.cp.ppm_len -= l_header_length as u32;
                self.cp.ppm_data_off = new_off;
            }
            HeaderSource::Ppt => {
                p_tcp.ppt_len -= l_header_length as u32;
                p_tcp.ppt_data_off = new_off;
            }
            HeaderSource::InBand => l_current = new_off,
        }

        Ok(PacketHeader {
            data_present: l_present,
            bytes_read: l_current as u32,
        })
    }
}

impl T2<'_> {
    /// Original C function: `opj_t2_read_packet_data` (openjpeg/src/lib/openjp2/t2.c:1384).
    ///
    /// Records (pointer, length) chunks into `p_src_data` on each code-block;
    /// they are consumed by tier-1 while the tile data is still alive.
    pub fn read_packet_data(
        &mut self,
        p_tile: &mut tcd::opj_tcd_tile,
        p_pi: &mut pi::PiIterator<'_>,
        p_src_data: &[u8],
    ) -> Result<u32, T2Error> {
        let pi_view: &pi::PiIterator<'_> = p_pi;
        let emit = |kind: event::EventKind, msg: &str| pi_view.emit(kind, msg);
        let strict = self.cp.strict;
        let p_max_length = p_src_data.len();
        let mut cur = 0usize;
        let mut partial_buffer = false;
        let precno = p_pi.precno as usize;
        let l_res = tile_res_mut(p_tile, p_pi.compno, p_pi.resno)?;
        let numbands = (l_res.numbands as usize).min(l_res.bands.len());

        for l_band in l_res.bands[..numbands].iter_mut() {
            if tcd::opj_tcd_is_band_empty(l_band) {
                continue;
            }
            let l_prc = l_band
                .precincts_storage
                .get_mut(precno)
                .ok_or(T2Error::InvalidPrecinct)?;
            for l_cblk in prc_dec_cblks(&mut l_prc.cblks_dec_storage, l_prc.cw, l_prc.ch)? {
                if l_cblk.numnewpasses == 0 {
                    continue;
                }
                if partial_buffer || l_cblk.corrupted {
                    l_cblk.numchunks = 0;
                    l_cblk.corrupted = true;
                    continue;
                }

                let mut segidx = if l_cblk.numsegs == 0 {
                    l_cblk.numsegs += 1;
                    0usize
                } else {
                    let last = l_cblk.numsegs as usize - 1;
                    let seg = l_cblk.segs_storage.get(last).ok_or(T2Error::PacketHeader)?;
                    if seg.numpasses == seg.maxpasses {
                        l_cblk.numsegs += 1;
                        last + 1
                    } else {
                        last
                    }
                };

                loop {
                    let newlen = l_cblk
                        .segs_storage
                        .get(segidx)
                        .ok_or(T2Error::PacketHeader)?
                        .newlen;
                    if newlen as usize > p_max_length - cur || partial_buffer {
                        if strict {
                            emit(event::EventKind::Error, "read: segment too long");
                            return Err(T2Error::SegmentTooLong);
                        } else {
                            emit(event::EventKind::Warning, "read: segment too long");
                            partial_buffer = true;
                            l_cblk.corrupted = true;
                            l_cblk.numchunks = 0;
                            break;
                        }
                    }

                    if l_cblk.numchunks >= l_cblk.numchunksalloc
                        || l_cblk.numchunks as usize >= l_cblk.chunks_storage.len()
                    {
                        let l_numchunksalloc = l_cblk
                            .numchunksalloc
                            .max(l_cblk.numchunks)
                            .checked_mul(2)
                            .and_then(|v| v.checked_add(1))
                            .ok_or(T2Error::SegmentTooLong)?;
                        l_cblk.chunks_storage.resize(
                            l_numchunksalloc as usize,
                            tcd::opj_tcd_seg_data_chunk::default(),
                        );
                        l_cblk.numchunksalloc = l_numchunksalloc;
                    }

                    let chunk = &mut l_cblk.chunks_storage[l_cblk.numchunks as usize];
                    // Raw pointer kept for tier-1 (read-only use); in bounds
                    // since cur + newlen <= p_max_length.
                    chunk.data = p_src_data[cur..].as_ptr() as *mut u8;
                    chunk.len = newlen;
                    l_cblk.numchunks += 1;
                    cur += newlen as usize;

                    let seg = &mut l_cblk.segs_storage[segidx];
                    seg.len = seg.len.wrapping_add(newlen);
                    seg.numpasses = seg.numpasses.wrapping_add(seg.numnewpasses);
                    seg.real_num_passes = seg.numpasses;
                    let seg_newpasses = seg.numnewpasses;
                    l_cblk.numnewpasses = l_cblk
                        .numnewpasses
                        .checked_sub(seg_newpasses)
                        .ok_or(T2Error::PacketHeader)?;

                    if l_cblk.numnewpasses == 0 {
                        break;
                    }
                    segidx += 1;
                    l_cblk.numsegs += 1;
                }
                l_cblk.real_num_segs = l_cblk.numsegs;
            }
        }

        let data_read = if partial_buffer { p_max_length } else { cur };
        Ok(data_read as u32)
    }
}

impl T2<'_> {
    /// Original C function: `opj_t2_skip_packet_data` (openjpeg/src/lib/openjp2/t2.c:1543).
    pub fn skip_packet_data(
        &mut self,
        p_tile: &mut tcd::opj_tcd_tile,
        p_pi: &mut pi::PiIterator<'_>,
        p_max_length: u32,
    ) -> Result<u32, T2Error> {
        let pi_view: &pi::PiIterator<'_> = p_pi;
        let emit = |kind: event::EventKind, msg: &str| pi_view.emit(kind, msg);
        let strict = self.cp.strict;
        let mut data_read = 0u32;
        let precno = p_pi.precno as usize;
        let l_res = tile_res_mut(p_tile, p_pi.compno, p_pi.resno)?;
        let numbands = (l_res.numbands as usize).min(l_res.bands.len());

        for l_band in l_res.bands[..numbands].iter_mut() {
            if tcd::opj_tcd_is_band_empty(l_band) {
                continue;
            }
            let l_prc = l_band
                .precincts_storage
                .get_mut(precno)
                .ok_or(T2Error::InvalidPrecinct)?;
            for l_cblk in prc_dec_cblks(&mut l_prc.cblks_dec_storage, l_prc.cw, l_prc.ch)? {
                if l_cblk.numnewpasses == 0 {
                    continue;
                }
                let mut segidx = if l_cblk.numsegs == 0 {
                    l_cblk.numsegs += 1;
                    0usize
                } else {
                    let last = l_cblk.numsegs as usize - 1;
                    let seg = l_cblk.segs_storage.get(last).ok_or(T2Error::PacketHeader)?;
                    if seg.numpasses == seg.maxpasses {
                        l_cblk.numsegs += 1;
                        last + 1
                    } else {
                        last
                    }
                };
                loop {
                    let seg = l_cblk
                        .segs_storage
                        .get_mut(segidx)
                        .ok_or(T2Error::PacketHeader)?;
                    // C detected overflow with `a + b < a` (unsigned wrap).
                    let too_long = match data_read.checked_add(seg.newlen) {
                        None => true,
                        Some(sum) => sum > p_max_length,
                    };
                    if too_long {
                        if strict {
                            emit(event::EventKind::Error, "skip: segment too long");
                            return Err(T2Error::SegmentTooLong);
                        } else {
                            emit(event::EventKind::Warning, "skip: segment too long");
                            return Ok(p_max_length);
                        }
                    }
                    data_read += seg.newlen;
                    seg.numpasses = seg.numpasses.wrapping_add(seg.numnewpasses);
                    let seg_newpasses = seg.numnewpasses;
                    l_cblk.numnewpasses = l_cblk
                        .numnewpasses
                        .checked_sub(seg_newpasses)
                        .ok_or(T2Error::PacketHeader)?;
                    if l_cblk.numnewpasses == 0 {
                        break;
                    }
                    segidx += 1;
                    l_cblk.numsegs += 1;
                }
            }
        }
        Ok(data_read)
    }
}

/// `maxpasses` of HT segment 0 while it still collects placeholder passes
/// (never equal to a pass count, so the segment stays open).
const HT_SEG0_OPEN: u32 = u32::MAX;

/// Reads the codeword-segment lengths of one HT code-block contribution
/// (`l_cblk.numnewpasses` passes, already read) and assigns its passes to HT
/// segments, per ITU-T T.814 | ISO/IEC 15444-15 Annex B:
///
/// * B.1/B.2: the code-block starts with 3*P0 placeholder passes, which carry
///   no bytes and share HT segment 0 with the first HT cleanup pass; after it
///   refinement (SigProp + MagRef) and cleanup segments alternate.
/// * B.3: each codeword segment in a packet ends at a segment boundary of
///   B.2 or at the last pass of the contribution; its length field has
///   `Lblock + floor(log2(passes in the codeword segment))` bits (T.800
///   B.10.7.1). The packet holding the first cleanup pass holds only one
///   cleanup pass, whose segment length is greater than 1. Later cleanup
///   segments are 0 (an HT set skipping a bit-plane) or longer than 1.
///
/// While P0 is unknown, a contribution of `n` passes starting at pass `s`
/// either ends with the first cleanup pass followed by `r = (s + n - 1) mod 3`
/// refinement passes, so its first codeword segment has `n - r` passes, or
/// consists of placeholder passes only, one zero-length codeword segment of
/// `n` passes (B.3 NOTE 4). The first `Lblock + floor(log2(n - r))` bits
/// tell them apart: non-zero means the cleanup pass is present; zero means
/// placeholders only, and the field continues to its full width (its
/// remaining bits must be zero too). This matches OpenJPH
/// (`ojph_precinct.cpp`, single contribution: `(num_passes - 1) / 3`
/// placeholder sets, `Lblock + floor(log2(3 * P0 + 1))` length bits) and Grok
/// (`CodeblockDecompressImpl.h`, `readHTPacketHeader`, also across layers).
fn opj_t2_read_ht_lengths(
    l_bio: &mut HeaderBits<'_>,
    l_cblk: &mut tcd::opj_tcd_cblk_dec,
    cblksty: u32,
    emit: &dyn Fn(event::EventKind, &str),
) -> Result<(), T2Error> {
    let hb = |_| T2Error::PacketHeader;
    let mixed = (cblksty & J2K_CCP_CBLKSTY_HTMIXED) != 0;
    let mut l_segno = if l_cblk.numsegs == 0 {
        l_cblk.mixed_part1 = false;
        opj_t2_init_seg(l_cblk, 0, cblksty, true)?;
        0
    } else {
        let last = l_cblk.numsegs - 1;
        let seg = l_cblk
            .segs_storage
            .get(last as usize)
            .ok_or(T2Error::PacketHeader)?;
        if seg.numpasses == seg.maxpasses {
            opj_t2_init_seg(l_cblk, last + 1, cblksty, false)?;
            last + 1
        } else {
            last
        }
    };
    let numlenbits = l_cblk.numlenbits;
    let len_bits = |passes: u32| -> Result<u32, T2Error> {
        let bits = u64::from(numlenbits) + u64::from(passes.checked_ilog2().unwrap_or(0));
        if bits > 32 {
            emit(
                event::EventKind::Error,
                "Invalid bit number in opj_t2_read_packet_header()",
            );
            return Err(T2Error::PacketHeader);
        }
        Ok(bits as u32)
    };
    let mut n = l_cblk.numnewpasses;
    let mut part1 = false;
    while n > 0 {
        let seg = l_cblk
            .segs_storage
            .get_mut(l_segno as usize)
            .ok_or(T2Error::PacketHeader)?;
        let (newpasses, newlen) = if seg.maxpasses == HT_SEG0_OPEN {
            // Segment 0 before the first cleanup pass: every pass so far is a
            // placeholder pass.
            let s = seg.numpasses;
            let refinement = s.checked_add(n - 1).ok_or(T2Error::PacketHeader)? % 3;
            let with_cleanup = n - refinement.min(n);
            let mut bits = 0;
            let mut len = 0;
            if with_cleanup > 0 {
                bits = len_bits(with_cleanup)?;
                len = l_bio.read(bits).map_err(hb)?;
            }
            // HT|MIXED (T.814 A.4): an HT code-block's first non-zero
            // length has Lblock > 3 and a leading 0 bit; anything else
            // reveals a Part 1 code-block (whose codeword segment, without
            // bypass/termall, spans the whole contribution). Grok applies
            // the same test.
            let ht_cleanup =
                len != 0 && (!mixed || (numlenbits > 3 && len > 1 && (len >> (bits - 1)) == 0));
            if ht_cleanup {
                if len < 2 {
                    emit(
                        event::EventKind::Error,
                        "HT code-block: first HT cleanup segment shorter than 2 bytes",
                    );
                    return Err(T2Error::PacketHeader);
                }
                seg.maxpasses = s + with_cleanup;
                (with_cleanup, len)
            } else {
                // Placeholder passes only (or, MIXED, a Part 1 code-block):
                // one codeword segment spanning the whole contribution.
                let rest = len_bits(n)? - bits;
                let len = if rest == 0 {
                    len
                } else if len == 0 {
                    l_bio.read(rest).map_err(hb)?
                } else {
                    // len != 0 implies bits >= 1, so rest <= 31.
                    (len << rest) | l_bio.read(rest).map_err(hb)?
                };
                if len != 0 {
                    if !mixed {
                        emit(
                            event::EventKind::Error,
                            "HT code-block: placeholder passes with non-zero length",
                        );
                        return Err(T2Error::PacketHeader);
                    }
                    // Part 1 code-block: segment 0 (with any earlier
                    // zero-length passes) becomes its first Part 1 codeword
                    // segment.
                    let part1_sty = cblksty & !(J2K_CCP_CBLKSTY_HT | J2K_CCP_CBLKSTY_HTMIXED);
                    seg.maxpasses = if (part1_sty & J2K_CCP_CBLKSTY_TERMALL) != 0 {
                        1
                    } else if (part1_sty & J2K_CCP_CBLKSTY_LAZY) != 0 {
                        10
                    } else {
                        109
                    };
                    if u64::from(s) + u64::from(n) > u64::from(seg.maxpasses) {
                        emit(
                            event::EventKind::Error,
                            "Invalid number of passes in opj_t2_read_packet_header()",
                        );
                        return Err(T2Error::PacketHeader);
                    }
                    part1 = true;
                }
                (n, len)
            }
        } else {
            let newpasses = seg.maxpasses.saturating_sub(seg.numpasses).min(n);
            if newpasses == 0 {
                emit(
                    event::EventKind::Error,
                    "Invalid number of passes in opj_t2_read_packet_header()",
                );
                return Err(T2Error::PacketHeader);
            }
            let len = l_bio.read(len_bits(newpasses)?).map_err(hb)?;
            // Even segments after segment 0 are cleanup segments.
            if l_segno % 2 == 0 && len == 1 {
                emit(
                    event::EventKind::Error,
                    "HT code-block: HT cleanup segment of length 1",
                );
                return Err(T2Error::PacketHeader);
            }
            (newpasses, len)
        };
        seg.numnewpasses = newpasses;
        seg.newlen = newlen;
        n -= newpasses;
        if n > 0 {
            l_segno += 1;
            opj_t2_init_seg(l_cblk, l_segno, cblksty, false)?;
        }
    }
    if part1 {
        l_cblk.mixed_part1 = true;
    }
    Ok(())
}

/// Original C function: `opj_t2_init_seg` (openjpeg/src/lib/openjp2/t2.c:1659).
pub fn opj_t2_init_seg(
    cblk: &mut tcd::opj_tcd_cblk_dec,
    index: u32,
    cblksty: u32,
    first: bool,
) -> Result<(), T2Error> {
    if index >= T2_MAX_SEGS_PER_CBLK {
        return Err(T2Error::PacketHeader);
    }
    let l_nb_segs = index + 1;
    if l_nb_segs > cblk.m_current_max_segs || index as usize >= cblk.segs_storage.len() {
        let l_m_current_max_segs = cblk
            .m_current_max_segs
            .max(cblk.segs_storage.len() as u32)
            .max(index)
            + OPJ_J2K_DEFAULT_NB_SEGS;
        cblk.segs_storage
            .resize(l_m_current_max_segs as usize, tcd::opj_tcd_seg::default());
        cblk.m_current_max_segs = l_m_current_max_segs;
    }

    let previous_maxpasses = index
        .checked_sub(1)
        .map(|prev| cblk.segs_storage[prev as usize].maxpasses);
    let seg = &mut cblk.segs_storage[index as usize];
    tcd::opj_tcd_reinit_segment(seg);

    if (cblksty & J2K_CCP_CBLKSTY_HT) != 0 {
        // HT code-block (ITU-T T.814 | ISO/IEC 15444-15, B.2): the HT segment
        // boundaries are T = { 3*P0 + ceil(3k/2) : k = 0, 1, ... } (0-based
        // pass indices), i.e. segment 0 holds the 3*P0 placeholder passes and
        // the first HT cleanup pass, then refinement segments (SigProp +
        // MagRef, 2 passes) and cleanup segments (1 pass) alternate. P0 is
        // only known once the first non-empty cleanup pass has been seen
        // (`opj_t2_read_ht_lengths` closes segment 0 then); until then
        // segment 0 stays open. The LAZY/TERMALL bits are reserved for HT
        // code-blocks (T.814 Tables A.3/A.4) and do not affect segmentation.
        // C gives every HT segment the non-HT limits (109, or 10 with LAZY),
        // so it misreads the lengths of layered or multi-set HT code-blocks.
        seg.maxpasses = if index == 0 {
            HT_SEG0_OPEN
        } else if index % 2 == 1 {
            2
        } else {
            1
        };
    } else if (cblksty & J2K_CCP_CBLKSTY_TERMALL) != 0 {
        seg.maxpasses = 1;
    } else if (cblksty & J2K_CCP_CBLKSTY_LAZY) != 0 {
        if first {
            seg.maxpasses = 10;
        } else {
            let prev_maxpasses = previous_maxpasses.unwrap_or(10);
            seg.maxpasses = if prev_maxpasses == 1 || prev_maxpasses == 10 {
                2
            } else {
                1
            };
        }
    } else {
        seg.maxpasses = 109;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_bits_matches_bio() {
        // Includes 0xff bytes to exercise the bit-stuffing rule.
        let data = [0xffu8, 0x7f, 0x12, 0xff, 0x00, 0xa5, 0x5a, 0xff, 0x80, 0x01];
        let widths = [1u32, 3, 7, 1, 13, 2, 5, 9, 4, 8];
        let mut copy = data;
        let mut a = bio::Bio::decoder(&mut copy);
        let mut b = HeaderBits::new(&data);
        for &w in &widths {
            assert_eq!(a.read(w).ok(), b.read(w).ok());
            assert_eq!(a.numbytes() as usize, b.numbytes());
        }
        assert_eq!(b.read(0), Ok(0));
        let _ = bio::opj_bio_inalign(&mut a);
        let _ = b.inalign();
        assert_eq!(a.numbytes() as usize, b.numbytes());
        // Reading past the end yields zeros (C semantics) without moving
        // the byte cursor past the buffer.
        let mut c = HeaderBits::new(&data[..1]);
        assert_eq!(c.read(8), Ok(0xff));
        assert_eq!(c.read(8), Ok(0));
        assert_eq!(c.numbytes(), 1);
        // Like C opj_bio_inalign: a trailing stuffed 0xff can not be aligned.
        let mut d = HeaderBits::new(&[0xffu8]);
        assert_eq!(d.read(8), Ok(0xff));
        assert!(d.inalign().is_err());
        let mut e = HeaderBits::new(&[0xffu8, 0x00]);
        assert_eq!(e.read(8), Ok(0xff));
        assert!(e.inalign().is_ok());
        assert_eq!(e.numbytes(), 2);
    }

    #[test]
    fn numpasses_roundtrip() {
        for n in [1u32, 2, 3, 5, 6, 36, 37, 164] {
            let mut buf = [0u8; 8];
            {
                let mut e = bio::Bio::encoder(&mut buf);
                opj_t2_putnumpasses(&mut e, n).unwrap();
                bio::opj_bio_flush(&mut e).unwrap();
            }
            assert_eq!(HeaderBits::new(&buf).getnumpasses(), Ok(n));
        }
    }

    #[test]
    fn commacode_terminates_past_end_of_buffer() {
        // 0xff then 0x7f (stuffed): 15 one bits, then zeros past the end.
        let data = [0xffu8, 0x7f];
        assert_eq!(HeaderBits::new(&data).getcommacode(), Ok(15));
        // Zero-bitplane tag-tree loop terminates on an all-zero stream.
        let mut t = tgt::TgtTree::create(2, 2).unwrap();
        let mut b = HeaderBits::new(&[]);
        let mut i = 0;
        while !t.decode(&mut b, 3, i).unwrap() {
            i += 1;
        }
        assert_eq!(i, 1000);
    }

    #[test]
    fn ppx_range_rejects_out_of_bounds_cursor() {
        let storage = vec![0u8; 16];
        assert_eq!(ppx_range(&storage, 0, 16), Some(0..16));
        assert_eq!(ppx_range(&storage, 4, 12), Some(4..16));
        assert_eq!(ppx_range(&storage, 4, 13), None);
        assert_eq!(ppx_range(&storage, 17, 1), None);
        assert_eq!(ppx_range(&storage, usize::MAX, 1), None);
        assert_eq!(ppx_range(&[], 0, 1), None);
        assert_eq!(ppx_range(&storage, 99, 0), Some(0..0));
    }

    #[test]
    fn init_seg_grows_and_is_bounded() {
        // m_current_max_segs out of sync with the storage must not panic.
        let mut cblk = tcd::opj_tcd_cblk_dec {
            m_current_max_segs: 50,
            ..Default::default()
        };
        opj_t2_init_seg(&mut cblk, 0, 0, true).unwrap();
        opj_t2_init_seg(&mut cblk, 25, J2K_CCP_CBLKSTY_LAZY, false).unwrap();
        assert!(cblk.segs_storage.len() > 25);
        // previous segment (24) was never initialised: maxpasses 0 -> 1
        assert_eq!(cblk.segs_storage[25].maxpasses, 1);
        assert!(opj_t2_init_seg(&mut cblk, T2_MAX_SEGS_PER_CBLK, 0, false).is_err());
    }

    /// Runs `f` on a one-precinct, one-code-block HT tile (4x4 band,
    /// `numbps` 8) with a T2 packet decoder for it.
    fn with_ht_cblk(
        f: impl FnOnce(&mut T2<'_>, &mut tcd::opj_tcd_tile, &mut j2k::opj_tcp, &mut pi::PiIterator<'_>),
    ) {
        let mut image = openjpeg::opj_image {
            numcomps: 1,
            ..Default::default()
        };
        let mut cp = j2k::opj_cp::default();
        let mut tcp = j2k::opj_tcp {
            tccps_storage: vec![j2k::opj_tccp {
                cblksty: J2K_CCP_CBLKSTY_HT,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut prc = tcd::opj_tcd_precinct {
            x1: 4,
            y1: 4,
            cw: 1,
            ch: 1,
            cblks_dec_storage: vec![tcd::opj_tcd_cblk_dec::default()],
            incltree: Some(tgt::TgtTree::create(1, 1).unwrap()),
            imsbtree: Some(tgt::TgtTree::create(1, 1).unwrap()),
            ..Default::default()
        };
        prc.cblks = tcd::TcdCblks::Dec(prc.cblks_dec_storage.as_mut_ptr());
        let mut res = tcd::opj_tcd_resolution {
            x1: 4,
            y1: 4,
            pw: 1,
            ph: 1,
            numbands: 1,
            ..Default::default()
        };
        res.bands = vec![tcd::opj_tcd_band {
            x1: 4,
            y1: 4,
            numbps: 8,
            precincts_storage: vec![prc],
            ..Default::default()
        }];
        let mut tile = tcd::opj_tcd_tile {
            numcomps: 1,
            comps: vec![tcd::opj_tcd_tilecomp {
                numresolutions: 1,
                minimum_num_resolutions: 1,
                resolutions_storage: vec![res],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut reporter = event::NoopEventReporter;
        let mut it = pi::PiIterator {
            tp_on: 0,
            include: ptr::null_mut(),
            include_storage: Vec::new(),
            include_size: 0,
            step_l: 0,
            step_r: 0,
            step_c: 0,
            step_p: 0,
            compno: 0,
            resno: 0,
            precno: 0,
            layno: 0,
            first: false,
            poc: openjpeg::opj_poc::default(),
            numcomps: 1,
            comps: ptr::null_mut(),
            comps_storage: Vec::new(),
            tx0: 0,
            ty0: 0,
            tx1: 0,
            ty1: 0,
            x: 0,
            y: 0,
            dx: 0,
            dy: 0,
            manager: core::ptr::NonNull::from(&mut reporter as &mut dyn event::EventReporter),
        };
        let mut t2 = T2 {
            image: &mut image,
            cp: &mut cp,
        };
        f(&mut t2, &mut tile, &mut tcp, &mut it);
    }

    fn ht_cblk(tile: &tcd::opj_tcd_tile) -> &tcd::opj_tcd_cblk_dec {
        &tile.comps[0].resolutions_storage[0].bands[0].precincts_storage[0].cblks_dec_storage[0]
    }

    /// One HT code-block whose cleanup pass is in layer 0 and whose
    /// SigProp + MagRef passes are in layer 1: the second contribution is one
    /// 2-pass codeword segment (segment 1) with an `Lblock + 1`-bit length.
    #[test]
    fn ht_refinement_passes_in_later_layer_start_segment_1() {
        with_ht_cblk(|t2, tile, tcp, it| {
            // Layer 0: present, included, 0 missing MSBs, 1 pass, Lblock += 0,
            // length 5 in 3 bits: 1 1 1 0 0 101.
            let mut l0 = vec![0xe5u8];
            l0.extend_from_slice(&[0x11; 5]);
            assert_eq!(t2.decode_packet(tile, tcp, it, &l0), Ok(6));
            // Layer 1: present, included, 2 passes, Lblock += 0, length 6 in
            // 3 + floor(log2 2) = 4 bits: 1 1 10 0 0110 (pad).
            it.layno = 1;
            let mut l1 = vec![0xe3u8, 0x00];
            l1.extend_from_slice(&[0x22; 6]);
            assert_eq!(t2.decode_packet(tile, tcp, it, &l1), Ok(8));
            let cblk = ht_cblk(tile);
            assert_eq!(cblk.numsegs, 2);
            assert_eq!(
                (
                    cblk.segs_storage[0].len,
                    cblk.segs_storage[0].real_num_passes
                ),
                (5, 1)
            );
            assert_eq!(
                (
                    cblk.segs_storage[1].len,
                    cblk.segs_storage[1].real_num_passes
                ),
                (6, 2)
            );
            assert_eq!(cblk.numchunks, 2);
        });
    }

    /// Placeholder passes across layers (T.814 B.1-B.3): layer 0 has two
    /// placeholder passes (one zero-length codeword segment, `Lblock + 1`
    /// bits), layer 1 the third placeholder pass, the cleanup pass (closing
    /// segment 0 after 4 passes, `Lblock + 1` bits) and SigProp (segment 1),
    /// layer 2 MagRef (segment 1 continues).
    #[test]
    fn ht_placeholder_passes_across_layers() {
        with_ht_cblk(|t2, tile, tcp, it| {
            // 1 1 1 10 0 000+0: present, included, P = 0, 2 passes, Lblock 3,
            // zero length over 3 + 1 bits.
            assert_eq!(t2.decode_packet(tile, tcp, it, &[0xf0, 0x00]), Ok(2));
            assert_eq!(ht_cblk(tile).segs_storage[0].maxpasses, HT_SEG0_OPEN);
            // 1 1 1100 0 0101 011: 3 passes, cleanup segment 5 bytes in
            // 3 + 1 bits, refinement 3 bytes in 3 bits.
            it.layno = 1;
            let mut l1 = vec![0xf0u8, 0xac];
            l1.extend_from_slice(&[0x11; 8]);
            assert_eq!(t2.decode_packet(tile, tcp, it, &l1), Ok(10));
            // 1 1 0 0 010: 1 pass, 2 bytes in 3 bits.
            it.layno = 2;
            let l2 = [0xc4u8, 0x22, 0x22];
            assert_eq!(t2.decode_packet(tile, tcp, it, &l2), Ok(3));
            let cblk = ht_cblk(tile);
            assert_eq!(cblk.numsegs, 2);
            let seg = |i: usize| {
                let s = &cblk.segs_storage[i];
                (s.len, s.real_num_passes, s.maxpasses)
            };
            assert_eq!(seg(0), (5, 4, 4));
            assert_eq!(seg(1), (5, 2, 2));
            assert_eq!(cblk.numchunks, 4);
        });
    }

    /// Malformed placeholder contributions are packet-header errors.
    #[test]
    fn ht_placeholder_malformed_lengths() {
        // Placeholder-only contribution (2 passes) with a non-zero length:
        // 1 1 1 10 0 000+1.
        with_ht_cblk(|t2, tile, tcp, it| {
            let r = t2.decode_packet(tile, tcp, it, &[0xf0, 0x40, 0, 0]);
            assert_eq!(r, Err(T2Error::PacketHeader));
        });
        // First cleanup segment of length 1: 1 1 1 0 0 001 (0xe1).
        with_ht_cblk(|t2, tile, tcp, it| {
            let r = t2.decode_packet(tile, tcp, it, &[0xe1, 0x00, 0]);
            assert_eq!(r, Err(T2Error::PacketHeader));
        });
    }

    #[test]
    fn precinct_cblks_must_exist() {
        let mut cblks = vec![tcd::opj_tcd_cblk_dec::default(); 4];
        assert_eq!(prc_dec_cblks(&mut cblks, 2, 2).map(|c| c.len()), Ok(4));
        assert!(prc_dec_cblks(&mut cblks, 3, 2).is_err());
        assert!(prc_dec_cblks(&mut cblks, u32::MAX, u32::MAX).is_err());
        assert_eq!(prc_dec_cblks(&mut [], 0, 7).map(|c| c.len()), Ok(0));
    }
}
