# Idiomatic Rust Refactor Plan

## Objective

Move the translated OpenJPEG core from C-shaped Rust toward idiomatic Rust while preserving codec behavior. The next refactor pass should prefer Rust ownership, traits, slices, enums, `Result`, and standard-library operations over translated pointer/callback/setter patterns.

## Required Fixes From Current Review

1. Optimize BIO bit I/O.
   - `opj_bio_write` and `opj_bio_read` currently emit/consume one bit at a time.
   - Replace repeated single-bit loops with chunked bit-buffer operations that preserve packet-header byte-stuffing behavior.
   - Add focused tests against known bit sequences and existing T2 packet-header paths.

2. Add docstrings to all structs.
   - Every public and crate-visible struct in `src/lib/openjp2` should explain what it represents in codec terms.
   - For transitional structs, document whether fields are owned Rust storage, raw compatibility views, or temporary audit scaffolding.
   - Treat missing docstrings as an audit failure once the first pass is complete.

3. Replace `Stream` with a trait-based design.
   - Introduce a stream trait with read/write/skip/seek/tell/remaining behavior.
   - Avoid optional function slots and setter functions. Default no-op/error methods can live on the trait where appropriate; concrete stream types should be statically dispatched where possible.
   - Implement memory/file stream types as Rust owners instead of C user-data callbacks.
   - Remove `opj_stream_set_*` functions after callers move to the trait.

4. Replace `EventManager` with a trait.
   - Use one callback method that receives `EventKind` and message text.
   - Remove per-kind setter methods and separate stored callbacks.
   - Provide a no-op reporter and a stderr reporter for CLI/tests.

5. Replace `Procedure<C>` function-pointer lists with a trait.
   - Model procedures as typed operations over codec context plus stream/events.
   - Preserve stop-on-first-failure semantics for J2K and run-all/accumulate semantics for JP2.
   - Remove raw `unsafe fn(*mut C, *mut Stream, *mut EventManager) -> bool` from `function_list.rs`.

6. Replace `getenv` FFI.
   - Remove `unsafe extern "C" { fn getenv(...) }`.
   - Use `std::env::var_os` or `std::env::var` at the J2K dump/debug decision points.
   - Keep behavior portable across Unix/Windows.

7. Rework `CodecPayload`.
   - Replace raw codec payload pointers with owned `Box` variants where ownership is clear.
   - If API layering needs borrowed payloads, use explicit lifetimes rather than raw pointers.
   - Keep the removed `opj_destroy_codec`/J2K/JP2/TCD destroy wrappers out of the API; owned payloads should clean up through ordinary Rust ownership.

8. Replace `opj_clock`.
   - Use `std::time::Instant` for elapsed timing and `SystemTime` only when wall-clock timestamps are genuinely needed.
   - Remove or de-emphasize the C-style `opj_clock()` shim.

9. Replace trivial `opj_intmath` wrapper usage.
   - Directly use `min`, `max`, `clamp`, `abs`, `saturating_add`, `saturating_sub`, and standard bit operations in touched modules.
   - Keep named helpers only when they encode JPEG 2000-specific rounding or overflow semantics not directly expressed by std methods.

10. Continue broad idiomatic cleanup.
    - Replace nullable raw pointers with references or `Option`.
    - Replace output pointer parameters with return values.
    - Convert error-signaling `bool` returns to `Result`.
    - Remove C-style early returns and one-use temporary aliases in touched code.
    - Keep `unsafe` only for raw dereference, FFI, or ownership reconstruction that is still justified.

## Suggested Order

### Current Refactor Frontier

