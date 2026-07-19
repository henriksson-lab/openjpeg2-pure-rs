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
  - [~] `dwt`: 9/7 lifting steps converted to `&mut [f32]`/`&mut [V8]` + offsets
    (encode 1D + v8, decode v8; 10 unsafe fns removed, dead SIMD stubs dropped).
    Reusable pattern: "two offset pointers into one array" → "one slice + usize
    offsets", index arithmetic preserves in-place bit-exact semantics. Also made
    `segment_grow`/`get_band_coordinates`/`deinterleave_h` safe and deleted the
    dead scalar `DwtLocal` path (`interleave_h/_v`, `decode_1/_1_`), which removed
    the risky reversible-5/3 lifting with its edge-case out-of-bounds reads.
  - [ ] modules `dwt` (remaining: row/tmp 2-D passes), `mqc` (decode path), `t1`,
    `tcd`, `pi`, `t2`. Recurring blocker:
    c2rust `#[derive(Copy)]` structs hold `*mut T` + a `Vec` storage sibling; making a
    field a real reference/slice breaks `Copy` and threads a lifetime through every
    accessor. Convert one struct at a time, gate-verified.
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
- [ ] **P6 — Tests, docs, lints.** Promote `parity_check.sh` fixtures to a
  `tests/` integration harness driving the public API; unit tests per module;
  doc comments; `#![deny(unsafe_op_in_unsafe_fn)]`, clippy pedantic pass; README.

## Working rules

- One module / one concern per commit; parity + tests green before committing.
- Prefer many small verified steps over big rewrites — the gate catches regressions
  but only tells you *that* something broke, so keep blast radius small.
- When a refactor *must* change output (e.g. dropping a C-only failure mode),
  say so in the commit and `--update` the baseline in the same commit.
