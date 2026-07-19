# Idiomatic Rust refactor roadmap

Goal: turn this c2rust-mechanical translation into a memory-safe, idiomatic Rust
crate **without regressing decode parity** with the OpenJPEG C reference.

## The safety net (non-negotiable)

After **every** change, both must stay green:

```sh
cargo test
tools/parity_check.sh          # 13 HTJ2K fixtures, byte-exact md5 gate
```

`parity_check.sh` decodes each fixture with the CLI and compares the md5 of the
decoded PGM to `tools/parity_baseline.txt` (captured while byte-exact with the C
reference). Regenerate only with `--update`, and only when a change *intentionally*
alters output (should be rare — most refactors must be output-preserving).

Baseline scale at start: **435 unsafe, 462 raw-pointer casts, 1480 `.offset/.add`,
1 `static mut`.** Target: drive these toward zero, module by module.

**STATUS: `unsafe fn` count 435 → 17 (−96%).** Fully-safe modules (0 `unsafe fn`):
`j2k`, `tcd`, `mqc`, `jp2`, `t2`, `pi`, `ht_dec`, `bio`, `tgt`, `image`, `invert`,
`cio`, `mct`, `sparse_array`, `thread`. The **17 remaining** are `t1` (7) + `dwt`
(10) — the innermost DWT-lifting and tier-1 flag-plane hot loops:
- `dwt` (10): `idwt53_h`/`idwt53_v` (+ SIMD `_mcols_simd`), the four
  `encode_and_deinterleave_*` (fn-pointer-typed callbacks), `v8dwt_interleave_h/v`.
  Each walks the **tile-sample buffer** (`tiledp`/`array`/`row`) and DWT scratch
  (`tmp`) with strided pointer arithmetic; retyping needs the tile-data slice with
  its full length reconstructed at the caller (the job handler) and, for the
  encode callbacks, the shared `opj_encode_and_deinterleave_*_fnptr_type` alias
  changed in lockstep.
- `t1` (7): `update_flags` + the sig/ref/cln **pass-steps** (`flagsp`/`datap` into
  the flag & sample planes with deliberate `cur_sig`/`nxt_sig` double-buffering by
  `y&4`, needing `split_at_mut`) + `decode_cblks` (the `tilec ⊂ tcd` self-alias).

Everything *outside* these innermost loops is converted: the DWT
`decode_partial_1(_parallel)` and `interleave_partial_h/v` (slice-indexed macros /
scoped `&mut dest[off..]` sub-slices), the `V8DwtLocal`/`cblk`/`tilec` whole-struct
shadow transforms, and all `Option<&mut>`/`&[f64]`/`&[u32]`/`&mut [PiIterator]`
arg retypes. What's left is the true hot core; a mistake there is UB/silent
corruption, so it's done case-by-case, gate-verified — not mechanically.

The final relabel wave used the key lever: with `#![deny(unsafe_op_in_unsafe_fn)]`
every unsafe op already sits in an explicit block, so **any `unsafe fn` with no
raw-pointer argument** relabels to a safe `pub fn` behaviour-neutrally — its
borrowed-struct-pointer derefs stay in localized, `# Safety`-documented blocks
whose invariants are upheld by codec construction (verified byte-exact by the
gates after every wave).

The **21 remaining** all take a **data-buffer** raw-pointer *argument*:
- `dwt` (14): `idwt53_h/v` (+ SIMD `_mcols_simd`), `encode_and_deinterleave_*`
  (fn-pointer-typed via `opj_encode_and_deinterleave_*_fnptr_type`),
  `interleave_partial_*`, `decode_partial_1*`, `v8dwt_interleave_h/v`. Scratch
  (`tmp`) + tile-data (`tiledp`/`array`/`row`/`dest`/`a`) buffers; the v8
  interleave functions have the uncertain-input-length hazard. (`v8dwt_decode`
  and `interleave_partial_h/v` — whose only raw arg was the `V8DwtLocal` scratch
  struct — are DONE via the shadow transform.)