- The tree compiles again after the first structural pass; `cargo check` passes.
- `event.rs` now exposes `EventReporter` rather than `EventManager`/`EventHandler` setter storage.
- `openjpeg.rs` now stores `Box<dyn EventReporter>` as `m_event_reporter`; the per-kind public event setter functions are removed from the wrapper, and the unused no-op default-handler setter is gone.
- `src/bin/openjp2.rs` constructs a `CallbackEventReporter` directly instead of using removed per-kind event setter methods.
- `function_list.rs` now stores boxed `Procedure<C>` trait objects and `ProcedureList::add()` accepts concrete procedure operations rather than raw translated function pointers.
- `cio.rs` now defines `CodecStream` and implements it directly for owned `MemoryInputStream`, `MemoryOutputStream`, `FileInputStream`, and `FileOutputStream` types rather than a configurable C-shaped `Stream` wrapper.
- `CodecStream` now carries the canonical read/write/flush/skip/seek/tell/remaining/has-seek operation surface with event reporting on fallible operations. The remaining `opj_stream_*` functions are only generic query wrappers for translated call sites that still keep original names.
- Registered JP2 procedure bodies that only need stream operations now accept `&mut dyn cio::CodecStream` instead of concrete `&mut cio::Stream`: JP/FTYP/JP2H/JP2C writers, JP2 default validation, JP2 header reading, JP2 box-header reading, and JP/IPTR skip procedures.
- `Procedure::run`, `opj_j2k_exec`, and `opj_jp2_exec` now accept `&mut dyn cio::CodecStream`; procedure execution is no longer tied to the concrete buffered `Stream` type. The registered J2K read/decode procedures and their immediate stream helpers were migrated to `CodecStream` as part of this break, including main-header reading, tile-header reading, SOD reading, tile decoding, all-tile decode, one-tile decode, unknown-marker scanning, and tile-part correction checks.
- A substantial registered J2K encoder procedure cluster also accepts `&mut dyn cio::CodecStream`: build/validation/info/TCD setup procedures, EOC/EPC/updated-TLM/end-encoding, main marker writers, COC/QCC/RGN helper writers, CBD/MCT/MCC/MCO helper writers, and rate/update/end-header helpers. Remaining concrete `Stream` users are now mostly public/top-level codec APIs and non-procedure raw writer islands.
- Decompression-facing OpenJPEG/J2K/JP2 entry points now accept `&mut dyn cio::CodecStream` for header read, image decode, tile-header read, tile decode, decoded-tile retrieval, and end-decompress. The CLI passes `stream.as_mut()` through those trait boundaries.
- Compression-facing OpenJPEG/J2K/JP2 entry points now also accept `&mut dyn cio::CodecStream` for start-compress, encode, write-tile, and end-compress. JP2 JPIP writer islands were trait-converted as well, so `j2k.rs`, `jp2.rs`, and `openjpeg.rs` no longer expose concrete `cio::Stream` parameters or raw stream pointers.
- Compression-facing J2K/JP2 internals now take borrowed `&mut dyn event::EventReporter` reporters across start-compress, encode, tile pre/post write, tile-part writing, write-tile, and end-compress.
- JP2 no longer exposes raw event-manager parameters: decode/header/tile/config delegates, JPIP writer helpers, color postprocessing, and JP2H box-buffer parsing now take borrowed reporters and bridge only when calling older J2K/CIO-style functions.
- Top-level J2K decode/config/reporting boundaries now take borrowed reporters for end-decompress, header read, tile-header read, decode tile, decoded-component selection, decode area, full-image decode, decoded-tile retrieval, decoded-resolution factor, and encoder extra options. Raw reporter parameters remain in lower marker/parser internals and marker handlers.
- J2K decode-loop helpers now also take borrowed reporters for decoded image-dimension updates, used-component completion checks, all-tile decode, and one-tile decode.
- `src/bin/openjp2.rs` now creates an owned memory input stream directly; it no longer defines `void *` stream callbacks or calls `opj_stream_set_*`.
- `CodecPayload` now owns `Box<opj_j2k>` / `Box<opj_jp2>` instead of raw payload pointers. The public OpenJPEG wrapper borrows raw pointers only at the remaining translated J2K/JP2 module boundaries.
- JP2 now owns its embedded J2K codec as `Option<Box<opj_j2k>>` instead of a raw pointer. JP2 delegates still borrow raw pointers at translated J2K call boundaries.
- Several JP2 delegate APIs now take `&mut opj_jp2` instead of `*mut opj_jp2` for low-risk setup/configuration paths: decoder setup, strict mode, decoded component selection, decode area, decoded resolution factor, and encoder extra options.
- Additional JP2 delegate APIs now take `&mut opj_jp2` for decode/tile/info forwarding paths: decode, encode, read tile header, decode tile, write tile, get decoded tile, dump, codestream info, and codestream index.
- JP2 start/end compression, end decompression, header read, and encoder setup now take `&mut opj_jp2` at their wrapper-facing boundary. Their internals still cast back to raw pointers for the transitional procedure executor.
- OpenJPEG, JP2, and top-level J2K codec entry points for stream-bearing decode/encode/header/tile operations now take `&mut cio::Stream` instead of nullable `*mut cio::Stream`. Remaining raw stream casts are localized to the transitional J2K/JP2 procedure executor and lower translated stream-walking internals.
- `Procedure::run`, `opj_j2k_exec`, and `opj_jp2_exec` now take `&mut cio::Stream` and `&mut dyn EventReporter` instead of raw stream/event pointers. Procedure macro adapters still cast at the final translated-function boundary while the underlying J2K/JP2 procedure bodies remain raw-pointer-shaped.
- JP2 procedure bodies registered through `jp2_procedure!` now take `&mut opj_jp2`, `&mut cio::Stream`, and `&mut dyn EventReporter` directly. The simple JP2 write/skip/validation procedures use reference-based stream/event access internally; `opj_jp2_read_boxhdr` also takes references instead of nullable raw pointers.
- `tgt.rs` has had a parallel idiomatic cleanup pass: tag-tree level counts use unsigned/index types, parent traversal stacks use `Vec`, parent-link setup uses `for`/`step_by`, and empty-tree outcomes are expressed as explicit `Result`.
- `sparse_array.rs` now models read/write transfer direction as a typed enum carrying the source/destination slice, removing the old separate buffer-plus-operation call shape and the extra write-side buffer clone.
- A first simple J2K procedure cluster now takes `&mut opj_j2k`, `&mut cio::Stream`, and `&mut dyn EventReporter` directly: build/validation procedures, end-header/epc stream bookkeeping, rate update, encoder end/header cleanup, init-info, and TCD creation. Diagnostics in the converted encoding validation path use the event trait directly.
- A first J2K marker-writing procedure cluster now takes `&mut opj_j2k`, `&mut cio::Stream`, and `&mut dyn EventReporter` directly: SOC, SIZ, COM, TLM, EOC, and updated-TLM writing. These functions still pass raw event pointers only at the transitional CIO call boundary.
- The remaining registered J2K marker-writing procedure wrappers now also take `&mut opj_j2k`, `&mut cio::Stream`, and `&mut dyn EventReporter` directly: COD, QCD, POC, all-COC, all-QCC, ROI-region, and MCT-data-group writers.
- The first lower J2K marker helper layer now takes references at its caller-facing boundary: COC, QCC, RGN, CBD, MCT-record, MCC-record, and MCO writers use `&mut opj_j2k`, borrowed marker records where applicable, and borrowed stream/event handles. Remaining raw pointer bridges are local to lower translated helpers, raw table traversal, and CIO compatibility calls.
- J2K encoder sizing and POC serialization helpers now use borrowed codec state at their caller-facing boundary: max COC/QCC/POC/TOC size helpers, specific-header-size calculation, and `opj_j2k_write_poc_in_memory`. Main-header dump helpers and tile component/quantization copy helpers also take borrowed J2K state.
- Additional J2K utility/configuration helpers now use borrowed APIs: decoder setup and strict-mode setting are safe `&mut opj_j2k` functions, TLM updates take `&mut opj_j2k`, tile-part count calculation takes `&mut opj_cp`, tile-part stride callbacks take `&opj_tcp`, and the 4K POC initializer takes a bounded mutable slice.
- J2K cleanup and tile extraction helpers have also moved away from nullable C-style boundaries: TCP/TCP-data/CP cleanup take borrowed state, the codestream-index constructor returns an owned `Box`, and tile extraction writes into a bounded mutable byte slice instead of a raw output pointer.
- Codestream info/index getters now return owned `Box` values through the OpenJPEG/J2K/JP2 layers, so the explicit `opj_destroy_cstr_info` and `opj_destroy_cstr_index` APIs have been removed.
- Top-level codec cleanup now lives behind `Drop` for `opj_codec_private`; the explicit `opj_destroy_codec` wrapper was removed from the CLI path. J2K/JP2 cleanup routines no longer free their own allocation and are internal cleanup details instead of public API.
- The J2K end-compress pipeline no longer registers a header-memory destroy procedure; encoder header buffers are retained by their owner and dropped with the codec. J2K cleanup code was simplified further by removing clear/null-reset work for ordinary owned vectors during final drop.
- PI iterator destruction no longer walks nested vectors to clear storage before dropping its boxed slice; Rust-owned storage now drops directly. TCD destroy is internal-only, and the unused condition-variable compatibility API has been removed from the thread module.
- PI iterator creation now returns owned `Box<[PiIterator]>` storage to T2 encode/decode paths; `opj_pi_destroy` and all T2 packet-iterator cleanup calls have been removed. TCD tile cleanup now drops the owned boxed tile directly instead of walking the tile tree to clear nested vectors first, so `opj_tcd_free_tile` is also removed.
- JP2 box dispatch now stores handlers as `unsafe fn(&mut opj_jp2, &mut [u8], &mut dyn event::EventReporter) -> bool`; the JP/FTYP/IHDR/COLR/BPCC/PCLR/CMAP/CDEF/JP2H readers receive bounded mutable slices instead of raw data pointers plus lengths.
- JP2 box-header readers now return `Option<BoxHeaderRead>` instead of writing the parsed box and consumed byte count through mutable output parameters. The stream and in-memory header loops consume the returned value directly, and the JP2H parser passes bounded slices to the original-named in-memory box reader.
- The unused JP2 URL writer stub was removed, and PCLR cleanup now takes `&mut opj_jp2_color` instead of a raw color pointer.
- `mqc.rs` had a parallel cleanup pass: several C-style integer sentinels, delayed assignments, magic constants, and manual tail-buffer copies were replaced with Rust bools, expression returns, named constants, and slice operations while preserving the raw MQC buffer boundary used by T1.
- `invert.rs` had a parallel cleanup pass: C-style local names and scratch row-swap buffers were removed, active input lengths are sliced once, row swaps use `slice::swap`, and solve accumulators use iterator sums while preserving the existing singular-matrix `Result`.
- J2K and JP2 constructors/destructors have moved away from nullable payload ownership: J2K creation returns `Box`/`Option<Box>`, JP2 creation returns `Option<Box<opj_jp2>>`, and destroy functions take `&mut`.
- `Procedure::run` now receives `&mut C`; J2K and JP2 procedure setup code registers typed zero-sized procedure operations instead of raw function pointers.
- API-facing structs/enums in `openjpeg.rs`, JP2 container structs in `jp2.rs`, and core J2K state/parameter structs in `j2k.rs` now have concise top-level docstrings.
- Stream state enums and owned stream backend types in `cio.rs` now have docstrings.
- CIO's concrete `Stream` backend now keeps event reporting as `&mut dyn EventReporter` through read/write/flush/skip/seek internals instead of recasting trait references to raw nullable event-manager pointers. Backend-specific read/write skip and seek functions are private; the public surface remains the `CodecStream` trait plus transitional generic wrappers.
- Reference-based J2K/JP2 writer, skip, and seek clusters now call `CodecStream::write`, `CodecStream::skip`, `CodecStream::seek`, and `CodecStream::flush` directly instead of routing through nullable `opj_stream_*` adapters. The focused J2K/JP2 scan now has no remaining `opj_stream_write_data`, `opj_stream_seek`, `opj_stream_skip`, or `opj_stream_flush` call sites.
- The public CIO stream adapters `opj_stream_read_data`, `opj_stream_write_data`, `opj_stream_flush`, `opj_stream_skip`, and `opj_stream_seek` have all been removed. J2K/JP2 stream I/O now goes through the `CodecStream` trait directly.
- The OpenJPEG `*_from_file` callback helpers have been removed. File-backed I/O now lives behind `FileInputStream` and `FileOutputStream`, so file streams no longer need user-data callbacks or an explicit close hook.
- Lower-level codec structs/enums in `dwt`, `ht_dec`, `image`, `invert`, `mct`, `mqc`, `pi`, `sparse_array`, `t1`, `t2`, `tcd`, `tgt`, and `thread` now have top-level docstrings.
- `j2k.rs` no longer imports C `getenv`; `OJP_DO_NOT_DISPLAY_TILE_INDEX_IF_TLM` is read with `std::env::var_os`.
- `bio.rs` now has docstrings for its structs/enums and `opj_bio_write`/`opj_bio_read` move bits in chunks instead of one bit per loop iteration.
- Nullable raw event reporter fat-pointer construction has been removed from the touched modules. The remaining `NoopEventReporter` references are the reporter type definition and the intentional default boxed reporter used when a public codec has no callback installed.
- PI iterators now retain the supplied event reporter instead of discarding it, and PI progression diagnostics emit through the stored reporter without a `NoopEventReporter` fallback. `PiIterator<'a>` carries the reporter lifetime and stores a required reporter handle rather than an optional slot.
- PI encoding-parameter calculation now returns an `EncodingParameters` struct instead of filling scalar `*mut u32` output slots. The optional per-component resolution data is passed as `Option<&mut [&mut [u32]]>`, so decode/encode setup no longer builds a `*mut *mut u32` table for this calculation.
- T1, T2, TCD, HT decode, and J2K PPM/PPT merge diagnostics no longer allocate local `NoopEventReporter` fallbacks or convert borrowed reporters to raw event-manager fat pointers before emitting. Queued T1 decode jobs and HT decode now carry required reporter handles, so these decode diagnostics emit directly through `EventReporter::emit`.
- JP2 no longer calls `opj_event_msg` for its local diagnostics. JP2 box/header parsing, color metadata validation/application, decode/get-tile forwarding diagnostics, and header-read validation now emit through the `EventReporter` trait directly.
- J2K local diagnostics now emit through `EventReporter::emit` as well, and the unused `opj_event_msg` compatibility shim has been removed. The focused scan `rg 'opj_event_msg|EventManager|EventHandler' src/lib/openjp2 src/bin` is clean.
- J2K COD/COC/QCD/QCC marker writers, MCT/MCC writer records, SOT writing, SOT value parsing, tile-part correction scanning, and TCD creation now avoid raw event-manager aliases where their local boundaries already have borrowed reporters. The J2K marker-reader dispatch table and its marker readers now take borrowed event reporters too; the focused scan for raw event-manager parameters/casts in `src/lib/openjp2` is clean.
- The lower-case `opj_event_mgr` compatibility alias has been removed; event APIs now expose `dyn event::EventReporter` directly, and `rg 'opj_event_mgr' src/lib/openjp2 src/bin` is clean.
- J2K PPM/PPT merge helpers now require borrowed event reporters, and J2K-to-TCD tile init/encode/decode boundaries now pass reporters by `&mut` instead of `Option`. TCD's own init, tile encode/decode, T1/T2 wrapper, MCT decode, and rate-allocation APIs now also require borrowed reporters. T2 packet encode/decode/header/data/skip helpers, PI iterator creation, and T1 decode worker setup now use required borrowed reporters internally. `PiIterator<'a>` now carries the reporter lifetime and requires a reporter handle; queued T1 decode jobs and HT decode state also store required reporter handles instead of optional ones.
- J2K PPM/PPT merge helpers now take `&mut opj_cp` / `&mut opj_tcp` directly instead of raw pointers. The J2K marker-reader dispatch table now takes `&mut opj_j2k` and bounded `&mut [u8]` marker payloads, and marker readers use those slices directly instead of reconstructing raw marker-data views. SIZ/COD/COC/POC/RGN/SOT/MCT/MCC/MCO now use borrowed top-level codec state where possible; follow-up work should continue down into the shared marker helper layers and replace transitional component/tile/transform array views with owned slices.
- COD/COC and QCD/QCC shared marker helper boundaries for size, compare, read, write, and copy paths now take borrowed codec state. That helper cluster uses the owned tile-component, precinct, and stepsize vectors directly; remaining work is in callers outside the helper cluster plus transform/index/tile views still represented with transitional raw fields.
- Queued T1 decode job setup retains the supplied event reporter with a transitional lifetime-erased pointer. This should be revisited during the broader event/parallelism cleanup so the thread-pool payload model carries scoped borrows instead of erased lifetimes.
- `opj_clock` has been removed because it had no call sites; elapsed timing should use `std::time::Instant` at real timing call sites.
- Trivial `opj_intmath` min/max/clamp/abs/saturating wrapper uses have been replaced with standard Rust methods, and those compatibility helpers have been removed. The later rounding, floor-log, fixed-multiply, and signed wrapping-overflow cleanup passes removed the remaining `opj_intmath` module entirely.
- Trivial `opj_intmath` floor-divide-by-power-of-two wrappers have also been removed; callers now use direct shifts where the helper was only `value >> shift`.
- No `opj_malloc` compatibility module or active `opj_malloc`/`opj_free` call sites remain in the current worktree.
- Final codec teardown now relies on Rust `Drop` for the owned JP2, J2K, and TCD values instead of outer C-named destroy routines. The C-named TCP data destroy helper has also been removed; decode paths now clear the owned packet-data `Vec` directly at release points.
- The end-compress pipeline no longer registers the destructor-shaped `J2kEndEncoding` procedure; owned encoder buffers and the TCD are retained by `opj_j2k` and dropped through normal Rust ownership.
- The translated mutex create/destroy API has been removed. T1/TCD worker synchronization now uses stack-owned `RustMutex` values whose temporary non-null handles are valid until the existing worker-completion barrier returns.
- JP2 color-box metadata is now owned directly: CDEF and PCLR are `Option<Box<_>>` fields, CDEF is consumed with `take()` after applying channel definitions, PCLR is dropped with ordinary ownership when absent/unused, and the redundant `Drop for opj_jp2` implementation is gone.
- TCD image and tile allocation now use owned storage fields backing transitional raw views: `opj_tcd::tcd_image_storage` owns the image wrapper and `opj_tcd_image::tile_storage` owns the active tile. The `owns_tcd_image` flag and `Drop for opj_tcd` manual raw frees are gone.
- J2K now owns its tile coder through `m_tcd_storage: Option<Box<opj_tcd>>`; the transitional `m_tcd` raw view has been removed. `opj_tcd_create` returns a safe owned `Box`, and J2K end-encoding/final teardown no longer reclaim the TCD through `Box::from_raw`.
- Decoder default TCP state is now owned through `m_default_tcp_storage: Option<Box<opj_tcp>>`; the transitional `m_default_tcp` raw view has been removed. J2K final teardown no longer frees the default TCP through `Box::from_raw`.
- J2K codestream indexing is now owned through `cstr_index_storage: Option<Box<opj_codestream_index>>`, with `cstr_index` retained only as a transitional raw view. `j2k_get_cstr_index` also builds its returned `Box` directly instead of round-tripping through a raw pointer.
- J2K private/output images are now owned through `m_private_image_storage` and `m_output_image_storage`, with raw fields retained only as transitional views. `Drop for opj_j2k` is gone, and decode/header error paths no longer run special-case private-image cleanup.
- J2K constructors now build and return `Box<opj_j2k>` directly instead of allocating through `Box::into_raw` and immediately reclaiming with `Box::from_raw`. `j2k_get_cstr_info` likewise returns its owned `Box` directly; J2K's only remaining local `Box::into_raw` is the raw output-image parameter in `opj_j2k_read_header`.
- JP2/image ICC profile transfer now uses Rust ownership directly: decoded header handoff moves `color.icc_profile_storage` into the output image with `core::mem::take()` instead of cloning and clearing, CIELab profile construction assigns a freshly built vector instead of clearing and refilling existing storage, and image-header copy replaces absent ICC storage with an empty vector instead of destructor-shaped clearing.
- T2/J2K byte-buffer boundaries moved further toward Rust slices: T2 packet decode/skip/header/data readers now take `&[u8]` source windows at their callable boundary, and J2K SOT/SOD plus first/all tile-part writers take `&mut [u8]` output windows. `opj_j2k_post_write_tile` now slices the encoded tile once and advances by offsets/subslices instead of mutating raw pointers, and the edited tile-part writers access codec parameters directly instead of retaining a raw `l_cp` alias. The focused scan for `p_src`/`p_dest`/`p_data` raw `u8` function parameters in `src/lib/openjp2 src/bin` is clean.
- Decode header APIs now return owned image boxes directly: J2K and JP2 `opj_*_read_header` return `Option<Box<opj_image>>`, OpenJPEG `opj_read_header` returns `Result<Option<Box<opj_image>>, _>`, and the CLI no longer converts an image pointer back with `Box::from_raw`. The focused scan now shows no J2K/JP2/OpenJPEG raw `Box` round-trips outside the thread self-referential handle bridge.
- Thread workers now store `Option<JoinHandle<()>>` directly. The raw `RustThread` wrapper plus `opj_thread_create`/`opj_thread_join`/callback-adapter compatibility layer was removed, eliminating the remaining focused raw `Box::into_raw`/`Box::from_raw` ownership bridge.
- Thread-pool workers no longer store boxed `WorkerThread` records or pass worker addresses through `usize` into spawned closures. Each worker now owns its waiting flag on its stack, receives an `Arc` to the shared queue, and the pool stores `JoinHandle<()>` values directly. The remaining unsafe thread-pool contract is the explicit `Send` assertion for transitional raw job payload pointers whose callers wait at the existing completion barriers.
- Public/Jp2/J2K decode, decoded-tile retrieval, decode-area selection, and compression startup now carry image state as `&mut opj_image` instead of downgrading the public reference to a nullable raw pointer. JP2 color checking, palette application, CDEF application, and color postprocessing now also take borrowed JP2/color/image state. J2K image-dimension update and output-image data movement now receive destination images by mutable reference, while deeper component loops still use transitional raw views.
- J2K MCT setup, cinema/IMF profile checks, tile-part counting, output-image tile data update, and tile-dimension calculation now receive images by shared or mutable reference. The focused `j2k.rs` image-parameter scan now only reports the transitional `m_private_image` raw state view.
- J2K MCT setup now also receives tile-coding parameters by `&mut opj_tcp` for `opj_j2k_add_mct` and `opj_j2k_setup_mct_encoding`, removing the remaining raw `p_tcp` callable boundaries in `j2k.rs`.
- J2K no longer stores an `m_output_image` raw view; decode paths access `m_output_image_storage: Option<Box<opj_image>>` directly. Decoded-component selection now carries `&[u32]` through OpenJPEG/JP2/J2K instead of decomposing the slice into a raw pointer plus length.
- J2K private-image state now uses `m_private_image_storage: Option<Box<opj_image>>` directly; the transitional `m_private_image` raw view has been removed completely. Header/start-compress/dump/init paths, marker parsing/writing, CRG validation, decode reduction checks, resolution-factor setup, packet-count reservation, and tile decode/get-tile paths now borrow the private image from storage as needed. `pi::opj_get_encoding_packet_count` now takes `&opj_image`.
- J2K decoder default TCP state now uses `m_default_tcp_storage: Option<Box<opj_tcp>>` directly; the transitional `m_default_tcp` raw view has been removed. J2K-owned raw view fields for private image, output image, default TCP, TCD, and codestream index are now private to `j2k.rs`, with the first four raw views fully eliminated.
- Top-level J2K configuration, header, decode, encode, and tile operation boundaries now take owned mutable codec references instead of nullable raw codec pointers. OpenJPEG and JP2 forwarding paths no longer cast their owned J2K boxes to raw pointers for these operations; remaining raw aliases are local bridges inside `j2k.rs` for older array/procedure/tile internals.
- TCD tile component allocation now has a single Rust-owned buffer replacement path and no longer checks whether `Vec::as_mut_ptr()` returned null after allocation.
- T2 construction now takes `&mut opj_image` and `&mut opj_cp` instead of nullable raw pointers, and `T2` stores private `NonNull` handles for its transitional image/coding-parameter views.
- J2K progression-order conversion now returns `&'static CStr` instead of a raw C string pointer. The J2K tile-part counter consumes it as bytes; the larger PI progression state machine still bridges to a raw pointer locally until that loop is refactored.
- Diagnostic dump boundaries no longer require raw codec pointers: `j2k_dump` and the no-op `tcd_dump` take references, and the OpenJPEG/JP2 forwarding paths no longer cast owned codec boxes to raw pointers for dumping. The worker-thread entry point also takes `&mut WorkerThread`; only the spawn bridge reconstructs that reference from the boxed worker address.
- Diagnostic image dump internals now borrow component metadata too: `j2k_dump_image_header` iterates `comps_storage`, and `j2k_dump_image_comp_header` takes `&opj_image_comp` instead of a raw component pointer.
- J2K marker-handler lookup no longer returns a raw pointer. The dispatch table is private, uses an idiomatic `MarkerHandler` type, and lookup returns a static handler reference while preserving the original unknown-marker sentinel fallback.
- J2K tile-part correction probing now returns `Result<bool, ()>` instead of writing the correction flag through `*mut bool`; the helper is private to `j2k.rs`.
- J2K tile-data geometry now returns a `TileDimensions` struct from `opj_get_tile_dimensions` instead of writing size, bounds, stride, and offset through scalar output pointers.
- J2K unknown-marker scanning now returns `Result<u32, ()>` for the next marker instead of writing through an output `*mut u32`, and its codec/event-manager boundary uses references.
- J2K and JP2 tile-header forwarding now return the existing `openjpeg::TileHeader` value instead of exposing output pointer slots at the OpenJPEG wrapper boundary. The deeper J2K tile-header parser still has translated output parameters for internal decode-loop callers.
- The deeper J2K tile-header parser now also returns `Result<openjpeg::TileHeader, ()>` directly. Internal decode loops consume the returned tile index and continue flag, public JP2/OpenJPEG forwarding requests decoded data size through the original-named function, and the temporary `opj_j2k_read_tile_header_info` bridge is gone.
- HT cleanup/MRP forward and reverse bit-reader initialization now takes validated mutable byte slices instead of public raw buffer pointers plus sizes; those initializer helpers are private to `ht_dec.rs`.
- T1 encode pass kernels now take `&mut T1` and `&mut i32` for the NMSE accumulator instead of accepting nullable raw T1/accumulator pointers at that callable boundary. Raw cursor arithmetic remains inside the kernel loops until the larger T1 buffer refactor.
- T1 refpass decode dispatch and its raw/MQC variants now take `&mut T1` instead of nullable T1 pointers. The per-sample step functions remain as the lower raw cursor layer for a later T1 buffer pass.
- T1 sigpass and clnpass decode dispatch families now also take `&mut T1`, including their 64x64/generic and VSC/non-VSC variants plus the SEGSYM check. The central code-block decoder now crosses into all three decode passes through non-nullable mutable references.
- T1 code-block job status plumbing no longer uses nullable raw bool pointers at the callable boundary: `opj_t1_decode_cblks` takes `&mut bool`, and encode/decode job payloads store the required shared status flag as `NonNull<bool>`. The thread job design still needs a later ownership pass before that shared status can become fully safe Rust state.
- The T1 encoder termination predicate now takes `&opj_tcd_cblk_enc` instead of a mutable raw code-block pointer, reflecting that it only reads pass-termination inputs.
- T1 code-block encode/decode entry points, including the HT decoder boundary, now take `&mut T1` instead of raw T1 pointers. The TLS worker bridge still reconstructs the T1 handle, and the remaining raw T1 signatures are lower per-sample step functions that operate on raw flag/data cursors.
- T1 per-sample sigpass/refpass/clnpass decode step functions no longer take raw `T1` handles. They now receive the mutable MQC state and explicit flag stride they actually use, leaving only the raw flag/data cursors as the transitional pointer layer inside those bitplane kernels.
- T1 decode/encode worker processors now reconstruct the TLS T1 handle once and immediately bind it as `&mut T1`; the rest of each processor uses reference-shaped T1 access and calls.
- The T1 TLS worker processors now use the `opj_tls_get()` mutable reference directly instead of casting the TLS result back to `*mut T1`. Decode jobs also preserve the supplied event reporter rather than dropping diagnostics; this is still an explicit queued-job lifetime bridge until the thread-pool payload model carries scoped borrows.
- JP2 default validation and J2K decoding validation now use the event reporter trait for failed preconditions instead of discarding the reporter and returning a silent `false`.
- The remaining J2K/JP2 body-level `let _ = p_manager` discards have been removed. Pure no-op/bookkeeping procedure functions now mark intentionally unused reporter parameters at the signature, while validation functions emit diagnostics through the event trait.
- J2K no-op build procedures are now direct `Procedure` implementations instead of translated functions that accepted unused stream/event arguments. J2K end-encoding now has a codec-only function signature, with unused stream/event parameters isolated at the procedure adapter boundary.
- Raw J2K marker stubs now assert the manager contract instead of naming the reporter unused, and the empty J2K end-decompress delegate is now argument-free. JP2/OpenJPEG end-decompress forwarding no longer casts owned J2K payloads just to call that no-op.
- PI progression-order checking now consumes the static progression-order token as `&[u8]` and returns `bool`; the local bridge from `CStr` back to `*const i8` has been removed from the encode iterator path.
- J2K update-rates, end-header, EPC bookkeeping, and MCT validation now omit unused event reporter arguments at their real function signatures; only the typed procedure adapters retain the generic stream/event interface where the procedure-list contract requires it.
- TCD tile initialization, tile encode/decode, T2 encode/decode wrappers, T1 code-block decode dispatch, MCT decode, and subband area-of-interest checks now take `&mut opj_tcd`/`&opj_tcd` at their caller-facing boundary instead of nullable raw TCD pointers. Raw TCD handles remain only as local bridges for queued T1 jobs and lower DWT/T2 packet internals.
- TCD tile encode/decode, local T2 wrappers, and rate-allocation wrappers now also expose bounded byte slices at their callable boundaries. J2K constructs those slices from its still-transitional tile packet pointer/length pairs before entering TCD; TCD converts to raw pointers only at the direct T2 packet-layer bridge.
- T2 packet-list encode/decode now takes bounded byte slices directly, and `opj_t2_encode_packet` receives the current output window as `&mut [u8]`. Inner decode/skip packet readers still carry raw packet cursors while their control flow is converted.
- J2K tile-part SOD writing, decoded-image copyback, read-tile-header geometry readout, main encode, and explicit write-tile paths now borrow the J2K-owned TCD directly instead of casting `m_tcd_storage` to raw `opj_tcd` pointers. Remaining J2K TCD raw hits are tile-component cursor parameters, not owned TCD handles.
- DWT encode/decode entry points and the T1 encode code-block dispatcher now borrow TCD state instead of taking raw TCD pointers. These lower routines only need thread-pool and whole-tile flags from TCD, so the remaining raw arguments there are tile-component/code-block cursors rather than nullable TCD owners.
- T1 encode code-block dispatch now takes `&mut opj_tcd_tile` plus the thread-pool handle it actually uses, avoiding an aliasing borrow of both TCD and its active tile. T2 encode/decode packet-list dispatch, per-packet encode/decode/skip bodies, and packet-header/data/skip-data readers now take `&mut opj_tcd_tile`.
- The subband area-of-interest helper no longer takes a whole TCD reference. It now receives the TCP pointer, image pointer, tile reference, and decode window values it actually reads, which removed the last T2 raw tile-parameter boundary.
- The subband area-of-interest helper now borrows `opj_tcp` and `opj_image` directly rather than accepting raw pointers; T1/T2 callers keep the raw-storage bridge local at their current TCD/T2 boundaries.
- T2 per-packet encode/decode/skip and packet-header/data/skip-data readers now also take `&mut opj_tcp` and `&mut PiIterator` rather than raw TCP and packet-iterator pointers. Raw TCP/PI cursor traversal remains in the packet-list loops where iterating over translated arrays still happens.
- Queued T1 encode jobs no longer store a raw tile pointer. The job payload now carries the tile component count by value and a non-null handle to the shared tile distortion accumulator, keeping the mutable shared state narrow and guarded by the existing mutex.
- Queued T1 encode jobs no longer store a raw TCCP pointer either. The payload now carries the quantization filter id and code-block style flags by value, which are the only TCCP fields the encode worker reads.
- T1 encode code-block dispatch now borrows `opj_tcp` and slices the TCCP table once, so encode job construction reads TCCP fields through references rather than local raw pointer arithmetic.
- Queued T1 decode jobs no longer store or receive a raw TCCP pointer either. The TCD caller passes code-block style, ROI shift, and quantization filter id by value, which are the only TCCP fields the decode worker reads.
- TCD MCT decode and J2K image copyback no longer use stale `(*p_tcd)` spelling where the function already receives `&opj_tcd`/`&mut opj_tcd`; those paths now use direct field access before the larger TCD ownership conversion.
- Sparse-array block sizing and image component header geometry now use standard `div_ceil`, including widened `u64` arithmetic for power-of-two component scaling, leaving `opj_intmath` out of those small modules.
- Packet-iterator tile/component resolution geometry now also uses standard `div_ceil` with explicit power-of-two scales for its local `u32` rounding.
- TCD subband-interest and whole-tile decoding helpers now use direct `div_ceil` geometry arithmetic instead of routing local unsigned rounding through `opj_intmath`.
- TCD decode window initialization now also uses direct `div_ceil` and explicit power-of-two scaling when deriving tile-component and resolution window coordinates.
- J2K decoder/encoder tile-count setup, decode-area tile end calculation, and tile-data component offset geometry now use standard `u32::div_ceil` for plain unsigned ceiling division.
- Remaining direct J2K ceil-division sites now avoid `opj_intmath` as well: unsigned sites use `div_ceil`, while component-dimension updates use the same widened stable arithmetic inline because signed `div_ceil` is not available on this toolchain.
- TCD tile/component/resolution/precinct geometry initialization no longer routes signed ceil-division through `opj_intmath`; it uses stable widened inline arithmetic at each local calculation site, preserving the OpenJPEG add-scale-then-shift semantics without introducing helper functions.
- J2K and DWT floor-log2 setup now use `checked_ilog2` directly, PI progression math uses `u64::div_ceil` at the widened call sites, and DWT subband coordinate rounding uses direct widened `div_ceil`; J2K/PI no longer import `opj_intmath`.
- DWT lifting arithmetic now uses `wrapping_add`/`wrapping_sub` directly for the former no-overflow integer helpers, so DWT no longer imports `opj_intmath` either.
- The last MCT fixed-point multiply call now inlines the original widened multiply/shift at its single call site, and the obsolete `opj_intmath` compatibility module has been removed from `openjp2::mod`.
- The focused cleanup scan now finds no `destroy`/`free`/`deallocate` compatibility APIs in `src/lib/openjp2` or `src/bin`. The translated mutex lock/unlock API and custom mutex `Drop` wrapper were removed; shared T1/HT worker updates now use ordinary Rust `Mutex<()>` guards at the emission/accumulation sites.
- J2K main-header procedure operations have moved to reference boundaries: SOC reading, TLM tile-part index construction, main-header procedure decoding, and default TCP/TCD creation now take `&mut opj_j2k` at their callable boundary and keep raw pointer arithmetic local while the surrounding ownership model is cleaned up.
- `opj_j2k_exec` now takes `&mut opj_j2k`; callers temporarily move procedure lists out of the codec with `Option::take()` before execution and restore the cleared list after, avoiding an aliased borrow of the codec and its procedure-list field.
- Smaller J2K codec operations continue moving away from nullable C handles: tile-part counting dropped its unused codec argument and raw output count, decoded-component completion/output-image transfer take `&mut opj_j2k`, and SOT/SOD marker read/write boundaries now take `&mut opj_j2k`.
- The remaining J2K tile-header, decode-tile, encode pre/post, and tile-part writing entry points now also take `&mut opj_j2k`; focused scans no longer find any `opj_j2k_*` function parameter named `p_j2k: *mut opj_j2k`. Remaining J2K raw codec references are local bridges inside translated bodies.
- The first local raw codec aliases have been removed from simple marker routines (`opj_j2k_read_soc` and `opj_j2k_write_sot`). Continue by shrinking the remaining `let p_j2k = p_j2k as *mut opj_j2k` bridges function-by-function where the borrow shape is obvious.
- Additional local J2K raw aliases have been removed from compact marker/procedure and option paths: `opj_j2k_write_com`, `opj_j2k_write_tlm`, `opj_j2k_read_header`, `opj_j2k_mct_validation`, `opj_j2k_encoding_validation`, `opj_j2k_update_rates`, `opj_j2k_end_compress`, `opj_j2k_start_compress`, `opj_j2k_init_info`, `opj_j2k_create_tcd`, `opj_j2k_write_tile`, `opj_j2k_set_decoded_components`, `opj_j2k_set_decoded_resolution_factor`, and `opj_j2k_encoder_set_extra_options`.
- The next alias cleanup batch removed local codec raw bridges from `opj_j2k_write_sod`, `opj_j2k_read_sod`, `opj_j2k_build_tp_index_from_tlm`, and `opj_j2k_are_all_used_components_decoded`. Remaining local J2K codec raw aliases are now concentrated in larger header-buffer writers, setup/tile-decode orchestration, and codestream-info copy routines.
- Another local alias cleanup removed codec raw bridges from `opj_j2k_decode`, `opj_j2k_pre_write_tile`, `opj_j2k_post_write_tile`, `opj_j2k_write_qcd`, `opj_j2k_write_siz`, and `opj_j2k_write_cod`. The SIZ/COD/QCD writers now build marker payloads in local `Vec<u8>` buffers instead of borrowing the codec scratch header buffer across mutable codec calls.
- Stream call sites now use the `CodecStream` trait directly for position/remaining/seekability queries. The old `opj_stream_tell`, `opj_stream_get_number_byte_left`, and `opj_stream_has_seek` forwarding functions were removed from `cio.rs`.
- The latest local alias cleanup removed codec raw bridges from `opj_j2k_move_data_from_codec_to_output_image`, `opj_j2k_get_tile`, `opj_j2k_set_decode_area`, `opj_j2k_decode_tile`, `opj_j2k_copy_default_tcp_and_create_tcd`, `j2k_get_cstr_info`, and `opj_j2k_encode`. The encode loop now scopes mutable TCD borrows inside each tile iteration so codec mutation before/after tile data staging uses normal `&mut opj_j2k`.
- `opj_j2k_write_first_tile_part` and `opj_j2k_write_all_tile_parts` no longer create local raw whole-codec aliases. The SOD writer temporarily moves the owned TCD out of `m_tcd_storage` around the call and restores it immediately, keeping the borrow checker visible instead of hiding aliasing behind a codec raw pointer.
- Destructor-shaped code should be removed as early as possible. Public destroy/free/deallocate wrappers are already gone; continue deleting explicit final-drop cleanup and storage walks when ownership alone releases the data. Keep only cleanup that resets reusable codec state, transfers ownership, or performs real synchronization shutdown.
- `ProcedureList::clear()` has been removed. J2K and JP2 procedure executors now consume their queued procedures with `drain(..)`, so the one-shot procedure pipelines no longer need a separate C-style cleanup call after execution.
- J2K decode orchestration no longer uses local raw whole-codec aliases in `opj_j2k_decode_tiles`, `opj_j2k_decode_one_tile`, `opj_j2k_read_header_procedure`, or `opj_j2k_read_tile_header`. These functions still contain lower-level raw cursors for marker payloads, tile-component tables, and output parameters, but codec state is passed as `&mut opj_j2k` through the main call path.
- `opj_j2k_setup_encoder` no longer creates raw aliases for the whole J2K codec, encoder parameters, image, or coding-parameter struct. Its remaining unsafe code is concentrated in raw component/tile/tccp cursor traversal and compatibility calls to older profile helper functions that still accept raw encoder-parameter pointers.
- The cinema/IMF encoder-profile helper layer now also uses borrowed `opj_cparameters` and `opj_image` values at its callable boundary, so `opj_j2k_setup_encoder` calls those policy helpers without raw casts. Remaining unsafe in that cluster is component cursor traversal over the translated image component table.
- `opj_j2k_calculate_tp` now keeps its `opj_cp`, tile-part-count, and image parameters as references and only bridges to raw at the older PI helper boundary. `pi::opj_pi_update_encoding_parameters` itself now accepts `&opj_image` and `&mut opj_cp`, and the J2K encoder/profile code uses `opj_image.comps_storage` slices for component inspection instead of local raw image-component cursors.
- `pi::opj_get_encoding_packet_count` now receives borrowed image and coding-parameter state. J2K PLT packet reservation calls it through `&p_j2k.m_cp`, and the MCT setup/add paths no longer create local raw image aliases for component-count reads.
- `pi::opj_pi_create` now receives borrowed image and coding-parameter state instead of nullable raw pointers. The decode/encode iterator setup functions still bridge from raw T2 state at their outer boundary, but the shared iterator allocator now has a non-null Rust contract.
- `pi::opj_get_encoding_parameters` and `pi::opj_get_all_encoding_parameters` now receive borrowed image and coding-parameter state. The shared all-parameter helper also uses the image component storage slice for component sampling instead of walking a raw image-component pointer.
- `pi::opj_pi_create_decode` now takes `&opj_image`/`&opj_cp`, and `pi::opj_pi_initialise_encode` now takes `&opj_image`/`&mut opj_cp`. T2 still bridges from its transitional `NonNull` fields, but the shared PI setup functions no longer expose nullable image/CP parameters.
- `t2::T2` now stores lifetime-bound references to image and coding-parameter state rather than `NonNull` fields. The remaining T2 raw pointers are local packet/tile-table cursors kept for older translated lower-level logic.
- `pi::opj_pi_update_encode_poc_and_final`, `pi::opj_pi_update_encode_not_poc`, and `pi::opj_pi_create_encode` now receive `&mut opj_cp`; `pi::opj_pi_check_next_level` now receives `&opj_cp`. T2 no longer passes raw coding-parameter pointers into PI encode setup.
- Codec tile-data APIs moved further away from raw payload handoffs: `opj_write_tile`, `opj_jp2_write_tile`, and `opj_j2k_write_tile` now pass `&[u8]`; `opj_jp2_decode_tile` and `opj_j2k_decode_tile` now use `Option<&mut [u8]>` for the formerly nullable decoded tile output buffer.
- Encoder extra-options APIs now use `&[&CStr]` instead of nullable, null-terminated pointer arrays. This keeps byte-exact option matching while making absence explicit as an empty slice and removing another raw CodecPayload handoff.
- `openjpeg::opj_set_mct` no longer builds raw byte slices with `from_raw_parts`; it packs the typed `f32` matrix and `i32` DC-shift slices with native-endian byte copies before handing the existing storage blob to lower encoder setup code.
- `opj_bio_write` and `opj_bio_read` now process chunks of currently available bits directly while borrowing the underlying slice once. Unit tests pin cross-byte chunking and `0xff` byte-stuffing behavior.
- The type-doc audit is currently clean for all `struct` and `enum` declarations in `src/lib/openjp2/*.rs`, including private procedure marker structs generated by J2K/JP2 procedure macros and hand-written marker commands.
- Utility shim cleanup evidence: no C `getenv` FFI, `opj_clock`, or `opj_intmath` references remain in core/bin/Cargo metadata, aside from intentional portable `std::env` uses. `src/lib/openjp2/mod.rs` no longer exports the removed compatibility modules.
- `opj_j2k_merge_ppm` and `opj_j2k_merge_ppt` no longer walk marker payload storage solely to clear data that is immediately dropped or replaced. Keep applying this rule to teardown-shaped loops, while preserving clears that reset reusable decode/encode state.
- Current main frontier: make each typed procedure operation call reference-based codec logic rather than raw translated functions, move more translated J2K/JP2 boundaries from raw pointers to references, and continue pointer-to-reference conversion.

