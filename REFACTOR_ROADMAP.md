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
  - [ ] modules `mqc` (decode path), `t1`, `tcd`, `pi`, `t2`.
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
- [ ] **P3 — Idiomatic error handling.** Replace `bool`/`Option` "success" returns
  and the `event::EventReporter` + mutex plumbing with `Result<T, DecodeError>`
  and a `log`-style hook. Remove the `NonNull<dyn EventReporter>` / `MutexHandle`.
  - [x] `thread::lock_manager` safe helper encapsulates the mutex-handle deref
    (17 open-coded `unsafe { m.as_ref() }.lock()` sites → 1 audited place).
  - [x] `opj_t1_ht_decode_cblk` takes `p_manager: &mut dyn EventReporter` (was
    `NonNull`); 11 `manager.as_mut().emit()` derefs are now safe `emit()` calls.
  - [ ] apply the same `&mut dyn` / `Result` treatment across j2k/jp2/tcd.
- [ ] **P4 — Replace C-isms.** Procedure/validation function-pointer lists → direct
  typed calls; `CodecStream` → `std::io::{Read,Seek}`-based; drop defensive checks
  that only existed to mirror C control flow.
- [ ] **P5 — Types & public API.** Rename `opj_*`/snake_case-C structs to Rust
  conventions; encapsulate fields; expose a small safe API (`Decoder`, `Image`,
  `Codec`); make the CLI a thin client of it.
- [~] **P6 — Tests, docs, lints.**
  - [x] parity gate promoted to a `tests/parity.rs` integration test; encode
    round-trip harness (`tests/roundtrip.rs`, 9 configs); MCT/uvlc/`read_le_uint32`
    unit tests. All run under `cargo test`.
  - [x] module-level `//!` docs on all 22 core modules.
  - [x] machine-applicable clippy idiom pass (is_multiple_of, RangeInclusive::contains,
    int_plus_one, …) across j2k/pi/dwt/t1/bin, gate-verified.
  - [ ] `#![deny(unsafe_op_in_unsafe_fn)]` (large: wrap every unsafe op in remaining
    `unsafe fn`s in explicit blocks); full clippy-pedantic pass; per-fn doc coverage;
    README.

## Working rules

- One module / one concern per commit; parity + tests green before committing.
- Prefer many small verified steps over big rewrites — the gate catches regressions
  but only tells you *that* something broke, so keep blast radius small.
- When a refactor *must* change output (e.g. dropping a C-only failure mode),
  say so in the commit and `--update` the baseline in the same commit.