- `t1` (7): `update_flags` + the sig/ref/cln **pass-step** fns take `flagsp`/
  `datap` into the flag/data planes with deliberate **double-buffered aliasing**
  (`cur_sig`/`nxt_sig` by `y&4`); `decode_cblks` is the `tilec ⊂ tcd` self-alias.
  (`encode_cblks`'s `mct_norms` is DONE via the `&[f64]` retype.)

DONE across the earlier waves: the whole j2k/tcd/mqc/jp2/t2/pi surface, incl. the
`cstr_info`/`marker_info` → `Option<&mut>` retypes (t2 encode cluster), the
`comps_indices`/`mct_norms`/`pi` slice-arg retypes, and every no-raw-arg relabel.
What's left is the pure buffer core described in the STATUS block above.

## Phases (ordered: safest/highest-leverage first)

- [x] **P1 — Kill trivially-unsafe globals.** `static mut` → atomics; audit other
  process-global state. Small, mechanical, removes real UB risk.
- [~] **P2 — Slice-ify buffers, module by module.** Replace `*mut u8/u32` + `.offset`
  with slices + indexing, starting with self-contained hot modules
  (`ht_dec`, `dwt`, `mqc`, `t1`, `tgt`), then the wiring (`tcd`, `pi`, `t2`).
  This is the bulk of the unsafe reduction. Verify parity after each module.
  - [x] `ht_dec` bit-readers `dec_mel` / `rev_struct` / `frwd_struct` → `&[u8]` + cursor
    (all reader methods now safe; ht_dec unsafe 30 → 14).
  - [ ] `ht_dec::opj_t1_ht_decode_cblk` flag/sample `*mut u32` buffers (`sip`/`sp`/`lsp`
    /`sigma`/`mbr`) → indexed slices into `t1.data`/`t1.flags`.
    **Design (analysis done — execution is mechanical, ~218 pointer ops):**
    - Sample buffer: borrow `&mut t1.data_storage[..width*height]` (it's `Vec<i32>`,
      used as `u32`); reinterpret per access with `x as u32` / `v as i32` (bit-exact).
    - Flag regions: `t1.flags_storage` is `Vec<u32>`; the four scratch planes are
      fixed 132-u32 regions. `let (s1, r) = flags.split_at_mut(132); …` yields four
      disjoint `&mut [u32]` (`sigma1`,`sigma2`,`mbr1`,`mbr2`) — no aliasing.
    - `line_state`: currently the `u32` flag buffer type-punned to `u8` at offset 528.
      Add a dedicated `line_state_storage: Vec<u8>` (528 bytes) to `T1`, allocate it in
      `opj_t1_allocate_buffers`, and index it directly as bytes.
    - Double-buffering (`cur_sig`/`nxt_sig` swap by `y & 4`): select with
      `let (cur, nxt) = if y & 4 != 0 { (&mut *s2, &mut *s1) } else { (&mut *s1, &mut *s2) };`
      (disjoint reborrows are allowed). Replace every `p.offset(k)` walk with an index
      `+ k` and `*p`/`p = p.offset(1)` with `slice[idx]`/`idx += 1`.
    - Verify after: `cargo test` (parity gate covers this path fully) before commit.
  - [~] `dwt` lifting layer converted (`dwt` unsafe fns 62 → 35). Reusable pattern:
    "offset pointers into one array" → "one slice + `usize` offsets"; index arithmetic
    preserves in-place bit-exact semantics. Covered **9/7 and 5/3, encode and decode**:
    `encode_step1/step1_combined/step2/encode_1_real`, `v8dwt_encode_step1/step2`,
    `v8dwt_decode_step1/step2`, `idwt53_h_cas0/cas1`, `idwt3_v_cas0/cas1`, and the
    copy helpers `deinterleave_h`, `deinterleave_v_cols`, `fetch_cols_vertical_pass`,
    `segment_grow`, `get_band_coordinates` (→ `Option<&mut>`). Deleted dead code: the
    scalar `DwtLocal` path (with the risky OOB `decode_1_`), SSE/NEON stubs,
    `loop_short_sse`, `final_memcpy`.
  - [ ] `dwt` remaining: the v8 **interleave** functions have uncertain input-buffer
    lengths (unsafe to slice with a guessed length) and the dispatchers take
    `DwtLocal`/tile structs — the harder structural tier.
  - [~] module `pi` swept: unsafe fns **19 → 4** — all packet-iterator next()
    dispatchers, the decode/encode POC update pairs, and the encoding-parameter
    calculators (`get_all_encoding_parameters` + precinct `prcw/prch_storage`).
    Remaining 4 are the array-building constructors (`pi_create`, `create_decode`,
    `initialise_encode`, `create_encode`) — structural (raw-pointer scaffolding).
  - [ ] modules `mqc` (decode path — `bp`/`start` are raw cursors over *borrowed*
    code-block buffers; needs threaded slices/offsets, P4-adjacent), `t1`, `tcd`
    (borrowed `image`/`tcp`/`tcd_image`), `t2`.
    - [~] `tcd` partial: the read-only size calculators (`get_decoded_tile_size`,
      `get_encoder_input_buffer_size`) are now `pub fn` — `tcd_image`/`tiles`/
      `resolutions`/`comps` all have storage siblings, so only the one borrowed
      `p_tcd.image` deref stays in a documented `unsafe` block (25 → 23).
    - **BOUNDARY (verified by the round-trip gate):** the tile-component **sample
      buffers** are NOT safely indexable via `data_storage`. `tilecomp.data` is only
      *sometimes* `data_storage.as_mut_ptr()` — `owns_data` can be false, the buffer
      may be externally provided, and `data_storage` can be reallocated leaving `data`
      pointing at the previous allocation (byte-exact C reads the stale `data`). So the
      data-walking functions (`dc_level_shift_encode/decode`, `mct_encode/decode`, the
      dwt/t1 dispatchers) must keep using `data`/`data_win` until `opj_tcd` gets a real
      owned-buffer model — do **not** blind-swap them to `data_storage[..]` (a naive
      attempt failed round-trip 9/9 and was reverted).
    - **Root cause diagnosed (instrumented, not guessed):** on the **encode** path
      `j2k.rs:10482` does `(*l_tilec).data = (*l_img_comp).data; owns_data = false` —
      the tile component **aliases the source image component's buffer** (zero-copy),
      so at `dc_level_shift_encode` time `data_storage.len() == 0` and `data` points
      into `image.comps[c].data_storage`. On **decode**, `data` is the tile's own
      `data_storage` (via `opj_alloc_tile_component_data`). So the owned-buffer model
      must branch on `owns_data`: encode walks `image_comp.data_storage`, decode walks
      `tilec.data_storage`. That is the concrete, verified fix path — a real refactor
      of the buffer ownership, not a mechanical index swap.
    - [~] **Both decode-side data-walks crossed:** `opj_tcd_dc_level_shift_decode`
      and `opj_tcd_mct_decode` are now `pub fn` (25 → 21). On decode `data ==
      data_storage.as_mut_ptr()` (instrumented) and `data_win` is only ever null or
      `data_win_storage.as_mut_ptr()` (tcd.rs:1793, structural), so the strided /
      multi-component walks index those storages directly; only the borrowed
      `p_tcd.tcp`/`p_tcd.image` derefs stay in localized `unsafe`. The i32-slot f32
      type-pun became `f32::from_bits` (scalar) / a documented `samples_as_f32_mut`
      slice helper (mct); the mct callees were already safe, and the 3/N disjoint
      component buffers come from `iter_mut()`. Covered byte-exact by parity (dc-shift,
      RCT) and the round-trip RGB±MCT configs (RCT i32 + ICT f32).
    - [~] **tcd decode functions converted (25 → 19):** `get_decoded_tile_size`,
      `get_encoder_input_buffer_size`, `dc_level_shift_decode`, `mct_decode`,
      `update_tile_data` (final output pack), `dwt_decode`. All parity/round-trip
      byte-exact. (`t2_decode` keeps `unsafe fn` + a `# Safety` doc: it takes a raw
      `p_cstr_index` arg with a real safety contract — `clippy::not_unsafe_ptr_arg_deref`
      correctly flags making it safe; its body was still cleaned up. A raw-pointer
      *argument* forces `unsafe fn`; raw pointers created *internally* do not.)
    - **De-alias pattern for dispatcher self-aliases:** `dwt::opj_dwt_decode/_real`
      took `&opj_tcd` **and** a raw `*mut tilec` pointing *into* it (only raw pointers
      can express that overlap). They read just `whole_tile_decoding` + `thread_pool`,
      so changing the signature to pass **those two fields by value** removes the
      `&opj_tcd`, and the tcd dispatcher (`opj_tcd_dwt_decode`) becomes `pub fn` — it
      reads the tile from `tcd_image_storage`, gets per-component scalars via localized
      borrowed derefs, and hands the callee a `tilec` raw ptr with no aliased `&tcd`.
      Works when the callee needs only a few *copyable* fields; `t1_decode_cblks` reads
      ~7 fields incl. `tcd_image`/`image`/`tcp`, so it needs a larger refactor.
    - **Encode-side data-walks stay blocked (confirmed, not assumed):** on encode
      `tilec.data` aliases `image_comp.data` (`== image_comp.data_storage.as_mut_ptr()`,
      image.rs:51), but that is the buffer for the *whole image component* while the
      tile operates on a *sub-region* — so indexing `image_comp.data_storage` would only
      be correct for the single-tile case the gates happen to exercise (a multi-tile
      hazard the gate can't catch). They need the real owned-buffer model, not an index
      swap. Remaining decode `dwt_decode`/`t1_decode` are thread-pool dispatchers that
      hand raw `tilecomp` pointers to parallel dwt/t1 jobs — need the callee signatures
      converted first.
    **Refined understanding of the c2rust `*mut T` + `Vec` storage pattern:**
    - When the raw `field` is just a cached `field_storage.as_mut_ptr()`, code that
      does `(*field.add(i)).x` can be rewritten as `field_storage[i].x` — **safe,
      no lifetime, no Copy break** (see `opj_tcd_is_subband_area_of_interest`). This
      is the main lever and applies to many accessors.
    - The genuinely hard cases are **borrowed** raw pointers with no storage sibling
      (e.g. `opj_tcd.image: *mut opj_image` points at the caller's image) — those do
      need a lifetime on the containing struct, or the function should take the leaf
      struct (`image`/`tile`/`tccp`) as a parameter instead of dereferencing it.
    - Convert one function/struct at a time, gate-verified.
    - **`mem::take` self-alias pattern** (new): the encode-path `write_*` markers
      build the marker in `p_j2k.…m_header_tile_data` (a cached `as_mut_ptr()` of the
      encoder scratch `Vec`) and pass `&mut p_j2k` to a `*_in_memory` helper at the
      same time — a self-alias c2rust papered over with `from_raw_parts`. Fix: copy
      any needed scalars into locals, `let mut buf = mem::take(&mut …scratch_storage)`,
      fill+stream `buf`, then restore `…scratch_storage = buf`. The heap allocation
      (and the cached raw ptr) survive the move, so it stays bit-exact. Applied to
      `write_poc/coc/qcc/eoc` and their `*_in_memory` helpers.
    - **Spurious-`unsafe fn` sweep (enabled by the P6 deny-lint) — COMPLETE to a
      fixpoint.** Once `#![deny(unsafe_op_in_unsafe_fn)]` is on and every real unsafe
      op is inside an explicit block, an `unsafe fn` with no `unsafe {` in its body
      provably has zero unsafe ops, and one whose body is a single *redundant* wrapper
      (rustc `unused_unsafe`) likewise has none. Swept both: **36 no-block fns** dropped
      their `unsafe`, then the cascade of newly-redundant body-wrappers was removed too
      (`read_header`, `end_compress`, `set_imf_parameters`, `need_nb_tile_parts_correction`,
      `set_decoded_components`, `write_fidx` + their openjpeg dispatch arms). Re-scan now
      reports **0** no-block and **0** redundant-wrapper unsafe fns — every remaining
      `unsafe fn` genuinely performs an unsafe op. Only the two procedure-macro
      `#[allow(unused_unsafe)]` remain (they wrap both safe and still-unsafe procedures).
      `copy_default_tcp_and_create_tcd` was verified to genuinely need its block (kept).
    - **j2k progress:** unsafe fns 134 → ~55 via the patterns above (size/compare
      helpers, `get_num_tp`, poc/coc/qcc/eoc writer pairs, `read_coc`, the spurious
      sweep, the read/write marker sweep, the SPCod/SQcd + SPCoc/SQcc body writers,
      `read_ppm`, `update_image_dimensions`, `are_all_used_components_decoded`,
      `check_poc_val` (slice-arg retype), `write_soc`, the whole dump chain
      (`j2k_dump`/`dump_mh_index`/dumps), `j2k_get_cstr_index` (Clone deep-copy),
      `move_data_from_codec_to_output_image`, `update_rates` (rate tables via
      tcps_storage), the SPCod/SQcd **read** body parsers
      (`read_sp_cod_sp_coc`/`read_s_qcd_s_qcc`) via the scoped `&mut tccp`
      select, the whole **SIZ** path (`read_siz` — 278 lines, disjoint
      `&mut` field borrows + storage indexing — plus
      `allocate_tile_element_cstr_index`), `set_decoded_resolution_factor`,
      the **TLM SOT-offset cursor** converted from a raw pointer to a `usize`
      index (unblocking `update_tlm`/`write_tlm`/`write_rgn`), `write_com`
      (comment_storage slice), `read_unk`, and **`build_tp_index_from_tlm`**
      (probed: 12/14 fixtures exercise it). **Crate-wide `unsafe fn` count
      435 → 147 (~66%), spurious sweep at a fixpoint (re-scanned crate-wide).**
      Remaining j2k unsafe is the harder tier: the **MCT / Part-2 marker
      family** (read/write mct-mcc-mco/cbd records, `add_mct`,
      `setup_mct_encoding`) — none of which any fixture exercises, so they are
      **unverifiable** and deliberately left; the **raw-ptr-arg orchestrators**
      (`decode`/`encode`/`get_tile`/`write_tile`/`pre_write_tile`/
      `post_write_tile`/`write_first_tile_part`/`write_all_tile_parts`/
      `read_tile_header`/`decode_tile`/`decode_tiles`/`decode_one_tile`/
      `read_header_procedure`/`write_sod`) that forward a raw `*mut cstr_index`/
      `cstr_info` to the tcd encode/decode entry points — these need the tcd API
      arg retyped (`*mut` → `Option<&mut>`) first (P4); the encode sample-buffer
      data-walk (`get_tile_data`); `setup_encoder` (large); `create_tcd` /
      `copy_default_tcp_and_create_tcd` (the latter genuinely needs its block);
      and `write_sot` (still uses the header buffer + tlm bookkeeping). `write_com`
      and the tlm-offset cursor users (`update_tlm`/`write_tlm`/`write_rgn`) are
      now DONE. `j2k_get_cstr_info` is
      left unsafe on purpose: it faithfully reproduces a C byte-count quirk
      (`memcpy(dst, tccp->prch, numresolutions)` — copies `numresolutions` *bytes*
      out of a `Vec<u32>`), which is fiddly to re-express safely and sits on a
      **gate-uncovered** info path, so a naive slice rewrite would risk a silent
      behavioural change with nothing to catch it.
    - **jp2 module essentially done: 50 → 3.** Box readers (ihdr/ftyp/colr/bpcc/pclr/
      cmap/cdef, check_color, apply_cdef) via storage-index + drop the c2rust
      `jp2 as *mut` artifact; the procedure-execution chain (`exec` + read_header/
      end_decompress/end_compress/start_compress) via `mem::replace` to break the
      list-borrow self-alias; the box-reading dispatch (read_jp2h/read_header_procedure)
      by retyping the handler fn-pointer from `unsafe fn` to safe `fn` (all handlers
      are now safe); the thin j2k-forwarding wrappers (decode/decode_tile/encode/…) by
      localizing the still-unsafe j2k call; `create`/`default_validation`/color-post.
      Verified byte-exact on the `.jph` decode path (probed to confirm the fixtures
      exercise the jp2 boxes). Remaining 3: `apply_pclr` + `setup_encoder` (JP2
      palette/encode — NOT in the fixture set, so unverifiable without new fixtures)
      and `jpip_write_iptr` (raw-pointer *argument* → correctly stays `unsafe fn`).
- [~] **P3 — Idiomatic error handling.** Replace `bool`/`Option` "success" returns
  and the `event::EventReporter` + mutex plumbing with `Result<T, DecodeError>`
  and a `log`-style hook. Remove the `NonNull<dyn EventReporter>` / `MutexHandle`.
  - [x] `thread::lock_manager` safe helper encapsulates the mutex-handle deref
    (17 open-coded `unsafe { m.as_ref() }.lock()` sites → 1 audited place).
  - [x] `opj_t1_ht_decode_cblk` takes `p_manager: &mut dyn EventReporter` (was
    `NonNull`); 11 `manager.as_mut().emit()` derefs are now safe `emit()` calls.
  - [x] several j2k marker writers/readers now return `Result<_, J2kMarkerWriteError>`
    / `TcdError` (e.g. `write_coc/qcc_in_memory`, tcd tile ops) rather than bare bool.
  - [x] the new safe facade (`api.rs`, see P5) exposes a fully `Result`-based
    error surface (`api::Error`, `From<OpenJpegError>`) at the public boundary —
    the idiomatic-error goal realized where external callers actually touch it.
  - [ ] apply the same `&mut dyn` / `Result` treatment comprehensively across the
    *internal* j2k/jp2/tcd surface. Remaining bulk is structural: the worker-job
    `EventReporter` **mutex-handle** plumbing (`t1`/`ht_dec`/`tcd` pass a
    `NonNull<dyn EventReporter>` + `MutexHandle` into thread-pool jobs) and the
    procedure-list `bool` contracts (validation/exec fn-pointer lists are typed
    `fn(...) -> bool`, so converting them means changing the list dispatch too) —
    each needs its own pass, like the P4 unwind.
- [~] **P4 — Replace C-isms.** Procedure/validation function-pointer lists → direct
  typed calls; `CodecStream` → `std::io::{Read,Seek}`-based; drop defensive checks
  that only existed to mirror C control flow.
  - [x] dropped the dead `p_cstr_index` parameter from the whole t2 **decode**
    chain (`opj_t2_decode_packets`/`opj_tcd_t2_decode`/`opj_tcd_decode_tile` +
    the j2k caller). It was a pure c2rust dead-C-ism: the caller type-punned
    `opj_codestream_index` → `*mut opj_codestream_info_v2`, the tcd layers
    forwarded it unchanged, and `t2_decode_packets` discarded it (`let _ = …`).
  - [~] **borrowed-pointer unwind STARTED** (the sound, incremental form of the
    `opj_tcd` fix). `opj_tcd_t2_decode` now takes `p_image`/`p_cp` as `&mut`
    parameters (fed straight to the already-safe `opj_t2_create`) instead of
    dereferencing the stored `p_tcd.image`/`p_tcd.cp` raw pointers; its caller
    surfaces those views as typed refs. **Pattern:** a callee stops derefing the
    self-referential field and takes the leaf as a param; the already-unsafe
    caller supplies it, pushing the raw access one level up — repeat until it
    bottoms out at j2k's safe `m_private_image_storage` / `m_cp`.
  - [x] **raw-ptr-arg → `&mut` transform (a big, sound batch).** Many functions
    were `unsafe fn` *only* because `clippy::not_unsafe_ptr_arg_deref` fires on a
    raw-pointer **argument** — not because of any caller contract. When that arg
    is a **whole struct disjoint from the fn's other reference args**, retyping it
    `*mut T → &mut T` and shadowing it back to a raw local (`let x: *mut T = x;`)
    leaves the body byte-identical, is sound (the `&mut` guarantees validity), and
    turns the fn into a safe `pub fn`. Applied to: the 4 dwt entry points
    (`opj_dwt_{decode,decode_real,encode,encode_real}`), the 5 dwt tile procedures
    (`encode_procedure`, `decode_tile{,_97}`, `decode_partial_{tile,97}`),
    `init_sparse_array`, `opj_t1_decode_cblk`, `opj_t1_ht_decode_cblk` (the
    ~1000-line HT decoder — **ht_dec now 0 unsafe fns**), `opj_jpip_write_iptr`,
    and (with the `mct_norms: *const f64 → &[f64]` slice cascade)
    `opj_t1_getwmsedec` + `opj_t1_encode_cblk`. **Soundness guard:** the transform
    is INVALID when the raw arg aliases another arg — e.g. `opj_t1_decode_cblks`
    takes both `&mut tcd` and `tilec: *mut` where `tilec ⊂ tcd.tcd_image`; two
    `&mut` into overlapping memory would be UB, so it (and the other self-alias
    orchestrators) correctly stays `unsafe fn`. Crate `unsafe fn` **147 → 132**
    this batch, zero gate regressions.
  - [x] removed the dead `p_pack_info` arg from the whole t2 packet chain
    (`decode_packet`/`skip_packet`/`read_packet_header`): its only origin was
    `ptr::null_mut()`, so the two guarded `(*p_pack_info).end_ph_pos` writes
    never ran — another c2rust dead-C-ism deleted.
  - [x] **first deep rate-allocation tree walk converted:** `opj_tcd_makelayer`
    is now safe via full storage-index navigation (`tcd_image_storage → …
    → cblks_enc_storage → passes/layers_storage`), with `distolayer` accumulated
    in a local `f64` (same add-order ⇒ bit-identical) so the deep cblk borrow
    never overlaps `tile.distolayer`. **This was unblocked by first closing a
    coverage gap (P6):** every prior round-trip config used `tcp_rates[0]=0`
    (lossless allocation → all passes kept), so makelayer's *pass selection* was
    untested; `tests/roundtrip.rs` now has a rate-limited (20:1/6:1) config that
    genuinely exercises it. `makelayer_fixed`/`rateallocate` remain: the former is
    the fixed-quality path (not exercised by the disto-alloc round-trip), the
    latter is 255 lines mixing the covered tree-walk with borrowed `cp`/`tcp`/
    `image` reads and an **uncovered** `cstr_info` branch — a focused pass each.
    Crate `unsafe fn` now **131** (435 → 131, −70%).
  - [ ] **THE gating structural blocker for the whole remaining unsafe surface:**
    `opj_tcd` holds **borrowed** raw pointers `image: *mut opj_image`,
    `cp: *mut opj_cp`, `tcp: *mut opj_tcp` (views into caller-owned state, **no
    storage sibling** — unlike `tcd_image`, which has `tcd_image_storage`). Every
    remaining tcd/t2 function derefs at least one of these, so they cannot go safe
    until `opj_tcd` either gains a lifetime parameter (`opj_tcd<'a>` with
    `&'a mut opj_image` / `&'a opj_cp`) or those leaves are passed in as arguments.
    That single change unblocks: the deep tile-tree walks (`t2` packet
    read/write/skip, `tcd` `makelayer`/`rateallocate`), the raw-ptr-arg
    orchestrators, and the `init_tile` family. It is a cross-module signature
    refactor that needs its own session + full re-verification (the deep walks are
    only *thinly* covered — decode by parity, encode rate-alloc only by the lossy
    round-trip within tolerance), so it must not be rushed against the safety net.
- [~] **P5 — Types & public API.** Rename `opj_*`/snake_case-C structs to Rust
  conventions; encapsulate fields; expose a small safe API (`Decoder`, `Image`,
  `Codec`); make the CLI a thin client of it.
  - [x] **safe facade STARTED** — `src/lib/openjp2/api.rs` exposes
    `Format::{J2k,Jp2}` (+ `detect()`), `Decoder` (`new`/`with_threads`/`decode`)
    and `Encoder` (`new_j2k`/`encode`), hiding the `opj_codec_private` +
    `CodecStream` + `EventReporter` plumbing behind a `Result`-returning surface.
    It is a thin additive layer over the already-safe `opj_*` entry points
    (no codec-behaviour change). `tests/api.rs` round-trips gray + RGB through it;
    `src/bin/openjp2.rs decode()` is now a thin client of the facade (its
    hand-rolled `create_decoder`/`create_input_stream` helpers deleted) — parity
    stays byte-exact through the facade-driven CLI.
  - [ ] remaining P5: rename the `opj_*` snake_case-C structs/fields to Rust
    conventions and encapsulate fields (currently `pub` for the translation);
    extend the facade to cover tiled/streamed decode and the JP2 encode path.
    This is a large surface-rename pass, deferred (it churns every module).
- [~] **P6 — Tests, docs, lints.**
  - [x] parity gate promoted to a `tests/parity.rs` integration test; encode
    round-trip harness (`tests/roundtrip.rs`, 9 configs); MCT/uvlc/`read_le_uint32`
    unit tests. All run under `cargo test`.
  - [x] module-level `//!` docs on all 22 core modules.
  - [x] machine-applicable clippy idiom pass (is_multiple_of, RangeInclusive::contains,
    int_plus_one, …) across j2k/pi/dwt/t1/bin, gate-verified.
  - [x] `#![deny(unsafe_op_in_unsafe_fn)]` enforced crate-wide (applied mechanically
    via `cargo fix`; every unsafe op now sits in an explicit `unsafe {}` block).
    Compile-time-only, verified byte-exact (parity 13/13, round-trip 9/9).
  - [x] `cargo fmt` applied crate-wide (the c2rust output was never rustfmt-clean).
  - [x] expanded `README.md` (status, build/test, the two gates, CLI, architecture).
  - [x] fixed the two **deny-by-default clippy errors** (real issues, not style):
    `panicking_overflow_checks` in `t2::skip_packet_data` (`a+b < a` C overflow test
    panics in Rust debug → `checked_add`); `self_assignment` no-op in the cstr_info
    packet-index path. Zero deny-level clippy errors remain.
  - [x] **`cargo clippy --all-targets` is clean (0 warnings).** All mechanically-safe
    default lints fixed in isolated per-lint passes (`assign_op_pattern`,
    `mem_replace_option_with_some`, `needless_late_init`, `manual_div_ceil`,
    `collapsible_if/else`, `question_mark`, `needless_if`, `unnecessary_mut_passed`,
    …), each avoiding the `dd__off` bit-buffer macro (whose loop index breaks
    `cargo fix`). The lints inherent to a faithful byte-exact translation are behind a
    **documented, individually-reviewed** crate-level allow-list (macro-bound
    `int_plus_one`/`needless_range_loop`; faithful C flow `if_same_then_else`,
    `float_equality_without_abs`, `nonminimal_bool`, `manual_memcpy`; conventions
    `result_unit_err`, `type_complexity`). Test/bench targets carry local allows.
  - [ ] remaining P6 (lower value): full **clippy-pedantic** (`-W clippy::pedantic`) is
    dominated by 364 `cast_possible_truncation` — inherent c2rust C-truncation casts,
    which should be `#![allow]`'d, not rewritten. Per-fn doc coverage: functions carry
    `/// Original C function:` docs and all 22 modules have `//!` docs, but
    `#![warn(missing_docs)]` still flags ~279 public **fields/variants** (each already
    has a `/// C type:` context comment) — pure boilerplate, deferred.

## Working rules

- One module / one concern per commit; parity + tests green before committing.
- Prefer many small verified steps over big rewrites — the gate catches regressions
  but only tells you *that* something broke, so keep blast radius small.
- When a refactor *must* change output (e.g. dropping a C-only failure mode),
  say so in the commit and `--update` the baseline in the same commit.