1. Utility cleanup:
   - Remove `getenv` FFI.
   - Replace `opj_clock` shim usage.
   - `opj_intmath` compatibility helpers have been removed; future arithmetic cleanup should work at the real call sites.

2. Documentation pass:
   - Add struct docstrings to small low-level modules first: `bio`, `event`, `function_list`, `cio`.
   - Then continue through `image`, `tgt`, `sparse_array`, `mqc`, `mct`, `dwt`, `t1`, `t2`, `tcd`, `jp2`, `j2k`.
   - Status: current audit is clean for real core module structs/enums; it still reports macro template `struct $procedure` lines and private CLI/benchmark types.

3. BIO performance pass:
   - Add tests around current `Bio` behavior.
   - Optimize read/write internally without changing callers.

4. Event trait migration:
   - Introduce event trait and no-op/stderr implementations.
   - Migrate direct event emission call sites.
   - Remove setter-style callback API.

5. Stream trait migration:
   - Introduce memory/file stream types.
   - Migrate CIO operations and public wrapper APIs from `Stream` state plus callbacks to trait references.
   - Remove stream setter functions and legacy user-data callback storage.
   - Status: memory and file streams are owned concrete `CodecStream` implementations. Setters, user-data callbacks, callback-shaped file helpers, and the concrete `Stream` wrapper have been removed.

