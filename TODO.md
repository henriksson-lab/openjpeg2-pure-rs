# TODO: Complete `libopenjp2` Core Translation

## Objective

Translate every default-core OpenJPEG `libopenjp2` function from `openjpeg/src/lib/openjp2` into Rust, preserving one auditable Rust function per original C function wherever Rust permits it.

Current core scope is the default `OPENJPEG_SRCS` set from `openjpeg/src/lib/openjp2/CMakeLists.txt`.

Excluded from this objective:

- Optional JPIP index-box files.
- Local bench/test/LUT generator files.
- CLI tools under `src/bin`.
- OpenJPIP library, wrappers, tests, and vendored third-party libraries.

## Current Status

- [x] Scaffold created for core source layout under `src/lib/openjp2`.
- [x] `ccc_mapping.toml` exists and is path-pinned.
- [x] Core-only CCC filtering exists at `tools/filter_ccc_core.py`.
- [x] Core order file exists at `openjp2_core_order.csv`.
- [x] Primitive base layer translated:
  - `opj_malloc.rs`
  - `opj_intmath.rs`
  - `opj_clock.rs`
  - `event.rs`
  - `image.rs`
  - `cio.rs`
- [x] Translate all remaining core functions.
  - Current evidence: `openjp2_core_order.csv` has 684 rows, 684 `TRUE`, and 0 `FALSE`.
  - Current evidence: `rg 'todo!("translate OpenJPEG core function")' src/lib/openjp2 | wc -l` reports 0.
  - Current CCC evidence: filtered-core `missing` reports 0 missing, 0 extra, and 2 partial/stub pairs: documented low-LOC intentional translations for disabled-code `tcd_dump` and Rust `opj_cond_create`.
