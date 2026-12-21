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
    /// # Invariants
    ///
    /// `p_t2` must expose live image and coding-parameter pointers. `p_tile`,
    /// `p_dest`, and any optional codestream/marker-info pointers must be valid for
    /// the packet encode operation and match the tile layout.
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
        unsafe {
            let mut l_current_data = p_dest.as_mut_ptr();
            let mut p_max_len = p_dest.len() as u32;
            let mut data_written = 0;
            let l_image = self.image as *mut openjpeg::opj_image;
            let l_cp = self.cp as *mut j2k::opj_cp;
            if p_tile_no as usize >= (*l_cp).tcps_storage.len() {
                return Err(T2Error::PacketIterator);
            }
            let pocno = if (*l_cp).rsiz == OPJ_PROFILE_CINEMA_4K {
                2
            } else {
                1
            };
            let l_enc = &raw const (*l_cp).m_specific_param.m_enc;
            let l_max_comp = if (*l_enc).m_max_comp_size > 0 {
                (*l_image).numcomps
            } else {
                1
            };
            let mut l_pi = match pi::opj_pi_initialise_encode(
                &*l_image,
                &mut *l_cp,
                p_tile_no,
                p_t2_mode,
                &mut *p_manager,
            ) {
                Some(pi) => pi,
                None => return Err(T2Error::PacketIterator),
            };
            // Derived after `opj_pi_initialise_encode`, which updates the tcp
            // through `tcps_storage`; later writes (pi::opj_pi_create_encode)
            // go through the same `tcps` raw pointer.
            let l_tcp = (*l_cp).tcps.add(p_tile_no as usize);
            if p_t2_mode == T2Mode::ThresholdCalculation {
                let mut compno = 0;
                while compno < l_max_comp {
                    let mut l_comp_len = 0;
                    let mut poc = 0;
                    while poc < pocno {
                        if poc as usize >= l_pi.len() {
                            return Err(T2Error::PacketIterator);
                        }
                        let l_tp_num = compno;
                        pi::opj_pi_create_encode(
                            &mut l_pi[..],
                            &mut *l_cp,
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
                        while l_current_pi.next() {
                            if l_current_pi.layno < p_maxlayers {
                                let l_nb_bytes = match opj_t2_encode_packet(
                                    p_tile_no,
                                    p_tile,
                                    &mut *l_tcp,
                                    l_current_pi,
                                    core::slice::from_raw_parts_mut(
                                        l_current_data,
                                        p_max_len as usize,
                                    ),
                                    cstr_info.as_deref_mut(),
                                    p_t2_mode,
                                ) {
                                    Ok(bytes_written) => bytes_written,
                                    Err(err) => {
                                        return Err(err);
                                    }
                                };
                                l_comp_len += l_nb_bytes;
                                l_current_data = l_current_data.add(l_nb_bytes as usize);
                                p_max_len -= l_nb_bytes;
                                data_written += l_nb_bytes;
                            }
                        }
                        if (*l_enc).m_max_comp_size != 0 && l_comp_len > (*l_enc).m_max_comp_size {
                            return Err(T2Error::ComponentSizeExceeded);
                        }
                        poc += 1;
                    }
                    compno += 1;
                }
            } else {
                pi::opj_pi_create_encode(
                    &mut l_pi[..],
                    &mut *l_cp,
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
                            pi::opj_get_encoding_packet_count(&*l_image, &*l_cp, p_tile_no)
                                as usize
                        ];
                    }
                }

                while l_current_pi.next() {
                    if l_current_pi.layno < p_maxlayers {
                        let l_nb_bytes = match opj_t2_encode_packet(
                            p_tile_no,
                            p_tile,
                            &mut *l_tcp,
                            l_current_pi,
                            core::slice::from_raw_parts_mut(l_current_data, p_max_len as usize),
                            cstr_info.as_deref_mut(),
                            p_t2_mode,
                        ) {
                            Ok(bytes_written) => bytes_written,
                            Err(err) => {
                                return Err(err);
                            }
                        };

                        l_current_data = l_current_data.add(l_nb_bytes as usize);
                        p_max_len -= l_nb_bytes;
                        data_written += l_nb_bytes;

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
                                let info_tl = ci.tile.add(p_tile_no as usize);
                                let info_pk = (*info_tl).packet.add(ci.packno as usize);
                                if ci.packno == 0 {
                                    (*info_pk).start_pos = ((*info_tl).end_header + 1) as i64;
                                } else {
                                    let prev = (*info_tl).packet.add(ci.packno as usize - 1);
                                    // C ternary: keep start_pos when (tp_on|POC) && start_pos!=0,
                                    // else take prev.end_pos+1. The keep branch is a no-op, so only
                                    // assign in the else case.
                                    if !(((*l_enc).m_tp_on || (*l_tcp).poc)
                                        && (*info_pk).start_pos != 0)
                                    {
                                        (*info_pk).start_pos = (*prev).end_pos + 1;
                                    }
                                }
                                (*info_pk).end_pos = (*info_pk).start_pos + l_nb_bytes as i64 - 1;
                                (*info_pk).end_ph_pos += (*info_pk).start_pos - 1;
                            }
                            ci.packno += 1;
                        }
                        p_tile.packno += 1;
                    }
                }
            }

            Ok(data_written)
        }
    }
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
fn ppx_range(storage: &[u8], data: *const u8, len: u32) -> Option<core::ops::Range<usize>> {
    if len == 0 {
        // C reads zero bits from an empty buffer (an empty packet).
        return Some(0..0);
    }
    let off = (data as usize).checked_sub(storage.as_ptr() as usize)?;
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
/// # Invariants
///
/// Tile, TCP, PI, destination-buffer, and data-written pointers must be live and
/// mutually consistent with the current packet iterator position.
pub fn opj_t2_encode_packet(
    tileno: u32,
    tile: &mut tcd::opj_tcd_tile,
    tcp: &mut j2k::opj_tcp,
    pi: &mut pi::PiIterator<'_>,
    dest: &mut [u8],
    mut cstr_info: Option<&mut openjpeg::opj_codestream_info>,
    p_t2_mode: T2Mode,
) -> Result<u32, T2Error> {
    unsafe {
        let dest_ptr = dest.as_mut_ptr();
        let mut c = dest_ptr;
        let mut length = dest.len() as u32;
        let compno = pi.compno;
        let resno = pi.resno;
        let precno = pi.precno;
        let layno = pi.layno;
        let tilec = tile.comps.as_mut_ptr().add(compno as usize);
        let res = (*tilec)
            .resolutions_storage
            .as_mut_ptr()
            .add(resno as usize);
        let packet_empty = false;
        let mut manager = pi.manager;

        if (tcp.csty & J2K_CP_CSTY_SOP) != 0 {
            if length < 6 {
                if p_t2_mode == T2Mode::FinalPass {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        "opj_t2_encode_packet(): insufficient output buffer",
                    );
                }
                return Err(T2Error::InsufficientOutputBuffer);
            }
            *c.add(0) = 255;
            *c.add(1) = 145;
            *c.add(2) = 0;
            *c.add(3) = 4;
            *c.add(4) = ((tile.packno >> 8) & 0xff) as u8;
            *c.add(5) = (tile.packno & 0xff) as u8;
            c = c.add(6);
            length -= 6;
        }

        if layno == 0 {
            let mut band = (*res).bands.as_mut_ptr();
            let mut bandno = 0;
            while bandno < (*res).numbands {
                if !tcd::opj_tcd_is_band_empty(&*band) {
                    if precno >= (*res).pw * (*res).ph {
                        manager.as_mut().emit(
                            event::EventKind::Error,
                            "opj_t2_encode_packet(): invalid precinct",
                        );
                        return Err(T2Error::InvalidPrecinct);
                    }
                    let prc = (*band).precincts_storage.as_mut_ptr().add(precno as usize);
                    (*prc).incltree.as_mut().unwrap().reset();
                    (*prc).imsbtree.as_mut().unwrap().reset();
                    let l_nb_blocks = (*prc).cw * (*prc).ch;
                    let mut cblk = match (*prc).cblks {
                        tcd::TcdCblks::Enc(cblks) => cblks,
                        _ => ptr::null_mut(),
                    };
                    let mut cblkno = 0;
                    while cblkno < l_nb_blocks {
                        (*cblk).numpasses = 0;
                        (*prc)
                            .imsbtree
                            .as_mut()
                            .unwrap()
                            .setvalue(cblkno, (*band).numbps - (*cblk).numbps as i32);
                        cblk = cblk.add(1);
                        cblkno += 1;
                    }
                }
                band = band.add(1);
                bandno += 1;
            }
        }

        let mut empty_bio_header = [];
        let bio_header = if length == 0 {
            &mut empty_bio_header[..]
        } else {
            core::slice::from_raw_parts_mut(c, length as usize)
        };
        let mut bio = bio::Bio::encoder(bio_header);
        if bio.putbit(if packet_empty { 0 } else { 1 }).is_err() {
            return Err(T2Error::PacketHeader);
        }

        let mut band = (*res).bands.as_mut_ptr();
        let mut bandno = 0;
        while !packet_empty && bandno < (*res).numbands {
            if !tcd::opj_tcd_is_band_empty(&*band) {
                if precno >= (*res).pw * (*res).ph {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        "opj_t2_encode_packet(): invalid precinct",
                    );
                    return Err(T2Error::InvalidPrecinct);
                }
                let prc = (*band).precincts_storage.as_mut_ptr().add(precno as usize);
                let l_nb_blocks = (*prc).cw * (*prc).ch;
                let mut cblk = match (*prc).cblks {
                    tcd::TcdCblks::Enc(cblks) => cblks,
                    _ => ptr::null_mut(),
                };
                let mut cblkno = 0;
                while cblkno < l_nb_blocks {
                    let layer = (*cblk).layers_storage.as_mut_ptr().add(layno as usize);
                    if (*cblk).numpasses == 0 && (*layer).numpasses != 0 {
                        (*prc)
                            .incltree
                            .as_mut()
                            .unwrap()
                            .setvalue(cblkno, layno as i32);
                    }
                    cblk = cblk.add(1);
                    cblkno += 1;
                }

                cblk = match (*prc).cblks {
                    tcd::TcdCblks::Enc(cblks) => cblks,
                    _ => ptr::null_mut(),
                };
                cblkno = 0;
                while cblkno < l_nb_blocks {
                    let layer = (*cblk).layers_storage.as_mut_ptr().add(layno as usize);
                    let mut increment = 0u32;
                    let mut nump = 0u32;
                    let mut len = 0u32;

                    if (*cblk).numpasses == 0 {
                        if (*prc)
                            .incltree
                            .as_mut()
                            .unwrap()
                            .encode(&mut bio, cblkno, (layno + 1) as i32)
                            .is_err()
                        {
                            return Err(T2Error::PacketHeader);
                        }
                    } else if bio.putbit(((*layer).numpasses != 0) as u32).is_err() {
                        return Err(T2Error::PacketHeader);
                    }

                    if (*layer).numpasses == 0 {
                        cblk = cblk.add(1);
                        cblkno += 1;
                        continue;
                    }

                    if (*cblk).numpasses == 0 {
                        (*cblk).numlenbits = 3;
                        if (*prc)
                            .imsbtree
                            .as_mut()
                            .unwrap()
                            .encode(&mut bio, cblkno, 999)
                            .is_err()
                        {
                            return Err(T2Error::PacketHeader);
                        }
                    }

                    if opj_t2_putnumpasses(&mut bio, (*layer).numpasses).is_err() {
                        return Err(T2Error::PacketHeader);
                    }
                    let l_nb_passes = (*cblk).numpasses + (*layer).numpasses;
                    let mut pass = (*cblk)
                        .passes_storage
                        .as_mut_ptr()
                        .add((*cblk).numpasses as usize);
                    let mut passno = (*cblk).numpasses;
                    while passno < l_nb_passes {
                        nump += 1;
                        len += (*pass).len;
                        if (*pass).term != 0
                            || passno == ((*cblk).numpasses + (*layer).numpasses) - 1
                        {
                            increment = (increment as i32).max(
                                len.checked_ilog2().unwrap_or(0) as i32 + 1
                                    - ((*cblk).numlenbits as i32
                                        + nump.checked_ilog2().unwrap_or(0) as i32),
                            ) as u32;
                            len = 0;
                            nump = 0;
                        }
                        pass = pass.add(1);
                        passno += 1;
                    }
                    if opj_t2_putcommacode(&mut bio, increment as i32).is_err() {
                        return Err(T2Error::PacketHeader);
                    }
                    (*cblk).numlenbits += increment;

                    pass = (*cblk)
                        .passes_storage
                        .as_mut_ptr()
                        .add((*cblk).numpasses as usize);
                    passno = (*cblk).numpasses;
                    while passno < l_nb_passes {
                        nump += 1;
                        len += (*pass).len;
                        if (*pass).term != 0
                            || passno == ((*cblk).numpasses + (*layer).numpasses) - 1
                        {
                            if bio
                                .write(len, (*cblk).numlenbits + nump.checked_ilog2().unwrap_or(0))
                                .is_err()
                            {
                                return Err(T2Error::PacketHeader);
                            }
                            len = 0;
                            nump = 0;
                        }
                        pass = pass.add(1);
                        passno += 1;
                    }
                    cblk = cblk.add(1);
                    cblkno += 1;
                }
            }
            band = band.add(1);
            bandno += 1;
        }

        if bio::opj_bio_flush(&mut bio).is_err() {
            return Err(T2Error::PacketHeader);
        }
        let l_nb_bytes = bio.numbytes() as u32;
        c = c.add(l_nb_bytes as usize);
        length -= l_nb_bytes;

        if (tcp.csty & J2K_CP_CSTY_EPH) != 0 {
            if length < 2 {
                if p_t2_mode == T2Mode::FinalPass {
                    manager.as_mut().emit(
                        event::EventKind::Error,
                        "opj_t2_encode_packet(): insufficient output buffer",
                    );
                }
                return Err(T2Error::InsufficientOutputBuffer);
            }
            *c.add(0) = 255;
            *c.add(1) = 146;
            c = c.add(2);
            length -= 2;
        }

        if let Some(ci) = cstr_info.as_deref_mut() {
            if ci.index_write != 0 {
                let info_tl = ci.tile.add(tileno as usize);
                let info_pk = (*info_tl).packet.add(ci.packno as usize);
                (*info_pk).end_ph_pos = c.offset_from(dest_ptr) as i64;
            }
        }

        band = (*res).bands.as_mut_ptr();
        bandno = 0;
        while !packet_empty && bandno < (*res).numbands {
            if !tcd::opj_tcd_is_band_empty(&*band) {
                let prc = (*band).precincts_storage.as_mut_ptr().add(precno as usize);
                let l_nb_blocks = (*prc).cw * (*prc).ch;
                let mut cblk = match (*prc).cblks {
                    tcd::TcdCblks::Enc(cblks) => cblks,
                    _ => ptr::null_mut(),
                };
                let mut cblkno = 0;
                while cblkno < l_nb_blocks {
                    let layer = (*cblk).layers_storage.as_mut_ptr().add(layno as usize);
                    if (*layer).numpasses == 0 {
                        cblk = cblk.add(1);
                        cblkno += 1;
                        continue;
                    }
                    if (*layer).len > length {
                        if p_t2_mode == T2Mode::FinalPass {
                            manager.as_mut().emit(
                                event::EventKind::Error,
                                "opj_t2_encode_packet(): insufficient output buffer",
                            );
                        }
                        return Err(T2Error::InsufficientOutputBuffer);
                    }
                    if p_t2_mode == T2Mode::FinalPass {
                        ptr::copy_nonoverlapping(
                            (*layer).data as *const u8,
                            c,
                            (*layer).len as usize,
                        );
                    }
                    (*cblk).numpasses += (*layer).numpasses;
                    c = c.add((*layer).len as usize);
                    length -= (*layer).len;

                    if let Some(ci) = cstr_info.as_deref_mut() {
                        if ci.index_write != 0 {
                            let info_tl = ci.tile.add(tileno as usize);
                            let info_pk = (*info_tl).packet.add(ci.packno as usize);
                            (*info_pk).disto += (*layer).disto;
                            if ci.d_max < (*info_pk).disto {
                                ci.d_max = (*info_pk).disto;
                            }
                        }
                    }
                    cblk = cblk.add(1);
                    cblkno += 1;
                }
            }
            band = band.add(1);
            bandno += 1;
        }

        assert!(c >= dest_ptr);
        Ok(c.offset_from(dest_ptr) as u32)
    }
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
        let mut manager = p_pi.manager;
        // SAFETY: the reporter outlives the packet iterator (see `pi`).
        let mut emit =
            |kind: event::EventKind, msg: &str| unsafe { manager.as_mut() }.emit(kind, msg);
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
                self.cp.ppm_data,
                self.cp.ppm_len,
            );
            (HeaderSource::Ppm, r)
        } else if p_tcp.ppt {
            let r = ppx_range(&p_tcp.ppt_buffer_storage, p_tcp.ppt_data, p_tcp.ppt_len);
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
                let band_numbps = l_band.numbps;
                let Some(l_prc) = l_band.precincts_storage.get_mut(precno) else {
                    emit(event::EventKind::Error, "Invalid precinct");
                    return Err(T2Error::PacketHeader);
                };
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
                        let newpasses = if (cblksty & J2K_CCP_CBLKSTY_HT) != 0 {
                            if l_segno == 0 {
                                1
                            } else {
                                n
                            }
                        } else {
                            (seg.maxpasses.wrapping_sub(seg.numpasses) as i32).min(n)
                        };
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
                if !self.cp.ppm_buffer_storage.is_empty() {
                    // SAFETY: new_off <= range.end <= storage.len().
                    self.cp.ppm_data =
                        unsafe { self.cp.ppm_buffer_storage.as_mut_ptr().add(new_off) };
                }
            }
            HeaderSource::Ppt => {
                p_tcp.ppt_len -= l_header_length as u32;
                if !p_tcp.ppt_buffer_storage.is_empty() {
                    // SAFETY: new_off <= range.end <= storage.len().
                    p_tcp.ppt_data = unsafe { p_tcp.ppt_buffer_storage.as_mut_ptr().add(new_off) };
                }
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
        let mut manager = p_pi.manager;
        // SAFETY: the reporter outlives the packet iterator (see `pi`).
        let mut emit =
            |kind: event::EventKind, msg: &str| unsafe { manager.as_mut() }.emit(kind, msg);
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
        let mut manager = p_pi.manager;
        // SAFETY: the reporter outlives the packet iterator (see `pi`).
        let mut emit =
            |kind: event::EventKind, msg: &str| unsafe { manager.as_mut() }.emit(kind, msg);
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

    if (cblksty & J2K_CCP_CBLKSTY_TERMALL) != 0 {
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
    fn ppx_range_rejects_foreign_cursor() {
        let storage = vec![0u8; 16];
        let other = [0u8; 4];
        let base = storage.as_ptr();
        assert_eq!(ppx_range(&storage, base, 16), Some(0..16));
        assert_eq!(ppx_range(&storage, base.wrapping_add(4), 12), Some(4..16));
        assert_eq!(ppx_range(&storage, base.wrapping_add(4), 13), None);
        assert_eq!(ppx_range(&storage, other.as_ptr(), 1), None);
        assert_eq!(ppx_range(&storage, core::ptr::null(), 1), None);
        assert_eq!(ppx_range(&storage, core::ptr::null(), 0), Some(0..0));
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

    #[test]
    fn precinct_cblks_must_exist() {
        let mut cblks = vec![tcd::opj_tcd_cblk_dec::default(); 4];
        assert_eq!(prc_dec_cblks(&mut cblks, 2, 2).map(|c| c.len()), Ok(4));
        assert!(prc_dec_cblks(&mut cblks, 3, 2).is_err());
        assert!(prc_dec_cblks(&mut cblks, u32::MAX, u32::MAX).is_err());
        assert_eq!(prc_dec_cblks(&mut [], 0, 7).map(|c| c.len()), Ok(0));
    }
}