6. Procedure trait migration:
   - Convert `ProcedureList<C>` to own typed procedure trait objects or enum-backed operations.
   - Migrate J2K and JP2 procedure setup/execution.
   - Status: procedure registration now uses typed operations; J2K procedure execution and procedure callback targets use `&mut opj_j2k` at their callable boundary, with raw pointer arithmetic kept local inside still-mechanical translated bodies.

7. Codec ownership migration:
   - Convert `CodecPayload` to owned `Box` variants or lifetime-bound borrowed variants.
   - Do not reintroduce destructor-shaped public cleanup where Rust ownership can drop directly.
   - Status: outer `CodecPayload` is owned, JP2's inner `j2k` field is owned, and J2K/JP2 constructors return owned boxes. C-named final destroy hooks for JP2, J2K, and TCD have been removed in favor of owned values and Rust RAII; J2K codec-handle boundaries have moved to references, while many lower-level tile/component cursor boundaries remain raw.

8. Large-module cleanup:
   - Continue pointer/reference/`Result` conversion through `j2k`, `jp2`, `tcd`, `t2`, `t1`, and `dwt`.
   - Each touched file must receive docstrings for structs and a local unsafe audit.

## Verification Gates

- After each slice:
  - `cargo fmt --check`
  - `cargo check --lib`
  - `cargo test --lib`

- Before marking this goal complete:
  - `rg -n "pub struct|struct " src/lib/openjp2` has no undocumented struct definitions.
  - No `getenv` FFI remains.
  - No stream setter functions remain.
  - `function_list.rs` no longer exposes raw procedure function-pointer aliases.
  - `EventManager` has been replaced by a trait-based reporter.
  - `CodecPayload` no longer owns codec state through raw pointers.
  - No `opj_intmath` compatibility module or call sites remain.
  - Any remaining `unsafe` has a concrete safety reason.