- [ ] Idiomatic refactor cleanup is active:
  - Remove translated C residue during each file pass, not after all type changes.
  - Use the cleaned stream trait shape as the baseline: concrete owned stream types, direct trait methods, no optional callback slots, no throwaway local variables, no pointless `return`, and no `unsafe` for ordinary field access.
  - Review each `bool` return while cleaning; convert error-signaling `false` paths to `Result<(), Error>` where the caller can carry a meaningful error.
  - Keep `unsafe` only where raw pointer dereference, FFI, or explicit ownership reconstruction still requires it.
  - Current cleanup evidence: `rg '\b(opj_.*(destroy|free|deallocate)|destroy_|free_|deallocate_)\b' src/lib/openjp2 src/bin` finds no C-shaped destroy/free/deallocate compatibility APIs. The old translated mutex lock/unlock API and custom mutex `Drop` wrapper are also gone; worker synchronization uses ordinary Rust `Mutex<()>` guards at the shared-update sites.
  - Current thread-pool evidence: workers no longer use boxed `WorkerThread` records, raw pool back-pointers, or `usize` address shuttling into spawned closures. The pool owns `JoinHandle<()>` values directly, workers receive an `Arc` to the shared queue, and the remaining unsafe concurrency contract is isolated to `unsafe impl Send for WorkerThreadJob` while job payloads still contain transitional raw tile/code-block pointers.
  - Do not add new destroy/free wrappers while refactoring. When a translated cleanup path only clears owned storage before final drop, delete that work; keep explicit cleanup only when it resets reusable codec state or releases synchronization resources.
  - Treat remaining C-style teardown code as high-priority refactor debt. Delete explicit destructor calls and final-drop storage walks early; keep `Drop` only for resources with real shutdown behavior, such as worker threads. Before removing a `clear()`/`take()` in decode or encode flow, verify whether it is state transfer or reuse reset rather than teardown.
  - Current procedure-list cleanup evidence: `ProcedureList::clear()` is gone. J2K and JP2 procedure executors now drain their one-shot boxed procedure lists, preserving their original failure semantics without a separate destruction-style cleanup call.
  - Current event evidence: local `NoopEventReporter` fallbacks have been removed from PI, T1, T2, TCD, HT decode, and J2K PPM/PPT merge paths. JP2 and J2K local diagnostics now call `EventReporter::emit` directly, and the `opj_event_msg` compatibility shim has been removed. `rg 'opj_event_msg|EventManager|EventHandler' src/lib/openjp2 src/bin` is clean. `rg 'NoopEventReporter|noop_event_reporter' src/lib/openjp2` now reports only the reporter type definition and the public codec's intentional default boxed reporter.
  - Current event trait evidence: the lower-case `opj_event_mgr` compatibility alias is gone. Event boundaries now use `&mut dyn event::EventReporter` directly, and `rg 'opj_event_mgr' src/lib/openjp2 src/bin` is clean.
  - Current J2K event-boundary evidence: COD/COC/QCD/QCC marker writers, MCT/MCC writer records, SOT writing, SOT value parsing, tile-part correction scanning, TCD creation, and the marker-reader dispatch table now use borrowed event reporters. The focused raw event-manager pointer/cast scan in `src/lib/openjp2` is clean.
  - Current TCD/T2/PI/T1 event-boundary evidence: J2K PPM/PPT merge helpers and J2K-to-TCD tile init/encode/decode wrappers now require borrowed reporters. TCD's own init, tile encode/decode, T1/T2 wrapper, MCT decode, and rate-allocation APIs also require borrowed reporters; `rg 'pub unsafe fn opj_tcd_.*Option<&mut .*EventReporter' src/lib/openjp2/tcd.rs` is clean. T2 packet encode/decode/header/data/skip helpers, PI iterator setup, and T1 decode worker setup now use required borrowed reporters too; `rg 'Option<&mut .*EventReporter|Option<&mut \(dyn event::EventReporter|Some\(&mut \*p_manager\)|Some\(p_manager\)|manager: Option<&mut|Option<NonNull<dyn event::EventReporter' src/lib/openjp2 src/bin` is clean. `PiIterator<'a>` now stores a required reporter handle with its iterator lifetime instead of an optional slot. Queued T1 decode jobs and HT decode state also store required `NonNull<dyn EventReporter>` handles; remaining event lifetime work is the T1 thread-pool payload lifetime bridge.
  - Current TCD byte-buffer boundary evidence: `opj_tcd_encode_tile`, `opj_tcd_decode_tile`, `opj_tcd_t2_encode`, `opj_tcd_t2_decode`, `opj_tcd_rateallocate`, and `opj_tcd_rate_allocate_encode` now take `&mut [u8]` or `&[u8]` buffers at their callable boundary. J2K constructs bounded slices from existing pointer/length pairs before calling into TCD, and the only remaining pointer bridge is the direct call down into the still-transitional T2 packet layer. `rg 'p_dest: \*mut u8|p_src: \*mut u8|p_src_data: \*mut u8|p_dest_data: \*mut u8|p_max_length|p_max_src_size|p_max_dest_size' src/lib/openjp2/tcd.rs src/lib/openjp2/j2k.rs` is clean.
  - Current T2 encode/decode packet boundary evidence: `opj_t2_encode_packets` and `opj_t2_decode_packets` now take `&mut [u8]` / `&[u8]` buffers directly; `opj_t2_encode_packet` receives the remaining output window as `&mut [u8]`; and `opj_t2_decode_packet`, `opj_t2_skip_packet`, `opj_t2_read_packet_header`, and `opj_t2_read_packet_data` receive bounded `&[u8]` source windows instead of raw source pointers plus lengths. TCD rate-allocation probes pass `&mut dest[..maxlen]`, preserving the old per-layer length cap in the slice boundary. Remaining raw byte-buffer T2 work is local cursor/chunk storage inside packet parsing rather than callable `u8` buffer signatures.
  - Current J2K encoder byte-buffer evidence: SOT/SOD writing and tile-part emission now pass `&mut [u8]` through `opj_j2k_write_sot`, `opj_j2k_write_sod`, `opj_j2k_write_first_tile_part`, and `opj_j2k_write_all_tile_parts`. `opj_j2k_post_write_tile` creates one encoded-tile slice and advances with offsets/subslices instead of mutable raw pointer arithmetic. The edited tile-part writers also no longer keep a raw `l_cp` alias for ordinary codec-parameter access. `rg 'p_src_data: \*mut u8|p_src: \*mut u8|p_dest_data: \*mut u8|p_dest: \*mut u8|p_data: \*mut u8|p_data: \*const u8' src/lib/openjp2 src/bin` is clean.
  - Current J2K marker-reader evidence: `opj_j2k_merge_ppm` and `opj_j2k_merge_ppt` now take `&mut opj_cp` / `&mut opj_tcp` directly. The J2K marker-reader dispatch table now passes `&mut opj_j2k` and a bounded `&mut [u8]` marker payload instead of a raw data pointer plus length, and marker readers now consume that payload slice directly without rebuilding it through `p_header_data.as_mut_ptr()`/`from_raw_parts`. SIZ/COD/COC/POC/RGN/SOT/MCT/MCC/MCO now avoid local whole-codec raw casts at the marker-reader boundary; remaining raw access is concentrated in lower helper calls and transitional component/tile/transform array views.
  - Current shared marker-helper evidence: COD/COC and QCD/QCC size, compare, read, write, and copy helper boundaries now take borrowed codec state. The shared helper cluster now reads/writes tile-component parameters, precincts, and quantization steps through the owned `tccps_storage`, `prcw_storage`, `prch_storage`, and `stepsizes_storage` vectors. Remaining raw access in J2K is concentrated in callers outside this helper cluster and transform/index/tile views still backed by transitional C-shaped fields.
  - Current stream evidence: the concrete C-shaped `Stream` wrapper, `StreamBackend`, unconfigured stream status, callback slots, `opj_stream_create*` factory functions, and OpenJPEG `*_from_file` callback stubs have been removed. `MemoryInputStream`, `MemoryOutputStream`, `FileInputStream`, and `FileOutputStream` now implement `CodecStream` directly, and the CLI constructs a boxed trait object instead of a concrete translated stream.
  - Current stream wrapper evidence: the compatibility `opj_stream_tell`, `opj_stream_get_number_byte_left`, and `opj_stream_has_seek` forwarding functions have been removed. J2K/JP2 now call `CodecStream::tell`, `remaining`, and `has_seek` directly; `rg 'opj_stream_(tell|get_number_byte_left|has_seek)\\(' src/lib/openjp2 src/bin` is clean.
  - Current JP2 box-header evidence: `opj_jp2_read_boxhdr` and `opj_jp2_read_boxhdr_char` now return `Option<BoxHeaderRead>` carrying the parsed `opj_jp2_box` and consumed header byte count together. The JP2 header loops consume that value directly, and the in-memory JP2H parser passes a bounded byte slice instead of reconstructing a raw pointer from `p_header_data.as_ptr().add(offset)`. `rg 'p_number_bytes_read|&mut l_box_size|&mut l_nb_bytes_read|p_header_data\\.as_ptr\\(\\)\\.add\\(offset\\) as \\*mut u8' src/lib/openjp2/jp2.rs` is clean.
  - Current teardown audit evidence: `rg '\b(opj_.*(destroy|free|deallocate)|destroy_|free_|deallocate_|Drop for|impl Drop)\b' src/lib/openjp2 src/bin` now finds only `Drop for RustThreadPool`, which performs real worker shutdown. The remaining inspected `clear()`/`take()` sites are state reset, ownership transfer, or active decode/encode buffer release points rather than final-drop destructor code.
  - Current ownership-transfer cleanup evidence: JP2 ICC profile handoff now moves the owned profile buffer into the decoded image with `core::mem::take()` instead of cloning and clearing the source. CIELab ICC buffer construction now builds a fresh owned vector and assigns it, avoiding a clear-before-refill pattern. Image-header copy also replaces absent ICC storage with an empty owned vector instead of clearing old storage as a destructor-shaped side effect.
  - Current top-level J2K boundary evidence: OpenJPEG and JP2 no longer cast owned J2K payload boxes to raw pointers for forwarded operations. Header read, decode, decode-tile, get-tile, start-compress, encode, end-compress, write-tile, encoder setup, decoded-component selection, decode-area selection, decoded-resolution factor, and encoder extra-options now take `&mut opj_j2k` at their callable boundary; remaining raw aliases in the function bodies are transitional local bridges to older array/procedure/tile internals.
  - Current tile-header boundary evidence: `opj_j2k_read_tile_header` now returns `Result<openjpeg::TileHeader, ()>` directly instead of filling nullable C output slots for tile index, data size, tile bounds, component count, and continue flag. Internal decode loops consume the returned value directly, public JP2/OpenJPEG forwarding calls request decoded data size through the same original-named function, and the temporary `opj_j2k_read_tile_header_info` helper was removed. `rg 'opj_j2k_read_tile_header_info|p_tile_index: \*mut|p_data_size: \*mut|p_tile_x0: \*mut|p_go_on: \*mut' src/lib/openjp2/j2k.rs src/lib/openjp2/jp2.rs src/lib/openjp2/openjpeg.rs` is clean.
  - Current J2K dump evidence: `j2k_dump_image_header` now reads the borrowed image directly and iterates `comps_storage`; `j2k_dump_image_comp_header` now takes `&opj_image_comp` instead of a raw component pointer. `rg 'j2k_dump_image_comp_header\\(|comp_header: \\*mut|let img_header = img_header as \\*const' src/lib/openjp2/j2k.rs` reports only the reference-based call/definition.
  - Current J2K tile-dimension evidence: `opj_get_tile_dimensions` now returns a `TileDimensions` value instead of filling eight `*mut u32` output slots, and it takes borrowed tile/image component metadata. `opj_j2k_get_tile_data` consumes that value directly; `rg 'l_size_comp: \*mut u32|l_width: \*mut u32|l_tile_offset: \*mut u32|&mut l_size_comp|&mut l_tile_offset' src/lib/openjp2/j2k.rs` is clean.
  - Current J2K alias evidence: `rg 'let p_j2k = p_j2k as \*mut opj_j2k|p_j2k:\s*\*mut opj_j2k' src/lib/openjp2/j2k.rs` is clean. Decode-one-tile, decode-all-tiles, main-header read procedure, tile-header parsing, and encoder setup now pass codec state as `&mut opj_j2k` through their main call path.
  - Current encoder-profile helper evidence: cinema and IMF profile setup/compliance helpers now accept borrowed encoder parameters and image references instead of raw parameter/image aliases. `opj_j2k_setup_encoder` no longer casts into these helpers.
  - Current J2K/PI tile-part-count evidence: `opj_j2k_calculate_tp` no longer casts its image, coding-parameter, or output-count references to raw locals; `pi::opj_pi_update_encoding_parameters` now accepts borrowed image/coding-parameter state at its callable boundary. J2K cinema/IMF profile checks and encoder setup now use `opj_image.comps_storage` slices for component inspection instead of raw image-component cursors.
  - Current J2K MCT TCP-boundary evidence: `opj_j2k_add_mct` and `opj_j2k_setup_mct_encoding` now take `&mut opj_tcp` instead of raw `*mut opj_tcp`. Their single callers pass a borrowed tile-coding-parameter record, and `rg 'p_tcp: \*mut opj_tcp|\(\*p_tcp\)|p_tcp\.is_null\(\)' src/lib/openjp2/j2k.rs` is clean.
  - Current PI packet-count evidence: `pi::opj_get_encoding_packet_count` now takes borrowed image and coding-parameter state; J2K PLT packet reservation no longer creates a raw CP alias for this calculation. `opj_j2k_setup_mct_encoding` and `opj_j2k_add_mct` also use direct image references for component counts instead of local raw image aliases.
  - Current PI iterator evidence: `pi::opj_pi_create` now takes borrowed image and coding-parameter state. Decode/encode iterator setup still bridges from raw T2 state at their outer boundaries, but the shared iterator allocator no longer receives nullable image/CP pointers.
  - Current PI encoding-parameter evidence: `pi::opj_get_encoding_parameters` and `pi::opj_get_all_encoding_parameters` now take borrowed image and coding-parameter state. The all-parameter helper now iterates image components through `opj_image.comps_storage` instead of a local raw component cursor; remaining raw access in that helper is limited to transitional tile-component and out-parameter tables.
  - Current PI output-parameter evidence: `pi::opj_get_encoding_parameters` and `pi::opj_get_all_encoding_parameters` now return an `EncodingParameters` value instead of filling eight `*mut u32` scalar slots. The optional per-component resolution table is passed as `Option<&mut [&mut [u32]]>` rather than `*mut *mut u32`; decode/encode PI setup builds that table with mutable chunks over the existing temporary buffer. `rg '\*mut u32|\*mut \*mut u32|ptr::null_mut::<u32>' src/lib/openjp2/pi.rs` is clean.
  - Current T2/PI setup evidence: `pi::opj_pi_create_decode` now takes `&opj_image`/`&opj_cp`, and `pi::opj_pi_initialise_encode` now takes `&opj_image`/`&mut opj_cp`. T2 still owns these through transitional `NonNull` fields, but the PI setup boundary now expresses non-null image/CP requirements in Rust types.
  - Current T2 state evidence: `t2::T2` now carries lifetime-bound `&mut opj_image` and `&mut opj_cp` references instead of `NonNull` fields. `rg 'NonNull|as_ptr\\(\\)' src/lib/openjp2/t2.rs` is clean; remaining raw bridges in T2 are local cursors for older packet/tile tables.
  - Current PI encode-helper evidence: `pi::opj_pi_update_encode_poc_and_final`, `pi::opj_pi_update_encode_not_poc`, and `pi::opj_pi_create_encode` now take `&mut opj_cp`; `pi::opj_pi_check_next_level` now takes `&opj_cp`. T2 no longer passes a raw CP pointer into PI encode setup, though these helpers still use local raw cursors over transitional TCP/POC storage.
  - Current CodecPayload/tile-data evidence: the top-level `opj_write_tile` API takes `&[u8]`, and J2K/JP2 write-tile boundaries now pass that slice through without reconstructing pointer/length pairs. J2K/JP2 decode-tile boundaries now model the previously nullable output tile buffer as `Option<&mut [u8]>`, with internal decode-into-owned-image paths passing `None` and public `opj_decode_tile_data` passing `Some(p_data)`.
  - Current encoder-option evidence: `opj_encoder_set_extra_options`, `opj_jp2_encoder_set_extra_options`, and `opj_j2k_encoder_set_extra_options` now take `&[&CStr]` instead of a nullable, null-terminated `*const *const i8` array. Empty slices represent no options, and option parsing still operates on exact C-string bytes.
  - Current safe-wrapper MCT evidence: `openjpeg::opj_set_mct` now packs matrix and DC-shift typed slices with `to_ne_bytes()` loops instead of constructing raw byte slices with `from_raw_parts`; `rg 'from_raw_parts|NonNull<\\*const i8>|p_options: \\*const \\*const i8|options\\.as_ptr\\(\\)' src/lib/openjp2/openjpeg.rs` is clean.
  - Current BIO evidence: `opj_bio_write` and `opj_bio_read` now move bit chunks across the shift register while borrowing the backing buffer once, avoiding the old per-bit `opj_bio_putbit`/`opj_bio_getbit` dispatch and repeated buffer matching. Focused unit tests cover cross-byte chunking and `0xff` byte-stuffing round trips.
  - Current type-doc evidence: all `struct` and `enum` declarations in `src/lib/openjp2/*.rs`, including private zero-sized procedure marker types, now have doc comments according to the local audit that skips blank lines and attributes before each declaration.
  - Current utility evidence: `rg 'getenv|opj_clock|opj_intmath' src/lib/openjp2 src/bin Cargo.toml` is clean except for `std::env` imports/usages in CLI/bench code and portable `std::env::var(_os)` reads in J2K. The compatibility `opj_clock.rs` and `opj_intmath.rs` modules have been removed from `mod.rs`.
  - Current cleanup evidence: redundant per-marker storage clears in `opj_j2k_merge_ppm` and `opj_j2k_merge_ppt` were removed. The owning vectors are replaced or cleared immediately after the merged packet-header buffer is built, so Rust ownership releases the marker payload storage without a manual free-shaped loop.

## Translation Rules

- Translate bottom up using CCC call graph order.
- Preserve one Rust function per original C function.
- Do not add helper functions; helper functions are bugs unless explicitly recorded here before implementation.
- Keep generated duplicate-symbol suffixes mapped in `ccc_mapping.toml`.
- Keep original control flow recognizable for audit.
- Prefer exact integer widths and explicit overflow behavior.
- Merge original `.c` and `.h` basenames into the corresponding Rust module.
- Update `openjp2_core_order.csv` from `FALSE` to `TRUE` as functions are translated.
- Update this file after every completed slice.
- Record every intentional deviation before or during implementation.

## CCC Workflow

- [ ] Regenerate core reports before each major batch:
  - `ccc-rs analyze openjpeg/src/lib/openjp2 -l c --recurse -o /tmp/openjp2-core-full-c.json`
  - `tools/filter_ccc_core.py /tmp/openjp2-core-full-c.json /tmp/openjp2-core-c.json`
  - `ccc-rs analyze src/lib/openjp2 -l rust --recurse -o /tmp/openjp2-core-rust.json`
- [ ] Use `ccc-rs order` / `openjp2_core_order.csv` to choose the next bottom-up functions.
- [ ] Use `ccc-rs compare`, `missing`, `constants-diff`, and `call-graph-diff` after each completed module or batch.
- [ ] Completion requires:
  - `rg 'todo!("translate OpenJPEG core function")' src/lib/openjp2` returns no matches.
  - All 684 rows in `openjp2_core_order.csv` are `TRUE`, except documented analyzer misses.
  - CCC `missing` reports `Missing in Rust (0)` and `Extra in Rust (0)` against the filtered core report.
  - `cargo fmt --check` passes.
  - `cargo check` passes.

## Parallel Work Plan

Use parallel workers only on disjoint Rust files. Workers must not edit shared files such as `TODO.md`, `ccc_mapping.toml`, or `openjp2_core_order.csv`; the coordinator updates those after review.

### Wave 1: Low-Level Independent Modules

- [x] `function_list.rs` from `function_list.c/h` - 6 functions translated.
- [x] `tgt.rs` from `tgt.c/h` - 7 functions translated.
- [x] `sparse_array.rs` from `sparse_array.c/h` - 6 functions translated.
- [x] `bio.rs` from `bio.c/h` - 13 functions translated.
- [x] `mqc.rs` / `mqc_inl.h` from `mqc.c/h` - 26 functions translated.
- [x] `invert.rs` from `invert.c/h` - 4 functions translated.
- [x] `opj_includes.rs` from `opj_includes.h` - 1 function translated.

### Wave 2: Transform And Coding Primitives

- [x] `mct.rs` from `mct.c/h` - 13 functions translated.
- [x] `dwt.rs` from `dwt.c/h` - 65 functions translated.
- [x] `t1.rs` from `t1.c/h` - 44 functions translated; no scaffold functions remain.
- [x] `ht_dec.rs` from `ht_dec.c` - 23 functions translated.
- [x] `t2.rs` from `t2.c/h` - 16 functions translated.

### Wave 3: Tile, Packet, Progression, And Thread Infrastructure

- [x] `pi.rs` from `pi.c/h` - 20 functions translated.
- [x] `tcd.rs` from `tcd.c/h` - 41 functions translated, including disabled-code `tcd_dump` as a documented no-op.
- [x] `thread.rs` from `thread.c/h` - 44 functions translated.

### Wave 4: Public API And Container/Codestream Layers

- [x] `openjpeg.rs` from `openjpeg.c/h` - 37 functions translated.
- [x] `jp2.rs` from `jp2.c/h` - 66 functions translated.
- [x] `j2k.rs` from `j2k.c/h` - 174 functions translated; no scaffold functions remain.

### Wave 5: Remaining J2K Parallel Clusters

These clusters are dependency-aware but not linear. Run workers on disjoint local regions of `j2k.rs` only if their edits do not overlap, then let the coordinator update shared tracking files.

- [x] Marker read/write core:
  - [x] `opj_j2k_read_siz`
  - [x] `opj_j2k_read_sot`
  - [x] `opj_j2k_write_sod`
  - [x] `opj_j2k_read_sod`
- [x] Encoder setup and MCT configuration:
  - [x] `opj_j2k_setup_mct_encoding`
  - [x] `opj_j2k_setup_encoder`
- [x] Header/tile-header decode orchestration:
  - [x] `opj_j2k_read_header`
  - [x] `opj_j2k_read_header_procedure`
  - [x] `opj_j2k_copy_default_tcp_and_create_tcd`
  - [x] `opj_j2k_read_tile_header`
- [x] Diagnostics/dump functions:
  - `opj_j2k_dump_tile_info`
  - `opj_j2k_dump_MH_index`
  - `opj_j2k_dump_MH_info`
  - `j2k_dump_image_comp_header`
  - `j2k_dump_image_header`
  - `j2k_dump`
- [x] Tile decode execution:
  - [x] `opj_j2k_decode_tiles`
  - [x] `opj_j2k_decode_one_tile`
- [x] Tile encode execution:
  - [x] `opj_j2k_write_first_tile_part`
  - [x] `opj_j2k_write_all_tile_parts`
  - [x] `opj_j2k_post_write_tile`
  - [x] `opj_j2k_encode`
  - [x] `opj_j2k_start_compress`
  - [x] `opj_j2k_write_tile`

## Testing Plan

- [ ] Add focused unit tests for primitive modules as they are translated.
- [ ] Add C-vs-Rust behavioral tests where pure Rust can be compared directly.
- [ ] Use real-world JPEG 2000 fixtures for decode/encode conformance once enough codec layers are translated.
- [ ] Track fixture provenance and license notes.

## Intentional Deviations

- `opj_clock`: implemented with Rust `std::time::SystemTime` wall-clock seconds rather than Unix `getrusage` process CPU time / Windows performance counter. Timing is diagnostic and not part of codec bitstream output.
- Historical `opj_malloc` family note: the active worktree no longer has an `opj_malloc` compatibility module or live `opj_malloc`/`opj_free` call sites; future allocation cleanup should keep using ordinary Rust-owned storage where possible.
- `opj_event_msg`: C accepts variadic formatting arguments and formats with `vsnprintf`; the Rust scaffold function cannot faithfully model C varargs as a normal Rust function, so it dispatches the provided message pointer directly to the selected callback.
- `image.rs`: image component buffers call `opj_aligned_malloc/free` directly because the upstream `opj_image_data_alloc/free` wrappers in `openjpeg.rs` are still untranslated scaffold stubs.
- `cio.rs`: callback fields use typed `Option<unsafe fn(...)>` values instead of raw C function pointers. This preserves null/non-null callback behavior while making stream dispatch type-check in Rust.
- `openjpeg.rs`: `opj_get_cstr_info` and `opj_get_cstr_index` are implemented even though the current filtered CCC C report misses them; they are ignored on the Rust side in `ccc_mapping.toml` for the same analyzer-parity reason.
- Rust `Default::default` impl bodies are ignored in `ccc_mapping.toml` because they are Rust trait methods introduced to preserve C zero-initialization patterns, not original OpenJPEG functions.
- `opj_includes.rs`: `opj_lrintf` uses Rust `f32::round()` cast to `isize`, matching OpenJPEG's fallback round-away-from-zero behavior, not platform floating-environment `lrintf` details.
- `mct.rs`: the analyzer-visible duplicate SSE/non-SSE `opj_mct_encode` and `opj_mct_decode` mappings are both implemented as scalar Rust loops. This preserves the observable component transform behavior while avoiding target-specific SIMD branches in the pure Rust translation.
- `mqc.rs`: C self-referential MQC state pointers are represented as indices into a static Rust state table. This avoids unsafe static self-pointers while preserving the same state transition graph. `opj_mqc_decode` is implemented from `mqc_inl.h` macro/inline behavior for T1 use, but is ignored in `ccc_mapping.toml` because the filtered C analyzer report does not expose it as a standalone C function.
- `ht_dec.rs`: local stream/helper signatures were tightened from scaffold placeholders to concrete local pointer/primitive types. `population_count`, `count_leading_zeros`, and `rev_read_mrp` now use direct OpenJPEG fallback logic instead of Rust intrinsic/thin-wrapper shortcuts. `opj_t1_ht_decode_cblk` is translated mechanically with C-style temporaries and the local HT VLC tables. `cargo check` currently emits many unused-assignment warnings from this direct translation, but no HT scaffold marker remains.
- `thread.rs`: pthread/Windows primitives are represented with Rust `Mutex`, `Condvar`, and `JoinHandle` behind opaque handles. The thread pool uses a shared mutex/condition-variable queue instead of OpenJPEG's manual linked waiter list and per-worker signaling; callback addresses are cast back to Rust function pointers when invoked.
- `thread.rs`: CCC flags `opj_cond_create` as low-LOC because Rust `Condvar::new()` and `Mutex` ownership replace the C platform branches, allocation boilerplate, and waiter-list setup while preserving the condition-variable abstraction used by translated callers.
- `dwt.rs`: SIMD/preprocessor variants use scalar Rust equivalents, with `PARALLEL_COLS_53` fixed to the scalar/SSE-width behavior used in the current pure Rust implementation. SSE/NEON-named v8 decode helpers are kept as separate Rust functions for audit; `opj_v8dwt_decode_step1_neon` now expands the original float-pointer loop directly, while the remaining SIMD variants use scalar Rust arithmetic rather than target-specific SIMD intrinsics.
- `pi.rs`: exported PI entry points keep the scaffold-compatible `OpjStubField` calling convention where existing callers use it, with casts localized inside `pi.rs`. Several J2K fields remain represented as pointer-sized scaffold fields, so PI code casts those fields where the C code uses arrays/pointers.
- `pi.rs`: `opj_pi_create_decode`, `opj_pi_create_encode`, and `opj_pi_next_pcrl` are translated with the upstream decode/include sizing and tile-part progression state logic; earlier CCC partial flags for these functions are resolved.
- `t1.rs`: NMSE values and zero-coding context selection are computed inline using the original `t1_generate_luts.c` formulas instead of pasting generated LUT arrays. MQC significance, refinement, and cleanup decode pass bodies are translated against the Rust MQC state-table representation; the C macro-specialized paths are represented as the original Rust functions calling the corresponding translated step functions, with cleanup aggregation logic inlined in each original wrapper. `opj_t1_decode_cblk` is translated for the serial MQ/raw pass loop and stores the current orientation in the existing MQC LUT pointer field as a small integer because the generated zero-coding LUT table is computed inline. `opj_t1_encode_cblk`, `opj_t1_cblk_encode_processor`, and `opj_t1_encode_cblks` are translated for the serial MQ/raw pass loop, encode-tile sample staging, pass termination/rate correction, thread-pool job submission, and cumulative distortion accounting. The T1 encode path now carries `mct_norms` as the original `const OPJ_FLOAT64 *` pointer instead of the scaffold's lossy `f64` placeholder. `opj_t1_clbl_decode_processor` and `opj_t1_decode_cblks` are translated for decode job scheduling, optional HT block decode dispatch, code-block buffer ownership, ROI shift handling, dequantization, partial decode buffer copies, and thread-pool submission. The reversible full-tile decode path follows the upstream scalar fallback division behavior.
- `t1.rs`: `opj_t1_enc_is_term_pass` is translated with a concrete `*mut tcd::opj_tcd_cblk_enc` argument.
- `t2.rs`: local constants stand in for C macros/enums used by `t2.c`. Event messages use static strings because `opj_event_msg` does not support C varargs formatting.
- `tcd.rs`: public boundaries mostly keep scaffold-compatible `OpjStubField` fields, with typed casts localized inside the module. The J2K coding-parameter union is represented as a Rust struct containing decoder and encoder views, which lets TCD read encoder/decoder options directly. Tile-data decode/update signatures use pointer-width `OpjStubField` arguments where the scaffold had truncated byte-pointer placeholders.
- `tcd.rs`: tile-component allocation uses `opj_aligned_malloc/free` directly where this module owns the data lifetime. Larger encode/decode pipeline entry points remain scaffolded until the J2K unions and DWT/T1/T2 processing chain are fully represented.
- `tcd.rs`: encode/decode stage wrappers, rate allocation, and tile initialization are now translated as pipeline orchestration around the currently available T1/T2/DWT/MCT functions. `tcd_dump` is a no-op because the upstream code is disabled under `#ifdef TODO_MSD` and references obsolete `opj_tcd_image_t` fields not present in the current v2-style structs.
- `openjpeg.rs`: file callback functions are typed but cannot faithfully operate on C `FILE*` without a Rust file-stream abstraction and the missing file-stream creator functions, so those callbacks currently preserve C-style failure/no-op behavior.
- `openjpeg.rs`: public codec wrappers dispatch through local C-layout codec structs, but full JP2/J2K behavior remains blocked by lower-layer scaffolded functions and the shared codec representation.
- `jp2.rs`: exact `jp2->j2k->m_cp.allow_different_bit_depth_sign` and decoder-union checks are blocked by `j2k.rs` still storing nested J2K fields as `OpjStubField`. Decode/encode and tile wrappers forward into `j2k.rs`, whose implementations are still scaffolded.
- `jp2.rs`: diagnostics use static event messages because `opj_event_msg` cannot model C varargs formatting. Palette component buffers use `opj_malloc/free` directly where the image-data wrappers are not yet typed for the local JP2 data flow. Procedure lists now use typed `ProcedureList<opj_jp2>` storage and predicate callbacks.
- `j2k.rs`: the translated MCT byte conversion helpers call the explicit big-endian `cio` helpers that represent OpenJPEG's `opj_read_bytes` / `opj_write_bytes` macros in this scaffold. `opj_j2k_check_poc_val`, tile-part count calculation, full tile-part-count sweep, empty CAP/CPF readers, SOC/SIZ/COM marker writing and SOC/COM marker reading, SPCod/SPCoc and SQcd/SQcc size/compare/read/write/copy helpers, COD/COC, QCD/QCC, POC, CRG, TLM, SIZ, SOT/SOD field write/read helpers, SOT marker parsing and tile-part index setup, tile-header decode orchestration, one-tile decode orchestration, all-tile decode orchestration, tile-part-count correction scanner, TLM tile-part index builder, PLM, PLT read/write-in-memory, PPM, PPT, RGN, MCT/MCC/MCO/CBD marker read/write helpers, custom MCT encoding setup, default TCP materialization for tile decoding, main-header decode orchestration, unknown-marker scanning, marker-handler lookup, all-COC/all-QCC/region and MCT-data-group header wrappers, and EOC marker wrappers, progression-order string conversion, 4K POC initialization, IMF max decomposition-level policy helper, cinema compliance checker, cinema parameter setup, IMF parameter setup, IMF compliance checker, encoder rate update and tile-buffer allocation, decoder setup/strict-mode setters, J2K procedure-list setup/validation helpers, procedure-list execution dispatcher, decoder procedure setup helpers, decoded-resolution setter, decoded-component selector, decode-area setter, image-dimension updater, tile decode dispatch, top-level decode wrapper, tile-specific decode wrapper, decoded tile-to-output image data transfer, decoded codec-to-output image buffer ownership transfer, tile-data dimension and sample-copy helpers, tile pre-write setup, encoder header/end procedure setup, thread-count helpers, decompression end no-op, end-compress wrapper, EPC codestream-size update, tile-part stride helpers, codestream-index allocation/destruction, top-level J2K compression/decompression creation and destruction, TLM update rewriting, encoder-end cleanup, header-memory cleanup, TCP/CP cleanup, tile element codestream-index allocation, tile-coder creation, tile-part writer and SOD reader orchestration, top-level encode and tile-write wrappers, marker-index appenders, codestream info/index copy helpers, used-component decode completion check, offset comparator, and encoder extra-options parser are translated without reshaping all of the still-untyped J2K encoder/decoder unions. The JP2/J2K tile-header bridge now uses pointer-shaped output parameters to match the original C write-through contract. The decoder marker-handler table uses a small raw function-pointer wrapper to preserve the original C table while pending marker-reader stubs still have scaffold argument types. `opj_tcp` now uses typed inline arrays for `rates`, `distoratio`, and `pocs` instead of scaffold placeholders. `j2k_get_cstr_info` preserves the upstream `memcpy(..., numresolutions)` byte count for `prcw`/`prch`. `opj_j2k_read_eoc` is a no-op because the upstream function body is disabled under `#if 0`. J2K diagnostics that pass formatted component numbers, option strings, or region values in C currently use static event messages because `opj_event_msg` has no Rust varargs equivalent.
- Historical `j2k.rs` dump/diagnostic note: `getenv` has been replaced by `std::env::var_os`; remaining C `fprintf`/`stdout` use is tied to the upstream `FILE*` dump API shape.
- `cio.rs` / `openjpeg.rs`: C `opj_stream_private`, stream setter/factory functions, and OpenJPEG `*_from_file` callback helpers were removed during the idiomatic stream refactor. Their replacement is the `CodecStream` trait plus owned memory/file stream types, so there is no Rust counterpart for user-data callbacks or explicit close hooks.
- `j2k.rs`: `opj_j2k.m_specific_param` and `opj_cp.m_specific_param` are represented as Rust structs containing decoder and encoder views instead of C unions.
- `j2k.rs`: `opj_j2k_need_nb_tile_parts_correction` now uses a concrete `*mut i32` out-parameter for `p_correction_needed`; the scaffold placeholder `i32` could not model the original C write-through contract.
- `j2k.rs`: `opj_j2k_decode_tiles` sorts planned TLM tile-part offsets with Rust slice sorting over the original offset buffer while calling the translated `compare_off_t` comparator for ordering.
- `j2k.rs`: `opj_tccp` stores original fixed arrays as pointer fields in this scaffold, so encoder setup allocates `stepsizes`, `prcw`, and `prch` arrays for each tile component before filling them.
- `j2k.rs`: `opj_j2k_setup_encoder` creates the default codestream comment as `Created by OpenJPEG version 2.5.4` because `opj_version()` is not a translated Rust API in this core scaffold; the version matches the source tree's `openjpeg/CMakeLists.txt`.
