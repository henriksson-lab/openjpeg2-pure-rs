# Refactor Plan: Idiomatic Rust Core

## Objective

Turn the completed default-core OpenJPEG translation into an idiomatic Rust crate. C ABI compatibility is no longer a goal. We should preserve codec behavior, but we should not preserve C allocation, null-pointer, destructor, or callback shapes when Rust ownership can express the same state directly.

This refactor is expected to break the build repeatedly. Work in checkpointed slices, and prefer breaking signatures globally over adding compatibility helpers. Helper functions should still be treated as suspicious; when new behavior is needed, prefer methods on the real owning type.

## Progress Ledger

- Done: `EVT_*` integer constants were replaced with `EventKind`; `opj_event_msg` now takes `EventKind` and returns `bool`.
- Done: `opj_event_mgr` has a transitional `EventManager` backing type. Callback storage is still C-shaped and should become Rust closures later.
- Done: `opj_procedure_list` now stores procedures in a `Vec`; create/destroy use `Box`; insertion returns `bool`. J2K/JP2 procedure execution iterates the `Vec` directly.
- Done: BIO uses a named `Bio` type with explicit `BioBuffer` state. Packet helpers take `&mut Bio`/`&Bio`, and byte storage is borrowed caller memory through slices.
- Done: `opj_tgt_tree` is boxed and owns tag-tree nodes in a `Vec`; create/init/destroy no longer use malloc/realloc/free, and `opj_tgt_decode` returns `bool`.
- Done: TCD precinct tag-tree fields and T2/TCD tag-tree calls now use typed `*mut opj_tgt_tree` pointers instead of `OpjStubField` casts; null tree state uses `.is_null()` / `ptr::null_mut()`.
- Done: `opj_tgt_node.known` is now a native `bool`.
- Done: `opj_tcd_cblk_dec.corrupted` is now a native `bool`.
- Done: `opj_sparse_array_int32` now owns its block table as `Vec<Option<Vec<i32>>>`; create/free use `Box`/drop, block allocation uses `Vec`, sparse-array read/write/region-valid functions return `bool`, and the DWT boundary now uses typed sparse-array and `*mut i32` buffer pointers instead of `OpjStubField`.
- Done: T2 packet decode scratch state `first_pass_failed` is now a `Vec<bool>` instead of a malloc/free-managed `OPJ_BOOL *`.
- Done: T2 packet-local data-present, packet-empty, and partial-buffer state now use native `bool`; `opj_t2_read_packet_header` carries the data-present out parameter as `*mut bool`.
- Done: `opj_t2_create`/`opj_t2_destroy` now use `Box`/drop instead of `opj_calloc`/`opj_free`.
- Done: `opj_tcd_marker_info` now stores `need_plt` as `bool` and owns packet sizes in `Vec<u32>`; T2 writes packet sizes through the vector and J2K reads them without pointer arithmetic. Marker-info create/destroy now use typed pointers instead of `OpjStubField`.
- Done: `opj_t1_create`/`opj_t1_destroy` now use `Box`/drop for the outer T1 object.
- Done: T1 internal data, flag, and concatenated code-block scratch buffers are now `Vec` backed. The translated T1 and HT decode loops still use raw pointer views from those vectors, and the temporary decoded-data redirection remains explicit.
- Done: T1 object-local `encoder`/`mustuse_cblkdatabuffer` state and decode job control flags now use native `bool`; remaining T1 decode APIs still expose integer booleans at their boundaries.
- Done: T1 encode/decode job shared result flags now use native `bool`; `opj_t1_encode_cblks` and the immediate TCD tier-1 encode/decode stages return `bool`, while outer tile APIs still return translated integer status.
- Done: T1 encode termination-pass predicate now returns native `bool` and its encode loop caller uses direct predicate semantics.
- Done: T1 handle creation now takes a native `bool` for encoder/decoder mode instead of an integer boolean.
- Done: T1 MQ/raw and HT code-block decode entry points now return native `bool`; decode job dispatch passes `check_pterm` as a Rust boolean and tests decode success directly.
- Done: T1 cleanup-pass local branch-control flags (`partial` and `goto_partial`) now use native `bool` instead of integer boolean sentinels.
- Done: T1 VSC helper flags now use native `bool` in flag update, significance-pass, and cleanup-pass helpers; callers pass boolean VSC predicates instead of `OPJ_TRUE`/`OPJ_FALSE` integer sentinels.
- Done: T1 and HT T1 buffer allocation routines now return native `bool` after moving to `Vec`-backed storage, and T1's local `OPJ_TRUE`/`OPJ_FALSE` sentinels were removed.
- Done: T1 encode/decode processing jobs are now boxed Rust values. Thread submission still passes raw pointers through the transitional thread API, but processors take ownership with `Box::from_raw` and early returns drop the job automatically.
- Done: `opj_tcd_create`/`opj_tcd_destroy` now use typed pointers and `Box`/drop for the outer TCD object, its `opj_tcd_image`, and the single tile object. Tile component nested resolution/precinct/code-block arrays remain a dedicated TCD ownership pass.
- Done: `opj_tcd_tile.comps` now owns tile components in a `Vec<opj_tcd_tilecomp>`; TCD/T2/T1/J2K call sites take transitional raw pointer views from the vector, and tile free clears the vector instead of freeing a C array.
- Done: TCD selected-component decode state now uses `Vec<bool>` instead of nullable `OPJ_BOOL *`; `whole_tile_decoding` is now a native `bool` and DWT/T1/J2K call sites read it as such.
- Done: TCD tile-component owned-data state now uses a native `bool`; allocation/free and J2K handoff sites use Rust boolean semantics.
- Done: TCD custom MCT encode/decode pointer tables now use temporary `Vec<*mut u8>` storage instead of `opj_malloc`/`opj_free`; component data buffers remain owned by tile components.
- Done: TCD layer-allocation stability flags now use native `bool`, and `opj_tcd_makelayer` returns `bool` for its local callers.
- Done: `opj_image_create0`, `opj_image_create`, `opj_image_tile_create`, and `opj_image_destroy` now use `Box`/drop for the outer `opj_image` object. Image-created component arrays, component sample buffers, and copied ICC buffers are now `Vec` backed; J2K/JP2 paths that directly replace component arrays or transfer buffers still need follow-up ownership passes.
- Done: Image header helpers now use `&opj_image`, `&mut opj_image`, and `&opj_cp` instead of nullable raw image/coding-parameter pointers. Image component-array, component sample-data, and ICC-profile raw views are now typed as `*mut opj_image_comp`, `*mut i32`, and `*mut u8`; remaining J2K coding-parameter storage views keep explicit `c_void` boundary casts until their own ownership pass.
- Done: JP2 palette application (`opj_jp2_apply_pclr`) rebuilds image components with `Vec<opj_image_comp>` and per-component `Vec<i32>` sample buffers instead of malloc/free-managed replacement arrays.
- Done: JP2 image-header box writers (`ihdr`, `bpcc`, `colr`, `cdef`) now return owned `Vec<u8>` buffers, and the JP2H writer table owns those vectors instead of storing/freeing raw heap pointers.
- Done: JP2 image-header writer callbacks now take `&opj_jp2` through a safe `fn(&opj_jp2) -> Vec<u8>` table. IHDR/BPCC/COLR write from reference fields and owned storage; CDEF confines its remaining `jp2_cdef` compatibility pointer read to a checked local block until that color field becomes owned Rust state.
- Done: JP2 `ftyp` box writing now uses a scoped `Vec<u8>` buffer instead of calloc/free.
- Done: JP2 read-header box payload buffering now uses one reusable `Vec<u8>` instead of calloc/realloc/free around each box handler call.
- Done: JP2 palette color sanity-check scratch state now uses `Vec<bool>` instead of a calloc/free-managed integer pointer.
- Done: JP2 object creation/destruction now uses `Box<opj_jp2>`, and JP2 compatibility-list/component arrays are backed by `Vec<u32>` / `Vec<opj_jp2_comps>` instead of malloc/free.
- Done: JP2 `jpip_on` and `ignore_pclr_cmap_cdef` state flags, plus the encoder parameter `jpip_on` source field, now use native `bool`.
- Done: JP2 color ICC profile storage is now owned by `opj_jp2_color.icc_profile_storage`; the raw `icc_profile_buf` field remains a transitional pointer view.
- Done: JP2 CDEF and PCLR/CMAP metadata structs are boxed and own their nested arrays in `Vec` fields; existing raw fields remain transitional pointer views.
- Done: J2K SIZ marker parsing initializes private image component metadata through `comps_storage`, and decode component-subset handoff rebuilds the caller image component vector instead of mallocing a replacement array.
- Done: JP2-to-image ICC profile handoff now copies into `opj_image.icc_profile_storage` so the image owns the buffer it exposes through the transitional raw pointer.
- Done: `opj_cparameters` custom MCT data is backed by `Vec<u8>`; encoder defaults now use an explicit Rust `Default` instead of zeroing a struct that owns heap storage.
- Done: `opj_cparameters` encoder flags (`tile_size_on`, layer-allocation toggles, `irreversible`, `index_on`, `jpwl_epc_on`) and `opj_dparameters` flags (`m_verbose`, `jpwl_correct`) now use native `bool`; J2K setup/profile logic consumes them as predicates.
- Done: Simple OpenJPEG wrapper helpers (`opj_set_*_handler`, `dll_main`, and `opj_set_mct`) now return native `bool` where they are not constrained by the remaining codec dispatch callback layer.
- Done: `opj_codestream_info_v2` creation/destruction now uses `Box`, and default tile component info is backed by `Vec<opj_tccp_info>` instead of calloc/free.
- Done: Outer J2K codec state is now `Box<opj_j2k>` allocated/dropped, allowing J2K structs to own Rust heap fields.
- Done: Decoder selected-component indices are backed by `Vec<u32>` in `opj_j2k_dec`; `opj_j2k_set_decoded_components` uses `Vec<bool>` duplicate tracking instead of calloc/free.
- Done: J2K encoder marker header buffering (`m_header_tile_data`) is backed by `Vec<u8>` in `opj_j2k_enc`; SIZ/COM/COD/COC/QCD/QCC/POC/TLM/MCT/MCC/MCO/CBD writers resize the vector instead of realloc/free.
- Done: J2K encoder tile payload (`m_encoded_tile_data`) and TLM SOT offset buffers are backed by `Vec<u8>` in `opj_j2k_enc`; setup/end/destroy paths clear vectors instead of malloc/free.
- Done: J2K decoder marker header buffering (`m_header_data`) is backed by `Vec<u8>` in `opj_j2k_dec`; main/tile header read paths resize the vector instead of realloc/free.
- Done: J2K POC validation packet coverage and PLT marker write buffers now use scoped `Vec<u32>` / `Vec<u8>` scratch storage instead of malloc/free.
- Done: J2K MCT offset marker parsing now uses scoped `Vec<u32>` scratch storage instead of malloc/free.
- Done: J2K decoder default TCP top-level storage is now `Box<opj_tcp>` allocated/dropped; `opj_j2k_tcp_destroy` still clears nested transitional raw allocations.
- Done: J2K coding parameters now own the COM marker comment bytes in `comment_storage`, and fixed layer-allocation matrices in `m_matrice_storage`; raw fields remain transitional pointer views.
- Done: J2K encoder custom MCT setup now uses scoped `Vec<f32>` scratch storage for matrix inversion instead of malloc/free.
- Done: J2K codestream index outer objects are now `Box<opj_codestream_index>` allocated/dropped; nested marker/tile/tile-part arrays remain transitional raw allocations.
- Done: J2K codestream index main-marker and tile-index arrays are backed by `Vec`; per-tile tile-part index arrays and marker arrays are also `Vec` backed.
- Done: J2K encoder local tile staging in `opj_j2k_encode` now uses `Vec<u8>` instead of realloc/free.
- Done: J2K decoder TLM tile-part table now uses `Vec<opj_j2k_tlm_tile_part_info>` backing storage; raw `m_tile_part_infos` remains a transitional pointer view.
- Done: J2K decoder intersecting tile-part offsets now use `Vec<i64>` backing storage; raw `m_intersecting_tile_parts_offset` remains a transitional pointer view for tile-header traversal.
- Done: J2K PPM marker tables, PPM marker payloads, and merged PPM buffer storage are backed by `Vec`; raw PPM fields remain transitional pointer views during marker merge/traversal.
- Done: J2K coding-parameter tile arrays now use `opj_cp.tcps_storage: Vec<opj_tcp>` for decoder SIZ setup and encoder setup; CP destroy clears the vector instead of freeing the tile array.
- Done: J2K tile-component coding-parameter arrays now use `opj_tcp.tccps_storage: Vec<opj_tccp>` for default TCPs and per-tile TCPs. The default-TCP copy path now clones `opj_tcp` and preserves per-tile TCCP storage instead of byte-copying the whole TCP object.
- Done: Nested TCCP coding arrays (`stepsizes`, `prcw`, `prch`) are backed by `Vec` fields in `opj_tccp`; decoder and encoder setup initialize those vectors, `Clone` repairs pointer views, and the default-TCP-to-tile copy no longer byte-copies TCCP records.
- Done: J2K PPT marker tables, per-marker payloads, and merged PPT buffers are backed by `Vec` fields in `opj_tcp`; read/merge/destroy paths now clear Rust storage instead of allocating/freeing PPT memory manually.
- Done: J2K decoder tile payloads are backed by `opj_tcp.m_data_storage: Vec<u8>`; SOD reading grows the vector instead of malloc/realloc, and TCP data destroy clears the vector.
- Done: TCD tile-component full-tile and window sample buffers now have `Vec<i32>` backing storage; raw `data`/`data_win` fields remain transitional pointer views for T1/DWT/MCT.
- Done: J2K decoded image update paths now allocate and transfer image sample buffers through `opj_image_comp.data_storage`, moving Vec ownership out of TCD tile components instead of handing off raw aligned allocations.
- Done: TCD tile-component resolution arrays now use `Vec<opj_tcd_resolution>` backing storage; the raw `resolutions` field and byte-size field remain transitional views for T1/T2/DWT/J2K traversal.
- Done: PI iterator component arrays and per-component resolution arrays now use `Vec` backing storage; raw `comps`/`resolutions` fields remain transitional views for packet iterator traversal.
- Done: TCD band precinct arrays now use `Vec<opj_tcd_precinct>` backing storage; raw `precincts` and byte-size fields remain transitional views for packet/T1 traversal.
- Done: TCD precinct code-block arrays now use separate `Vec<opj_tcd_cblk_enc>` / `Vec<opj_tcd_cblk_dec>` backing storage, and the old erased `cblks` union view is now a named `TcdCblks` enum (`None`, `Enc`, `Dec`). TCD/T2/T1/DWT code-block traversal selects the expected variant explicitly instead of casting a `c_void` pointer to incompatible block types.
- Done: TCD encoder code-block payload, layer, and pass buffers now use `Vec<u8>`, `Vec<opj_tcd_layer>`, and `Vec<opj_tcd_pass>` backing storage instead of malloc/free. The `data` pointer still intentionally views byte 1 of the owned payload buffer to preserve the translated MQ encoder behavior.
- Done: TCD decoder code-block decoded sample buffers now use `Vec<i32>` backing storage instead of aligned malloc/free; raw `decoded_data` remains a temporary view used by T1 decode.
- Done: TCD decoder segment and chunk descriptor arrays now use `Vec<opj_tcd_seg>` and `Vec<opj_tcd_seg_data_chunk>` backing storage; T2 packet parsing grows those vectors instead of reallocating.
- Done: TCD tile-info rate-allocation thresholds are backed by `Vec<f64>` in `opj_tile_info` instead of malloc/free.
- Done: DWT 5/3 integer transform scratch buffers now use `Vec<i32>` backing storage. Threaded encode/decode jobs are boxed Rust values, and raw `dwt_local.mem` remains a transitional view.
- Done: DWT 9/7 wavelet scratch buffers now use `Vec<opj_v8_t>` backing storage. Threaded decode jobs are boxed Rust values, and raw `v8dwt_local.wavelet` remains a transitional view.
- Done: PI decode/encode initialization now uses `Vec<u32>` and `Vec<*mut u32>` for temporary encoding-parameter tables, and iterator `include` bitmaps are backed by `Vec<i16>` instead of malloc/calloc/free.
- Done: J2K COD/COC/QCD/QCC marker payload helpers now take concrete `*mut opj_j2k` pointers; transitional marker entry points cast once at their boundary while typed encoder paths pass the codec pointer directly.
- Done: J2K encoder quality-layer allocation state now uses a native `QualityLayerAllocationStrategy` enum, and tile-part enablement is stored as `bool`; TCD/T2/PI consumers now use enum comparisons and boolean predicates directly.
- Done: J2K MCC irreversibility state now uses a native `bool`; marker writing preserves the original inverted codestream bit semantics without integer boolean storage.
- Done: TCP marker-presence flags (`cod`, `ppt`, `poc`) now use native `bool`; J2K/T2/PI setup, marker parsing, and packet iteration paths now test those flags as predicates.
- Done: TCCP coding-array raw views (`stepsizes`, `prcw`, `prch`) now use typed pointers backed by their existing `Vec` storage instead of `OpjStubField`; J2K/TCD/PI call sites use the typed views directly.
- Done: J2K MCT element and array tag storage now uses `u8` codestream tag bytes instead of pointer-sized placeholder fields; richer named enums remain a later semantic cleanup.
- Done: CP PPM marker-present state now uses native `bool`; J2K marker merge and T2 packet header selection paths consume it as a predicate.
- Done: MCT custom encode/decode temporary buffers now use scoped `Vec<i32>` / `Vec<f32>` storage instead of malloc/free.
- Done: matrix inversion scratch storage now uses scoped `Vec<u32>` and `Vec<f32>` buffers instead of packing permutations and temporary float rows into one malloc/free block.
- Done: stream status raw constants were replaced with `StreamStatusFlag` and `StreamStatus`.
- Done: `Stream` owns its internal buffer as a `Vec<u8>` and the stream object is `Box` allocated. The cursor is still a raw pointer.
- Done: `opj_free` and `opj_aligned_free` are no-op transitional functions, per the current break-first refactor strategy.
- Done: TGT node parent links are now `Option<usize>` indices into the owned node vector instead of raw self-referential pointers.
- Done: TGT create/init manager parameters are typed as `*mut event::opj_event_mgr`; TCD casts only at the remaining transitional manager boundary.
- Done: Legacy `opj_codec.rs` scaffold no longer stores `OpjStubField`; its codec dispatch storage is a Rust enum placeholder and event manager storage uses `event::opj_event_mgr`.
- Done: Sparse-array creation now returns `Option<Box<opj_sparse_array_int32>>`, sparse-array read/write take `&mut opj_sparse_array_int32` plus native `bool` flags, the destructor-style free function is removed, and DWT partial decode owns the boxed sparse array directly instead of null-checking/freeing a raw pointer.
- Done: J2K/JP2 procedure-list fields now store `Option<opj_procedure_list>` directly instead of raw owning pointers. Procedure-list create returns the Rust value, destroy is gone, add/clear/exec take mutable references, and setup no longer carries impossible allocation-failure branches for those lists.
- Done: TCD precinct tag-tree fields now own `Option<Box<opj_tgt_tree>>`; TGT create returns `Option<Box<_>>`, init/reset/setvalue/encode/decode take mutable references, the destroy function is gone, and T2 borrows tag trees directly during packet encode/decode.
- Done: The transitional `opj_malloc` Rust module is removed after all translated Rust call sites were moved to owned standard-library storage. The unused procedure-list count/first-pointer accessors were also removed.
- Done: BIO now borrows packet/header bytes as `&mut [u8]` through a lifetime-bearing `Bio`/`BioBuffer` instead of storing start/end/current raw pointers; T2 performs the remaining null checks at the raw packet boundary.
- Done: `OPJ_BYTE` was replaced with native `u8` throughout the translated Rust core and the duplicate alias was removed.
- Done: The duplicate primitive aliases were replaced mechanically with native Rust primitives (`u8`, `i8`, `u16`, `i16`, `u32`, `i32`, `u64`, `i64`, `f32`, `f64`, `usize`) and removed from `mod.rs`.
- Done: Small semantic `OPJ_BOOL` boundaries in MCT custom transforms, MQC bypass termination, and DWT encode/deinterleave function pointers now use native `bool`.
- Done: PI iterator `first` state now uses native `bool`; packet iterator functions still return translated integer status for a later API slice.
- Done: PI packet iterator functions and dispatcher now return native `bool`; T2 packet loops consume them as predicates.
- Done: PI packet iterator functions and dispatcher now take `&mut PiIterator` instead of a nullable raw iterator pointer. The `bool` return is intentionally kept as an iterator predicate; remaining `unsafe` is motivated by the iterator's raw component/resolution/include views into backing vectors.
- Done: HT decode warning-once state and stripe-causal local state now use native `bool`; the HT decode entry point still returns translated integer status for a later API slice.
- Done: The active `OPJ_BOOL` alias was removed from `mod.rs`; remaining `OPJ_BOOL` text is now C-provenance comments.
- Done: OpenJPEG public wrapper and dispatch callback boolean surfaces now use native `bool`, including codec setup/decode/encode/tile wrapper returns and the tile-header `should_go_on` out pointer.
- Done: JP2 box/header parser callbacks now return native `bool`; `opj_jp2_read_boxhdr`, `opj_jp2_read_boxhdr_char`, color validation/application helpers, codec decode/encode dispatch surfaces, and procedure-list execution are consumed as predicates at their direct call sites.
- Done: J2K/JP2 procedure-list storage now holds typed Rust function pointers instead of pointer-sized callback addresses; procedure execution no longer transmutes queued callbacks.
- Done: Procedure lists are now generic over their owning codec object (`opj_j2k` or `opj_jp2`), so registered callbacks and exec loops receive typed codec/stream/event-manager pointers instead of `OpjStubField` object slots.
- Done: `opj_j2k_exec` now returns native `bool` like `opj_jp2_exec`, and its direct callers consume it as a predicate instead of comparing translated integer status.
- Done: Main J2K object fields for private image, output image, decoder default TCP, and codestream index now use concrete pointer types (`*mut opj_image`, `*mut opj_tcp`, `*mut opj_codestream_index`) instead of erased `c_void` storage; setup/destroy/dump/decode paths no longer cast those fields back at each use.
- Done: Image color space now uses a named `opj_color_space` enum instead of `OpjStubField`; image constructors/copying and JP2 enum-CS mapping consume enum variants directly. The inert `dll_main` platform stub also uses pointer/u32 parameter types instead of placeholder fields.
- Done: POC tile progression bounds (`tx0`, `tx1`, `ty0`, `ty1`) now use native `u32`; PI progression setup and traversal no longer cast those bounds through `OpjStubField`.
- Done: `OPJ_PROG_ORDER` is now represented by a named `opj_prog_order` enum across encoder parameters, POC records, TCP state, PI dispatch, T2 checks, and J2K marker parse/write paths; duplicated raw `OPJ_*` progression constants were removed from those modules.
- Done: T2 packet encode mode is now represented by `opj_t2_mode` instead of raw `THRESH_CALC`/`FINAL_PASS` placeholders; TCD callers, PI update logic, and T2 packet writing use explicit enum variants.
- Done: Thread-pool worker startup now passes `*mut WorkerThread` directly, and the internal worker job queue returns `Option<WorkerThreadJob>` instead of boxing jobs into pointer-sized integer placeholders.
- Done: Dead C-layout thread scaffold structs (`opj_thread_t`, `opj_thread_pool_t`, TLS/job-list stand-ins, and platform mutex/condition variants) were removed from the active Rust thread module.
- Done: Thread condition-variable handles now use `CondHandle = Option<NonNull<RustCond>>` instead of `OpjStubField`, matching the earlier typed mutex handle conversion.
- Done: Thread-pool job payloads now use a typed `ThreadJobPayload` enum for T1 and DWT jobs; T1/DWT processors consume boxed Rust jobs directly instead of casting `OpjStubField` through `Box::from_raw`.
- Done: Thread TLS storage is now specialized to the only live TLS payload, `*mut opj_t1`; the generic `void *` value list, destructor callback field, and `opj_t1_destroy_wrapper` compatibility shim were removed.
- Done: J2K decoder marker handler dispatch now stores typed Rust function pointers in `opj_dec_memory_marker_handler`; header parsing calls handlers directly without `OpjFnPtr`, `mem::transmute`, or `OpjStubField` handler argument shuttling.
- Done: Local J2K SOC/SOD reader helpers now take concrete J2K/stream/event-manager pointers, so header and tile-header decode paths no longer erase those calls through `OpjStubField`.
- Done: Local J2K image-dimension and decoded-data move helpers now take concrete J2K/image/event-manager pointers and return native `bool`; decode and decode-area paths consume them as predicates instead of recasting erased arguments.
- Done: J2K decoded-component selection and decode-area setup now use concrete J2K/image/component-index/event-manager pointers and native `bool`; JP2 remains the temporary erased codec-dispatch adapter for those callbacks.
- Done: J2K codestream decode and single-tile decode entry points now take concrete J2K/stream/image/event-manager pointers and return native `bool`; JP2 adapts those calls at the current codec-dispatch edge.
- Done: J2K read-header/end-decompress lifecycle entry points now use concrete J2K/stream/image/event-manager pointers and native `bool`; JP2 adapts those calls at the current codec-dispatch edge.
- Done: J2K decoded-resolution-factor setup now returns native `bool`; JP2 remains the temporary integer-status adapter for that callback.
- Done: J2K tile-header and tile-data decode entry points now take concrete J2K/stream/output-buffer/status-output pointers and return native `bool`; internal J2K decode loops and JP2 adapters call them without erasing arguments through `OpjStubField`.
- Done: J2K compression entry points (`opj_j2k_start_compress`, `opj_j2k_encode`, `opj_j2k_end_compress`, and `opj_j2k_write_tile`) plus local pre/post tile write helpers now take concrete J2K/stream/image/event-manager pointers and return native `bool`; JP2 adapts them at its current callback edge.
- Done: J2K dump helpers now use concrete J2K/image/component/TCP pointers and a raw `*mut c_void` output stream instead of `OpjStubField` object placeholders; JP2 adapts only at its public dump wrapper.
- Done: J2K codestream info/index getters now return typed OpenJPEG codestream pointers and take concrete J2K pointers; JP2 adapts only at the codec dispatch boundary.
- Done: J2K COC/QCC compare/write helpers now take concrete J2K pointers through their local in-memory emitters, removing the last J2K self-casts through `OpjStubField` in that marker-writing cluster.
- Done: J2K tile-part writing helpers (`opj_j2k_write_sod`, `opj_j2k_write_first_tile_part`, and `opj_j2k_write_all_tile_parts`) now carry concrete J2K/TCD/stream/event-manager pointers instead of erasing them through `OpjStubField`.
- Done: J2K encoder setup and tile-part-count calculation now take concrete J2K/coding-parameters/image/event-manager pointers; JP2 passes typed values at the encoder setup boundary.
- Done: J2K tile-part-count correction and small no-op dump/URL stubs now use concrete stream/event-manager/TCD/image/output pointer types instead of `OpjStubField`.
- Done: JP2 header-handler lookup now returns typed `Option<&'static opj_jp2_header_handler>` references instead of pointer-sized sentinel values; JP2 box dispatch consumes missing handlers as `None`.
- Done: PPM/PPT marker arrays now expose typed `*mut opj_ppx_struct` views, and marker payload records (`opj_ppx_struct.m_data`) expose typed `*mut u8` byte views backed by their existing vectors instead of erasing marker state through `c_void`.
- Done: Decoder tile payload storage (`opj_tcp.m_data`) now exposes a typed `*mut u8` view backed by `m_data_storage`, so SOD reading and TCD tile decode no longer recast that payload from `c_void`.
- Done: MCT marker payload storage (`opj_mct_data.m_data`) now exposes a typed `*mut u8` byte view backed by `m_data_storage`; MCT numeric conversion helpers are now the only remaining erased boundary for interpreting those bytes as typed elements.
- Done: J2K decoder metadata arrays now expose typed raw views over their existing vector storage: TLM tile-part info records as `*mut opj_j2k_tlm_tile_part_info`, selected component indices as `*mut u32`, and intersecting tile-part offsets as `*mut i64`.
- Done: PPM/PPT merged packet-header byte buffers now expose typed `*mut u8` cursors (`ppm_data`, `ppm_data_current`, `ppm_buffer`, `ppm_data_first`, `ppt_data`, and `ppt_buffer`), and T2 packet-header parsing no longer casts those cursor fields through erased pointer types.
- Done: CIO read-only stream accessors now take `&Stream`, and stream skip/seek/flush boundaries plus their internal dispatch slots now take `&mut Stream` instead of nullable raw stream pointers.
- Done: Dead BIO lifecycle shims (`opj_bio_create`/`opj_bio_destroy`) were removed; `Bio` is a plain Rust value with borrowed byte-slice state.
- Done: The unused `opj_stream_destroy` shim was removed. Transitional legacy user-data cleanup now lives on `Drop` for `Stream`, so ordinary `Box` ownership performs cleanup.
- Done: `opj_stream_private` was renamed to `Stream`, the unused `opj_bio` alias was removed, and stream setter functions were cleaned into direct Rust-style assignments without translated temporary variables, pointless early returns, or unnecessary `unsafe`.
- Done: BIO packet/header operations are now safe functions, and default-plus-init construction was replaced with `Bio::encoder(&mut [u8])` / `Bio::decoder(&mut [u8])` at the T2 packet header call sites.
- Done: Default event-handler installation no longer carries an unnecessary `unsafe` function boundary.
- Done: Legacy C event callback storage (`opj_msg_callback`, user-data callback pairs, and `EventHandler::CCallback`) was removed; event handlers are now Rust closures, and OpenJPEG event-handler setter wrappers are safe direct assignments.
- Done: Pure utility modules `opj_intmath`, `opj_includes`, and `opj_clock` had translated `unsafe` residue removed; their functions are now safe because they do not dereference raw pointers or call unsafe APIs.
- Done: Tag-tree operations in `tgt.rs` are now safe functions over `&mut TgtTree`/`&mut Bio`; create/init use `Result<_, TgtError>` for invalid empty-tree geometry instead of translating failure as `Option`/`bool`.
- Done: T2 packet-header code helpers (`opj_t2_putcommacode`, `opj_t2_getcommacode`, `opj_t2_putnumpasses`, `opj_t2_getnumpasses`) are now safe `Bio`-based functions, and `opj_t2_getnumpasses` no longer uses translated early returns.
- Done: Sparse-array construction and region validation are now safe; construction returns `Result<Box<SparseArrayInt32>, SparseArrayError>`, and sparse-array read/write return `Result<(), SparseArrayError>` because false was error signaling. The read/write functions remain `unsafe` only because their DWT-facing buffer parameters are still raw strided pointers.
- Done: Sparse-array raw-buffer functions now carry explicit safety contracts for their strided `i32` buffers, and duplicated translated copy branches in the read/write core were collapsed into one loop. Remaining `unsafe` in `sparse_array.rs` is limited to the DWT-facing strided raw buffer boundary.
- Done: Fixed MCT color transform functions now take mutable slices and are safe; MCT norm accessors return static slice references, and norm calculation takes slices. Custom MCT encode/decode now return `Result<(), MctError>` for zero-component error signaling, while remaining `unsafe` is limited to raw matrix bytes and component-pointer arrays at the transitional TCD boundary.
- Done: Image constructors now return owned `Box<opj_image>` values from component-parameter slices, with `opj_image_create` using `Result<_, ImageError>` for component data-size overflow instead of null. Image header update/copy are safe and operate on `comps_storage`/ICC `Vec` ownership; the only remaining `unsafe` in `image.rs` is the raw-pointer compatibility drop function, documented with its `Box::from_raw` safety requirement.
- Done: Event handler dispatch now takes `&CStr` and is safe after the raw C string has been validated. Dead translated integer-formatting helpers (`i2a`/`itoa`) were removed, direct OpenJPEG event emissions now use `c"..."` literals, and the only remaining `unsafe` in `event.rs` is the raw-pointer `opj_event_msg` adapter with a documented C-string/EventManager safety contract.
- Done: The destructor-shaped `opj_image_destroy` compatibility wrapper was removed. `image.rs` now has no unsafe functions; remaining image drops happen directly at J2K's raw ownership fields with explicit null checks until those fields become `Option<Box<opj_image>>`.
- Done: No-argument OpenJPEG platform/file placeholder stubs (`opj_*_from_file`, `opj_close_from_file`, and `dll_main`) are safe functions now; they do not touch raw state or call unsafe APIs.
- Done: BIO bounded-buffer failures now use `Result` via `BioError` instead of boolean status. BIO bit read/write/flush/align APIs propagate buffer exhaustion, TGT encode/decode returns `Result`, and T2 packet header encode/decode converts those errors only at its current outer `bool` boundary.
- Done: Custom MCT encode/decode APIs now take matrix slices plus per-component mutable sample slices instead of raw byte buffers and component pointer tables. `mct.rs` now has no unsafe functions; TCD builds those slices at the remaining tile-component/TCP raw storage boundary.
- Done: The TCD empty-band predicate now takes `&opj_tcd_band` and is safe; T1/T2/TCD traversal code borrows bands at the existing raw-array boundary. The pure J2K `compare_off_t` comparator is also safe now.
- Done: OpenJPEG default-parameter setters now take `&mut opj_dparameters` / `&mut opj_cparameters` instead of nullable raw pointers. Decoder defaults and `opj_tccp_info` defaults use explicit Rust initialization instead of `ptr::write_bytes` or `mem::zeroed`.
- Done: OpenJPEG decoder setup now takes `&opj_dparameters` through the wrapper, JP2, and J2K setup path instead of a nullable raw parameter pointer. `opj_codec_set_threads` and `opj_setup_decoder` now return `Result<(), OpenJpegError>` at the wrapper layer instead of translated boolean error status.
- Done: OpenJPEG encoder setup now takes `&mut opj_cparameters` and `&opj_image` through the wrapper, JP2, and J2K setup path instead of nullable raw parameter/image pointers. Mutable parameters are intentional because the encoder setup/profile logic adjusts cinema/IMF defaults; failed setup is represented as `OpenJpegError::EncoderSetupFailed` at the wrapper boundary.
- Done: CIO stream read/write data entry points now take `&mut Stream` instead of nullable raw stream pointers. `opj_stream_flush` now returns `Result<(), StreamError>` instead of error-signaling `bool`, and the touched stream functions document why they remain `unsafe` while legacy callbacks and raw cursor fields are still present.
- Done: CIO stream seek functions (`opj_stream_read_seek`, `opj_stream_write_seek`, and dispatcher `opj_stream_seek`) now return `Result<(), StreamError>` instead of error-signaling `bool`; JP2/J2K callers use `.is_err()` where failure aborts and explicit `let _ =` where translated size-backpatch helpers intentionally ignore the result.
- Done: CIO stream skip functions (`opj_stream_read_skip`, `opj_stream_write_skip`, and dispatcher `opj_stream_skip`) now return `Result<StreamSkip, StreamError>` instead of byte-count-or-`-1`; errors preserve partial skip counts and JP2/J2K exact-skip checks compare the typed byte count.
- Done: `opj_stream_set_read_function` has been explicitly cleaned to a direct `&mut Stream` setter with a `StreamMode::Input` guard. The old translated shape with an extra stream local and a pointless `return` is the concrete cleanup anti-pattern to remove from similar setters.
- Done: `opj_intmath.rs` now uses standard Rust numeric APIs for unsigned saturating add and checked floor-log operations instead of translated bit tricks and hand-rolled loops.
- Done: `invert.rs` no longer wildcard-imports the parent module, uses `usize` dimensions and permutation indices in its Rust API, and uses standard `f32::abs` pivot scoring instead of translated manual absolute-value logic.
- Done: Thread-pool submit/wait/count APIs now take `Option<&mut RustThreadPool>` / `Option<&RustThreadPool>` instead of nullable raw pool pointers; DWT/T1/TCD call sites convert transitional raw fields at the boundary, and direct single-threaded job execution is the only remaining unsafe callback call inside submit.
- Done: OpenJPEG decoder wrapper setup functions (`opj_codec_set_threads`, `opj_setup_decoder`, and `opj_decoder_set_strict_mode`) are now safe reference-based APIs; strict-mode failure is represented as `Result<(), OpenJpegError>` instead of boolean error status, with raw codec payload calls contained in documented internal unsafe blocks.
- Done: OpenJPEG encoder setup is now a safe reference-based wrapper returning `Result<(), OpenJpegError>`, with raw J2K/JP2 payload calls contained in documented internal unsafe blocks. Infallible event-handler setters now return `()` instead of always-true boolean status.
- Done: OpenJPEG compression lifecycle wrappers (`opj_start_compress`, `opj_encode`, `opj_end_compress`, and `opj_end_decompress`) now take `&mut Stream`/`&mut opj_image` references and return `Result<(), OpenJpegError>` instead of nullable stream pointers and boolean error status. Encoder extra-options setup now returns `Result` and represents the nullable C string array as `Option<NonNull<*const i8>>`.
- Done: OpenJPEG codec destroy/dump wrappers are now safe APIs with documented internal unsafe payload calls. Codestream info/index getters return `Option<NonNull<_>>`, and their destroy wrappers consume non-null owning handles instead of accepting nullable double pointers and nulling caller storage.
- Done: OpenJPEG `opj_set_mct` now takes `&mut opj_cparameters` plus typed matrix/DC-shift slices and returns `Result<(), OpenJpegError>` with checked size arithmetic while preserving the byte-packed MCT storage layout. `opj_write_tile` now takes `&mut [u8]` and `&mut Stream`, checks the data length before converting to `u32`, and returns `Result` instead of nullable data/stream pointers plus boolean status.
- Done: OpenJPEG decoder wrappers for decoded-component selection, resolution-factor setup, full-image decode, decode-area setup, tile-data decode, and decoded-tile retrieval now use slices/references plus `Result<(), OpenJpegError>` instead of nullable data/image/stream pointers and boolean error status. Remaining raw calls are contained in documented internal unsafe blocks at the J2K/JP2 boundary.
- Done: OpenJPEG header wrappers now return structured Rust values instead of writing through output pointers: `opj_read_header` returns `Result<Option<NonNull<opj_image>>, OpenJpegError>`, and `opj_read_tile_header` returns `Result<TileHeader, OpenJpegError>`. Their remaining raw calls are contained in documented internal unsafe blocks at the J2K/JP2 boundary.
- Done: `t2.rs` no longer imports the whole core namespace; it imports only the packet-coding sibling modules it uses. Remaining public unsafe T2 packet entry points now document their raw TCD/J2K/PI state and packet-buffer invariants.
- Done: `openjpeg.rs` no longer imports the whole core namespace; after the wrapper cleanup it imports only `cio`, `event`, `j2k`, and `jp2`.
- Done: `ht_dec.rs` no longer imports the whole core namespace; it imports only `event`, `t1`, `tcd`, and `thread`, matching its remaining HT decoder boundary dependencies.
- Done: CIO stream read/write data functions now return `Result<usize, StreamError>` instead of using `usize::MAX` as an EOF/error sentinel. JP2/J2K exact-byte read/write checks compare `Ok(n)`, while translated JPIP placeholder writers explicitly discard ignored write results with `let _ =`.
- Done: CIO stale pointer-copy import was removed after stream data paths moved to slice copying. Remaining `unsafe` in `cio.rs` is now documented at the stream operations and `Drop` user-data callback boundary, where legacy callbacks and raw cursor fields still require a safety contract.
- Done: Thread-pool job submission now returns `Result<(), ThreadError>` instead of an error-signaling `bool`; existing DWT/T1 callers intentionally discard the transitional result with `let _ =`, and raw thread/pool ownership boundaries now carry explicit safety contracts.
- Done: `opj_intmath.rs` had its translated branchy min/max/clamp/saturating/absolute-value helpers cleaned to native Rust operations, and the unused broad module import was removed.
- Done: Tiny safe utility modules `opj_clock.rs` and `opj_includes.rs` no longer carry unused translated `use super::*` imports.
- Done: Safe low-level BIO/TGT modules no longer import the whole core namespace; `bio.rs` has no sibling imports, and `tgt.rs` imports only the sibling `bio` module it uses.
- Done: `function_list.rs` now imports only `cio`/`event`, and its remaining unsafe procedure callback type is documented as the current raw J2K/JP2 callback boundary. `event.rs` also no longer carries an unused broad core import.
- Done: `mct.rs` now imports only `opj_intmath` and no longer carries dead duplicate line-suffixed encode/decode functions; `image.rs` imports only the sibling modules it uses.
- Done: `thread.rs` no longer imports the full core namespace; it now imports only the sibling DWT/T1 job payload modules it references.
- Done: `sparse_array.rs` now imports only `opj_intmath`, and sparse-array construction uses expression-style `Result` flow instead of translated early returns. Remaining unsafe is still restricted to documented raw strided DWT buffer access.
- Done: `mqc.rs` no longer carries an unused full-core import, and each remaining unsafe MQ coder entry point now documents the raw byte-buffer/cursor invariant that still prevents making the module safe.
- Done: `cio.rs` now imports only `event`, and float/double byte-order helpers use Rust endian byte conversions directly instead of translated byte-reversal loops.
- Done: `pi.rs` now imports only the sibling modules it uses, and packet-progression iterator entry points document the raw iterator/component/resolution/include view invariant that still requires unsafe.
- Still open: larger codec/J2K/JP2/TCD APIs still have many translated integer status returns that should become `bool` or richer `Result` types where they are not numeric counts or byte sizes.
- Still open: converting stream callback design into a trait/object model.
- Still open: replacing nullable raw pointer parameters with references and `Option`.
- Still open: removing the transitional `opj_*` type aliases and `OpjStubField` boundaries.
- Still open: systematic per-file cleanup of translated C control-flow residue: throwaway local aliases, unnecessary `unsafe`, no-op returns, null-check branches made impossible by references/owned values, and destructor-shaped wrappers that only call `drop`.

## Ground Rules

- Do not keep `OpjStubField` as a long-term boundary type.
- Replace pointer ownership with `Vec<T>`, `Box<T>`, `Option<Box<T>>`, `Option<Vec<T>>`, slices, and references.
- Replace nullable non-owning pointers with `Option<&T>` / `Option<&mut T>`.
- Replace output pointer parameters with return values or small result structs.
- Replace integer booleans with `bool`.
- Replace bitflag integers with enums or flag newtypes, depending on whether values can combine.
- Remove destructor-style functions once ownership is represented by Rust values.
- Clean code after each ownership/signature break instead of preserving C residue: remove needless local aliases, convert no-op early returns to direct predicates or typed errors, and drop `unsafe` from functions whose signatures no longer require unsafe operations. Treat setter functions with a temporary alias plus trailing `return` as unfinished even if their signatures are already reference-based.
- Treat cleanup as part of every file pass, not a final polish phase. A file counts as touched for this refactor only after obvious C residue has been removed or explicitly documented as still necessary.
- Use `opj_stream_set_read_function` as the style baseline for setter cleanup: direct assignment to the owning field, no throwaway local variable, no pointless `return`, no `unsafe` when only assigning a safe Rust value.
- Keep direct, auditable control flow inside original functions while the refactor is unstable. Do not hide meaningful codec logic in generic helpers.
- After each slice, run `cargo check --lib`. Do not require CCC parity during idiomatic refactor; CCC was for translation audit, not Rust API shape.

## Cleanup Discipline

- Every pointer-to-reference change must be followed immediately by local cleanup in the changed functions: remove impossible null checks, dummy aliases like `let l_stream = stream`, needless temporary status variables, and trailing `return` statements.
- Cleaning is required work, not cosmetic follow-up. For each file pass, scan touched functions for translated control-flow residue such as `if { return ... } else { ... }`, one-use locals introduced only to mimic C variable names, and setters that can be a guarded field assignment.
- Setter-style functions should look like the current `opj_stream_set_read_function`: accept the owning value by reference, apply the condition directly if one is semantically required, and assign the field without an intermediate variable.
- Specifically reject the translated setter shape that `opj_stream_set_read_function` used to have: `let l_stream = stream; if ... { ...; return; }`. After a setter takes a Rust reference, a trailing `return` and one-use alias are cleanup blockers, not harmless style differences.
- Functions returning `bool` should be reviewed at the same time as cleanup. Keep `bool` for predicates; use `Result<(), Error>` when `false` is an error path rather than a negative answer.
- Remaining `unsafe` blocks/functions must have a concrete reason: raw pointer dereference, FFI call, or reconstruction of ownership with `Box::from_raw`. If a function only moves Rust values or assigns fields, make it safe during the cleanup pass.

## First Break: Core Primitive Types

- Replace `OPJ_BOOL = i32` with `bool`.
  - Convert `0`/`1` returns to `false`/`true`.
  - Convert integer fields that are logical flags only after checking they are not bitfields.
  - Good early targets: `event`, `cio` stream mode, `bio`, `function_list`, `image`, `tgt`, `sparse_array`.
- Remove aliases that only duplicate Rust primitives:
  - Done: `OPJ_BYTE` -> `u8`.
  - Done: `OPJ_UINT8` -> `u8`.
  - Done: `OPJ_INT8` -> `i8`.
  - Done: `OPJ_UINT16` -> `u16`.
  - Done: `OPJ_INT16` -> `i16`.
  - Done: `OPJ_UINT32` -> `u32` initially; later consider `usize` only for counts and indices.
  - Done: `OPJ_INT32` -> `i32` initially; later consider `isize` only for offsets into native slices.
  - Done: `OPJ_SIZE_T` -> `usize`.
  - Done: `OPJ_OFF_T` -> `i64`; later consider a named `StreamOffset`.
- Keep numeric typedefs as a temporary compatibility layer only where a large module is not yet touched.

## Events

Replace `EVT_*` constants with:

```rust
pub enum EventKind {
    Error,
    Warning,
    Info,
}
```

Replace `opj_event_mgr` with a Rust event sink:

```rust
pub struct EventManager {
    error: Option<Box<dyn FnMut(&str)>>,
    warning: Option<Box<dyn FnMut(&str)>>,
    info: Option<Box<dyn FnMut(&str)>>,
}
```

Practical notes:

- `opj_event_msg` should become a method like `event_mgr.emit(EventKind::Error, "...")`.
- Null `opj_event_mgr *` currently means "no callback"; model this as `Option<&mut EventManager>`.
- Static C string messages can become `&'static str`.
- Later, introduce formatted Rust messages where C varargs were previously flattened.

## Procedure Lists

Replace `opj_procedure_list` and raw procedure pointers with a typed procedure pipeline.

Likely shape:

```rust
pub struct ProcedureList<C> {
    procedures: Vec<fn(&mut C, &mut EventManager) -> bool>,
}
```

For J2K/JP2, use distinct lists rather than a single void-pointer list:

- `ProcedureList<J2k>`
- `ProcedureList<Jp2>`

Nullability:

- The list itself should not be nullable after construction.
- Empty procedure lists are `Vec::new()`.
- `clear` becomes `procedures.clear()`.
- Destroy disappears.

## BIO

`opj_bio` should become a named enum or a mode-bearing struct. It is not exactly "owns a `Vec<u8>`" in all cases: today it is initialized over a caller-provided byte span and writes back into that buffer. For idiomatic Rust there are two good options.

Preferred shape:

```rust
pub enum Bio<'a> {
    Encoder(BitIo<'a>),
    Decoder(BitIo<'a>),
}

pub struct BitIo<'a> {
    data: &'a mut [u8],
    pos: usize,
    buf: u32,
    ct: u32,
}
```

Alternative for ownership-heavy call sites:

```rust
pub enum Bio {
    Encoder { data: Vec<u8>, pos: usize, buf: u32, ct: u32 },
    Decoder { data: Vec<u8>, pos: usize, buf: u32, ct: u32 },
}
```

Recommendation:

- Start with borrowed slices because packet/header code often operates on slices owned elsewhere.
- Use `Vec<u8>` only for functions that truly allocate buffers.
- Replace `opj_bio_create/init/destroy` with constructors: `Bio::encoder(&mut [u8])` and `Bio::decoder(&mut [u8])`.
- `opj_bio_byteout` / `bytein` return `bool`.
- Out-of-bounds is not nullability; it is `false` or `Result`.

## Streams

`opj_stream_private` should not be an enum by itself. It represents buffered I/O around pluggable read/write/skip/seek behavior. The idiomatic replacement should be trait-based, with enum wrappers only for concrete in-memory/file streams.

Recommended shape:

```rust
pub trait OpjStream {
    fn read(&mut self, dst: &mut [u8]) -> StreamResult<usize>;
    fn write(&mut self, src: &[u8]) -> StreamResult<usize>;
    fn skip(&mut self, amount: i64) -> StreamResult<i64>;
    fn seek(&mut self, offset: i64) -> StreamResult<()>;
    fn len(&self) -> Option<u64>;
}

pub struct BufferedStream<S> {
    inner: S,
    buffer: Vec<u8>,
    pos: usize,
    bytes_in_buffer: usize,
    byte_offset: i64,
    status: StreamStatus,
}
```

`OPJ_STREAM_STATUS_*`:

- This is a bitmask today because input/output/end/error can be combined.
- Replace with either:
  - `bitflags::bitflags!` if adding the `bitflags` crate is acceptable, or
  - a local newtype `StreamStatus { input: bool, output: bool, end: bool, error: bool }`.
- Do not use a simple enum unless input/output/end/error become mutually exclusive. They are not currently exclusive.

Nullability:

- `m_read_fn`, `m_write_fn`, `m_skip_fn`, `m_seek_fn` are optional capabilities: use trait methods returning `Unsupported` or split traits (`ReadStream`, `WriteStream`, `SeekStream`).
- `m_user_data` plus callback pointers should disappear in favor of owned `inner: S` or `Box<dyn OpjStream>`.
- `p_stream: *mut opj_stream_private` should become `&mut BufferedStream<...>` or `&mut dyn OpjStream`.
- `opj_stream_default_create` becomes constructors for an in-memory stream and, later, file-backed streams.

## Allocation And Free

Temporary break step:

- Done: the transitional `opj_malloc` module has been deleted from the Rust crate. Continue translating future allocation sites directly to owned Rust data.

Replacement map:

- `opj_malloc` for scalar structs -> `Box<T>` or direct value fields.
- `opj_calloc(n, size_of::<T>())` -> `vec![T::default(); n]` or `Vec::with_capacity` followed by explicit initialization.
- `opj_realloc` for arrays -> `Vec<T>::resize`, `reserve`, or `push`.
- Raw byte buffers -> `Vec<u8>`.
- Image sample buffers -> `Vec<i32>`.
- Transform buffers -> `Vec<i32>`, `Vec<u32>`, or aligned wrapper when alignment matters.
- Destroy functions -> `Drop` or removal.

`opj_aligned_32_malloc` replacement:

- Prefer plain `Vec<T>` first for correctness. Rust allocation alignment for `Vec<i32>` is enough for scalar Rust code.
- If a remaining algorithm really requires 32-byte alignment, use a local owning type:

```rust
pub struct AlignedVec<T, const ALIGN: usize> {
    ptr: NonNull<T>,
    len: usize,
    cap: usize,
}
```

- Only introduce `AlignedVec` after proving plain `Vec<T>` is insufficient. Current SIMD-specific C paths have mostly scalar Rust equivalents, so 32-byte alignment is probably not needed for correctness.

## Nullability Analysis

Treat raw pointers in four buckets:

1. Owned nullable allocations.
   - Examples: image component data, ICC profile buffers, codestream marker arrays, tile arrays, packet arrays, J2K/TCD/JP2 nested allocations.
   - Rust shape: `Option<Vec<T>>`, `Option<Box<T>>`, or just `Vec<T>` when empty is valid.

2. Borrowed required arguments.
   - Examples: most `p_j2k`, `p_tcp`, `p_tcd`, `p_stream`, `p_manager` after setup procedures; many functions debug-assert non-null.
   - Rust shape: `&T` / `&mut T`.

3. Borrowed optional arguments.
   - Examples: event manager, codestream info output, optional marker info, optional decoded component index list, optional stream callbacks in current code.
   - Rust shape: `Option<&T>` / `Option<&mut T>` or `Option<&[T]>`.

4. C out-parameters.
   - Examples: read header image pointer, tile index/data-size/tile bounds, POC/encoding parameter accumulators, boolean "go on", data written.
   - Rust shape: return tuple or named result struct.

Initial high-confidence conversions:

- `event::opj_event_msg(p_event_mgr: *mut opj_event_mgr)` -> `Option<&mut EventManager>`.
- `bio` functions -> `&mut Bio`.
- `cio` stream functions -> `&mut dyn OpjStream` or `&mut BufferedStream<S>`.
- `function_list` procedures -> `&mut ProcedureList<C>`.
- `image.comps` -> `Vec<ImageComp>`.
- `image_comp.data` -> `Option<Vec<i32>>` while decode partial-window logic is still being refactored; later split owned data from borrowed windows.
- `pi.comps`, `pi.include`, `pi_resolution` arrays -> `Vec<PiComp>`, `Vec<i16>`, `Vec<PiResolution>`.
- `tgt.nodes` and `parent` pointer -> `Vec<TgtNode>` plus parent index `Option<usize>`.

Pointers that need careful ownership review before conversion:

- `tcd_tilecomp.data` and `data_win`: these sometimes borrow image buffers and sometimes own tile buffers. Split into an enum such as `TileCompData::Owned(Vec<i32>)` / `TileCompData::BorrowedWindow { ... }`.
- `j2k.m_private_image` and `m_output_image`: current code transfers ownership between codec and output image. Use explicit ownership states.
- `tcp.tccps`, `cp.tcps`, POC arrays, MCT/MCC records: likely `Vec<Tcp>`, `Vec<Tccp>`, `Vec<Poc>`, `Vec<MctData>`, `Vec<MccRecord>`.
- `jp2.color` nested palette/cdef data: use nested `Option` and `Vec`.
- Thread pool raw handles: already partly Rust. Finish by making the public API return owned `ThreadPool` and borrowed references.

## Data Structure Refactor Order

### Phase 1: Leaf Types And API Primitives

- Replace event constants and event manager.
- Replace procedure lists with typed `Vec` pipelines.
- Replace `OPJ_BOOL` in leaf modules and public wrappers touched by those modules.
- Refactor `bio` to `Bio<'a>` over `&mut [u8]`.
- Refactor `tgt` to use node indices instead of parent pointers.
- Refactor `sparse_array` to own `Vec<Option<Vec<i32>>>` blocks.

Expected state: build broken across callers until signatures are propagated.

### Phase 2: Streams And Byte I/O

- Replace `opj_stream_private` with `BufferedStream<S>` and `OpjStream`.
- Convert byte read/write helpers to slice APIs:
  - `write_bytes_be(dst: &mut [u8], value: u32)`
  - `read_bytes_be(src: &[u8]) -> u32`
- Convert stream read/write/skip/seek to `Result`.
- Replace stream status bitmask with a named status type.

Expected payoff: a large number of `*mut u8` stream buffer pointers disappear.

### Phase 3: Image Ownership

- Replace `opj_image`/`opj_image_comp` with `Image`/`ImageComponent`.
- `comps: Vec<ImageComponent>`.
- `data: Option<Vec<i32>>`.
- `icc_profile_buf: Option<Vec<u8>>`.
- Constructors return `Image`, not pointers.
- Destroy and image-data free functions disappear.

Expected payoff: TCD/J2K image transfer logic becomes much easier to reason about.

### Phase 4: Coding Parameters

- Replace `opj_cp`, `opj_tcp`, `opj_tccp`, `opj_poc` pointer arrays with vectors and arrays.
- Replace C union-like `m_specific_param` structs with enums:
  - `CodingParameters::Encoder(EncoderParams)`
  - `CodingParameters::Decoder(DecoderParams)`
  - or separate encoder/decoder codec structs.
- Use `ProgressionOrder` enum for `OPJ_LRCP/RLCP/RPCL/PCRL/CPRL`.
- Use newtypes/enums for profiles, marker IDs, and tile-part mode.

Expected payoff: many `OpjStubField` casts in `j2k`, `pi`, and `t2` disappear.

### Phase 5: Packet Iterator And Tile Coder

- Refactor `pi`:
  - `PiIterator { include: Vec<i16>, comps: Vec<PiComp>, manager: Option<EventManager> }`.
  - `PiComp { resolutions: Vec<PiResolution> }`.
  - Function signatures become `fn next_lrcp(pi: &mut PiIterator) -> bool`.
- Refactor `tcd`:
  - Replace code-block arrays with `Vec`.
  - Replace precinct arrays with `Vec`.
  - Split encoder and decoder code-block types explicitly instead of union-like raw fields.
  - Represent borrowed-vs-owned tile data explicitly.

Expected payoff: tile decode/encode loops can move from pointer arithmetic to slice iteration.

### Phase 6: J2K/JP2 Codec Structs

- Split codec state:
  - `J2kDecoder`
  - `J2kEncoder`
  - `Jp2Decoder`
  - `Jp2Encoder`
- Replace `opj_codec_private` union dispatch with a Rust enum:

```rust
pub enum Codec {
    J2kDecoder(J2kDecoder),
    J2kEncoder(J2kEncoder),
    Jp2Decoder(Jp2Decoder),
    Jp2Encoder(Jp2Encoder),
}
```

- Public API wrappers should dispatch by matching the enum, not function pointers.
- Procedure-list execution becomes method calls on the concrete codec.

Expected payoff: most remaining void-pointer/function-pointer scaffolding disappears.

## Testing Strategy

- Keep the current commit checkpoint as the behavioral reference.
- Before each major refactor phase, add at least one smoke test that exercises the affected path.
- Use real JPEG 2000 fixtures for decoder behavior as soon as stream/image ownership is stable.
- Compare:
  - Rust pre-refactor vs Rust post-refactor where practical.
  - Original OpenJPEG C vs Rust for file-level decode/encode once the public API stabilizes.
- Add narrow tests early for:
  - `Bio` bit read/write alignment.
  - endian byte helpers.
  - stream short-read/end/error behavior.
  - target tree encode/decode.
  - sparse array read/write windows.

## Suggested First Commit Series

## Refactor Ledger

- Done: J2K codestream index main marker and tile-index arrays are backed by `Vec` in `opj_codestream_index`; raw `marker`/`tile_index` fields remain transitional pointer views. Per-tile `marker`/`tp_index` arrays remain raw for now.
- Done: J2K per-tile tile-part index arrays (`opj_tile_index.tp_index`) are backed by `Vec<opj_tp_index>`; raw `tp_index` remains a transitional pointer view and null still means no tile-part index is available.
- Done: J2K per-tile marker arrays (`opj_tile_index.marker`) are backed by `Vec<opj_marker_info>`; raw `marker` remains a transitional pointer view and null still means no marker table is available.
- Done: J2K MCT/MCC record tables are backed by `Vec` fields in `opj_tcp`; decoder SIZ defaults, MCT/MCC marker reads, encoder MCT setup, default-TCP copy, and TCP destroy now grow or clear record table storage without table-level malloc/realloc/free. Individual MCT payload buffers and matrices remain transitional raw allocations.
- Done: J2K MCT record payloads (`opj_mct_data.m_data`) are backed by `Vec<u8>` in each record; MCT marker reads, encoder MCT setup, default-TCP copy, and TCP destroy no longer malloc/free per-record payload bytes. Matrix/norm buffers remain transitional raw allocations.
- Done: J2K MCT coding/decoding matrices and MCT norms in `opj_tcp` are backed by typed `Vec<f32>`/`Vec<f64>` storage; encoder setup, MCO/MCT application, default-TCP copy, clone, and TCP destroy no longer malloc/free those buffers.
- Done: Remaining allocator-shim references in `j2k.rs`/`openjpeg.rs` were removed: stale codestream packet-index free now only nulls the transitional pointer, and `opj_destroy_codec` drops the Box-backed codec object.
- Done: Procedure-list ownership boundaries are typed as `*mut opj_procedure_list` in `function_list`, J2K, and JP2; create/destroy/clear/add/exec no longer use `OpjStubField` for the list itself. Queued procedure callbacks still remain transitional `OpjStubField` function pointers.
- Done: `opj_codec_private.is_decompressor` now uses `bool` in both active and legacy scaffold structs; active codec dispatch checks no longer compare that field against C integer boolean values. OpenJPEG public wrapper return values and dispatch callback boolean surfaces now use native `bool`.
- Done: T2 packet encode/decode/skip/read/init helper status functions now return native `bool`; immediate TCD call sites consume them as predicates while outer tile APIs remain transitional integer status.
- Done: `opj_tcd.m_is_decoder` and `opj_tcd_create` now use native `bool`; J2K TCD construction passes `true`/`false` and the remaining TCD read site no longer compares a flag against an integer.
- Done: `opj_j2k.m_is_decoder` and `opj_cp.m_is_decoder` now use native `bool`; compressor/decompressor creation and CP cleanup no longer assign or compare integer flag values.
- Done: J2K decoder control flags (`m_last_tile_part`, `m_can_decode`, `m_discard_tiles`, `m_skip_data`, tile-part correction flags, and TLM invalid state) now use native `bool`; SOT/TLM/read-loop logic now branches directly on predicates and only converts to `u32` at the correction-count arithmetic site.
- Done: J2K strict-mode and encoder marker flags (`opj_cp.strict`, `allow_different_bit_depth_sign`, encoder TLM, TLM tile-index-size, and PLT toggles) now use native `bool`; public strict-mode entry points still accept transitional integer status but convert at the boundary, and `opj_tcd_marker_info_create` now accepts the bool it stores.
- Done: CIO stream seek capability now returns native `bool` from `opj_stream_has_seek`; J2K/JP2 call sites branch/assert directly and the remaining JP2 validation accumulator casts only at its integer boundary.
- Done: CIO stream creation input/output mode is now a native `bool` in `opj_stream_create` and `opj_stream_default_create`.
- Done: CIO stream flushing now returns `Result<(), StreamError>`; CIO internals and the J2K tile-header writer consume errors explicitly instead of treating `false` as an error sentinel.
- Done: CIO translated seek APIs (`opj_stream_read_seek`, `opj_stream_write_seek`, and `opj_stream_seek`) plus the internal seek dispatch type now return `Result<(), StreamError>`; J2K/JP2 call sites use `.is_err()` where failure aborts. The user-supplied low-level seek callback still returns the original success/failure status at the raw callback boundary.
- Done: JP2 object creation now takes a native `bool` decoder flag and selects compress/decompress J2K state through direct predicate logic.
- Done: TCD band-empty testing (`opj_tcd_is_band_empty`) now returns native `bool`; T1/T2/TCD call sites consume it directly instead of comparing integer boolean sentinels.
- Done: TCD whole-tile-component decode testing (`opj_tcd_is_whole_tilecomp_decoding`) now returns native `bool`; the tile decode setup branches on it directly.
- Done: TCD subband area-of-interest testing (`opj_tcd_is_subband_area_of_interest`) now returns native `bool`; T1/T2 partial-decode call sites consume it as a predicate.
- Done: TCD decoded tile-size calculation now takes a native `bool` for whether to account for partial decoding; J2K/TCD callers pass `false`/`true` directly.
- Done: TCD tile-component and code-block allocation status functions (`opj_alloc_tile_component_data`, encoder code-block allocation, encoder code-block data allocation, and decoder code-block allocation) now return native `bool`; J2K/TCD callers branch directly on allocation success.
- Done: TCD transform-stage wrappers (`opj_tcd_dc_level_shift_encode/decode`, `opj_tcd_mct_encode/decode`, and `opj_tcd_dwt_encode/decode`) now return native `bool`; tile encode/decode orchestration consumes them as predicates while the outer tile APIs remain transitional integer status.
- Done: TCD internal encode-stage wrappers (`opj_tcd_t2_encode` and `opj_tcd_rate_allocate_encode`) now return native `bool`; `opj_tcd_encode_tile` remains the transitional integer-status boundary.
- Done: TCD internal packet decode wrapper (`opj_tcd_t2_decode`) now returns native `bool`; `opj_tcd_decode_tile` remains the transitional integer-status boundary.
- Done: TCD rate-allocation core (`opj_tcd_rateallocate`) now returns native `bool`; the rate-allocation wrapper consumes it as a predicate.
- Done: TCD tile data copy/update status functions (`opj_tcd_copy_tile_data` and `opj_tcd_update_tile_data`) now return native `bool`; J2K callers branch on predicates while preserving their own transitional integer status returns.
- Done: TCD initialization (`opj_tcd_init`) now returns native `bool`; J2K setup paths branch on the predicate while preserving their own transitional integer status returns.
- Done: TCD tile encode/decode entry points (`opj_tcd_encode_tile` and `opj_tcd_decode_tile`) now return native `bool`; J2K callers consume them as predicates while preserving their own transitional integer status returns.
- Done: TCD tile initialization (`opj_tcd_init_tile`, `opj_tcd_init_encode_tile`, and `opj_tcd_init_decode_tile`) now uses native `bool` for success/failure and encoder/decoder mode; J2K tile setup callers branch on predicates, and TCD no longer defines local `OPJ_TRUE`/`OPJ_FALSE` sentinels.
- Done: HT decoder MEL initialization (`mel_init`) now returns native `bool`, and `ht_dec.rs` no longer defines local `OPJ_TRUE`/`OPJ_FALSE` sentinels.
- Done: PI iterator lifecycle/count APIs (`opj_pi_create_decode`, `opj_pi_initialise_encode`, `opj_pi_create_encode`, `opj_pi_destroy`, `opj_pi_next`, and `opj_get_encoding_packet_count`) now use typed image/coding-parameter/event-manager/iterator pointers instead of passing those through `OpjStubField`; T2 and J2K call sites use direct typed calls, with only the existing J2K `m_private_image` void-pointer storage boundary still casting.
- Done: TCD decode/interest predicates and decoded-tile-size query (`opj_tcd_is_band_empty`, `opj_tcd_is_subband_area_of_interest`, `opj_tcd_is_whole_tilecomp_decoding`, and `opj_tcd_get_decoded_tile_size`) now take typed TCD/band pointers; T1/T2/TCD call sites pass concrete pointers directly, with the remaining J2K `m_tcd` void-pointer storage boundary casting to `*mut opj_tcd`.
- Done: TCD tile-component/code-block allocation helpers and segment reinitialization (`opj_alloc_tile_component_data`, `opj_tcd_code_block_enc_allocate`, `opj_tcd_code_block_enc_allocate_data`, `opj_tcd_code_block_dec_allocate`, and `opj_tcd_reinit_segment`) now take concrete TCD tile-component/code-block/segment pointers; TCD/T2/J2K callers pass typed local pointers directly.
- Done: TCD layer-allocation helpers (`opj_tcd_rateallocate_fixed`, `opj_tcd_makelayer`, and `opj_tcd_makelayer_fixed`) now take concrete `*mut opj_tcd` pointers; rate-allocation code passes its existing typed local pointer instead of recasting through `OpjStubField`.
- Done: TCD transform/T1 stage wrappers and encoder input-size query (`opj_tcd_dc_level_shift_encode/decode`, `opj_tcd_mct_encode/decode`, `opj_tcd_dwt_encode/decode`, `opj_tcd_t1_encode/decode`, and `opj_tcd_get_encoder_input_buffer_size`) now take concrete `*mut opj_tcd` pointers, and manager-bearing decode wrappers take typed event-manager pointers; remaining casts are at T1/DWT/J2K storage or callback boundaries that still expose placeholder types.
- Done: TCD tile/code-block deallocation helpers (`opj_tcd_free_tile`, `opj_tcd_code_block_dec_deallocate`, and `opj_tcd_code_block_enc_deallocate`) now take concrete TCD/precinct pointers; destroy/free paths no longer erase those pointers through `OpjStubField` before immediately casting them back.
- Done: Local J2K sizing/tile-part helpers (`opj_j2k_get_num_tp`, `opj_j2k_get_max_coc_size`, and `opj_j2k_get_max_qcc_size`) now take concrete `opj_cp`/`opj_j2k` pointers; header-size and tile-part writer call sites no longer cast through `OpjStubField`.
- Done: J2K internal setup/copy/index helpers (`opj_j2k_setup_mct_encoding`, `opj_j2k_copy_tile_component_parameters`, `opj_j2k_copy_tile_quantization_parameters`, and `opj_j2k_allocate_tile_element_cstr_index`) now take concrete codec/TCP/image pointers, and the setup/index helpers return native `bool`; remaining casts sit at marker-reader boundaries that still expose transitional placeholder arguments.
- Done: J2K decoded image update (`opj_j2k_update_image_data`) now takes concrete TCD/output-image pointers and returns native `bool`; decode loops cast only at the transitional codec storage fields and branch on the predicate directly.
- Done: T1 MQ/refinement/cleanup decode pass dispatch functions now take concrete `*mut opj_t1` pointers; code-block decode calls no longer cast the T1 state through `OpjStubField` for the internal pass functions, leaving only the broader code-block/thread callback boundaries erased.
- Done: T1 code-block collection and single-block encode/decode boundaries (`opj_t1_decode_cblks`, `opj_t1_decode_cblk`, `opj_t1_encode_cblks`, `opj_t1_encode_cblk`) now take concrete TCD/T1/tile/TCP/code-block/event-manager pointers; TCD callers pass typed locals directly, and the adjacent HT decoder code-block entry now takes typed T1/code-block/event-manager pointers too.
- Done: J2K tile-data extraction (`opj_j2k_get_tile_data`) now takes a concrete `*mut opj_tcd`; the only remaining cast is at the codec's transitional `m_tcd` storage field.
- Done: DWT transform entry points used by TCD (`opj_dwt_encode`, `opj_dwt_decode`, `opj_dwt_encode_real`, `opj_dwt_decode_real`, and their whole/partial decode callees) now return native `bool`; irreversible decode helpers also take concrete tile-component pointers instead of erasing them through `OpjStubField`, and TCD branches directly on the predicates.
- Done: TCD initialization and tile encode/decode boundaries (`opj_tcd_init`, `opj_tcd_init_tile`, `opj_tcd_init_encode_tile`, `opj_tcd_init_decode_tile`, `opj_tcd_encode_tile`, and `opj_tcd_decode_tile`) now take concrete TCD/image/coding-parameter/event-manager/codestream pointers; J2K casts only at remaining void-storage fields.
- Done: TCD packet/rate wrapper boundaries (`opj_tcd_t2_decode`, `opj_tcd_t2_encode`, `opj_tcd_rate_allocate_encode`, and `opj_tcd_rateallocate`) now take concrete TCD/T2/rate-allocation pointers and event managers instead of erasing arguments through `OpjStubField`.
- Done: TCD tile byte copy/update helpers (`opj_tcd_copy_tile_data` and `opj_tcd_update_tile_data`) now take concrete TCD and byte-buffer pointers; J2K call sites cast only at the codec's transitional `m_tcd` storage field.
- Done: Thread-pool ownership handles now use typed `*mut thread::RustThreadPool` through J2K, TCD, DWT, T1, and the thread-pool APIs; job callback function/payload storage remains transitional `OpjStubField` for a later callback-trait pass.
- Done: Mutex ownership handles now use `thread::MutexHandle = Option<NonNull<RustMutex>>` through TCD, T1, HT decode, and the mutex API; nullable manager/tile mutexes are explicit `Option`s while the underlying lock implementation remains transitional.
- Done: J2K now stores `m_tcd` as `*mut tcd::opj_tcd`; TCD create/init/use/destroy paths no longer erase the tile coder through `*mut c_void`.
- Done: Thread TLS, OS-thread, and worker-thread handles now use typed `*mut thread::RustTls`, `*mut thread::RustThread`, and `*mut thread::WorkerThread` across the active thread-pool/T1 job paths; TLS stored values and job callbacks remain transitional erased payloads for a later callback/value typing pass.
- Done: Thread-pool job and OS-thread start callbacks now use typed Rust function pointers (`thread::OpjJobFn` and `thread::OpjThreadFn`) instead of storing callback addresses in `OpjStubField` and transmuting at dispatch; T1 and DWT job submitters pass function items directly.
- Done: TLS stored values now use `*mut c_void` and `Option<thread::OpjTlsFreeFunc>` destructors, and `opj_tls_set` returns native `bool`; the T1 TLS handoff no longer casts the T1 destructor callback through `OpjStubField`.
- Done: JP2 setup/configuration dispatch hooks (`opj_jp2_setup_decoder`, strict-mode setup, thread setup, and encoder setup) now use concrete parameter/image/event-manager pointers and native `bool` returns where the codec dispatch table already expects predicates, leaving only the codec object itself erased at the current dispatch boundary.
- Done: JP2 encode/end hooks (`opj_jp2_encode`, `opj_jp2_end_decompress`, `opj_jp2_end_compress`, and their end-header procedure setup calls) now use typed stream/event-manager pointers and native `bool` status through the codec dispatch boundary.
- Done: JP2 decode/start/read-header hooks and their validation/header setup routines now use concrete stream/image/event-manager pointers and native `bool` status at the codec dispatch boundary.
- Done: JP2 tile hooks (`opj_jp2_read_tile_header`, `opj_jp2_write_tile`, and `opj_jp2_decode_tile`) now match the typed codec dispatch signatures with concrete byte-buffer/stream/event-manager pointers and native `bool` status; the remaining J2K `p_go_on` integer sentinel is converted locally at the JP2 boundary.
- Done: JP2 decompression option wrappers (`opj_jp2_set_decoded_components`, decode area, decoded tile, and decoded resolution factor) now match typed dispatch signatures and native `bool` status; the old `u32`-to-pointer cast for decoded component indices is gone.
- Done: `jp2.rs` no longer uses `OpjStubField`: JP2 lifecycle/dump functions now use real null pointers, encoder extra options return native `bool`, and JPIP helper stream writers take concrete stream/event-manager pointers.
- Done: `OpjStubField` is removed from the crate entirely; the last scaffold field (`j2k_prog_order::str_prog`) now uses `&'static str`, and `src/lib/openjp2/mod.rs` no longer defines the placeholder alias.
- Done: Procedure-list callbacks now return native `bool`: `function_list::opj_procedure` stores predicate callbacks, JP2/J2K procedure executors accumulate booleans directly, and all JP2 plus J2K procedure-list callback functions use native success/failure returns.
- Done: Repaired the J2K callback-conversion fallout by restoring stripped function headers from the checkpoint, replacing reintroduced placeholder parameter types with concrete pointers, and confirming `j2k.rs` still has no `OpjStubField` references.
- Done: Procedure-list API is now Rust-shaped as `Procedure<C>` and `ProcedureList<C>` with `add`/`clear` methods; the old C create/add/clear functions are gone, `add` is infallible over `Vec`, and JP2/J2K setup routines no longer carry impossible procedure-list allocation-failure branches.
- Done: Event-manager callback storage is now Rust-owned: `EventManager` holds `EventHandler` values that can wrap legacy C callbacks or Rust `FnMut(&str)` handlers. `opj_event_msg` is now a compatibility wrapper over `EventManager::emit_cstr`, and public OpenJPEG handler setters update the manager through methods instead of raw callback/data fields.
- Done: The public OpenJPEG wrapper layer no longer calls `event::opj_event_msg` directly for its own validation errors; it emits through `EventManager::emit_cstr`. Deeper codec modules still use the compatibility function while their event-manager pointer parameters are being converted.
- Done: Removed unused event-manager parameters from procedure-list insertion, tag-tree create/init, and JP2/J2K procedure setup routines; setup/list construction no longer carries nullable manager pointers that were only assertions/placeholders.
- Done: J2K tile-part counting and IMF parameter adjustment no longer take unused event-manager pointers; tile-part counting now returns native `bool` instead of a translated integer status.
- Done: CIO stream create/default-create now return `Option<Box<opj_stream_private>>`, and stream destroy consumes that owning `Option<Box<_>>`; the stream object allocation boundary no longer uses raw owning pointers.
- Done: TCD encode/decode tile initialization wrappers now accept `Option<&mut EventManager>` for their manager parameter and convert to the remaining raw diagnostic boundary only when calling `opj_tcd_init_tile`; J2K call sites use `p_manager.as_mut()` at that boundary.
- Done: TCD rate-allocation and T1/T2 stage wrappers now accept `Option<&mut EventManager>`, preserving nullable diagnostics while keeping raw manager pointers only at the remaining T1/T2 diagnostic boundaries.
- Done: T2 decode/skip packet forwarders now accept `Option<&mut EventManager>` and convert to raw manager pointers only at the remaining packet header/data diagnostic functions.
- Done: T2 decode packet processing now carries `Option<&mut EventManager>` through packet decode/skip, packet-header diagnostics, and packet-data diagnostics; raw manager pointers remain only at unconverted setup/diagnostic boundaries outside that path.
- Done: T2 packet encoding now carries `Option<&mut EventManager>` through `opj_t2_encode_packets` and `opj_t2_encode_packet`; the encode-packet loop converts to a raw manager pointer only when initializing the still-transitional PI iterator.
- Done: TCD tile encoding now accepts `Option<&mut EventManager>` and forwards borrowed optional diagnostics into rate allocation and T2 packet encoding; the J2K encoder remains the raw caller boundary.
- Done: TCD MCT decode now accepts `Option<&mut EventManager>` and converts only at its local diagnostic emissions; decode-tile remains the raw caller boundary.
- Done: TCD tile decoding now accepts `Option<&mut EventManager>` and forwards borrowed optional diagnostics into T2, T1, and MCT decode stages; the J2K decoder remains the raw caller boundary.
- Done: PI iterator create/decode/encode initialization now accept `Option<&mut EventManager>`; the iterator still stores a transitional raw manager pointer for packet-iteration diagnostics.
- Done: PI iterators now store packet-iteration diagnostics as `Option<NonNull<EventManager>>` instead of a nullable raw event-manager pointer; remaining conversions are local calls into the compatibility `opj_event_msg` wrapper.
- Done: TCD tile initialization (`opj_tcd_init_tile`) now accepts `Option<&mut EventManager>` directly; encode/decode init wrappers no longer convert to raw manager pointers before calling it.
- Done: T1 decode job scheduling now accepts `Option<&mut EventManager>` at `opj_t1_decode_cblks` and stores threaded decode diagnostics as `Option<NonNull<EventManager>>`; raw event-manager pointers remain only at HT decoder and local compatibility diagnostic emissions.
- Done: HT code-block decode (`opj_t1_ht_decode_cblk`) now accepts `Option<NonNull<EventManager>>` from T1 threaded jobs and converts only once for its local compatibility diagnostic emissions.
- Done: T2 packet leaf functions (`opj_t2_encode_packet`, `opj_t2_read_packet_header`, `opj_t2_read_packet_data`, and `opj_t2_skip_packet_data`) now convert optional event managers once per function instead of rebuilding nullable raw pointers at every diagnostic emission.
- Done: TCD decode-tile setup and MCT decode now use one local raw diagnostic pointer derived from `Option<&mut EventManager>` instead of repeating nullable pointer conversions at each event emission.
- Done: J2K PPM/PPT packet-header merge helpers (`opj_j2k_merge_ppm` and `opj_j2k_merge_ppt`) now return native `bool` and accept `Option<&mut EventManager>`; read paths branch directly on predicates while raw event-manager pointers remain only at local compatibility diagnostic emissions.
- Done: J2K thread-pool setup (`opj_j2k_set_threads`) now returns native `bool`, and JP2 thread setup forwards that predicate directly instead of comparing translated integer status.
- Done: J2K strict-mode setup (`opj_j2k_decoder_set_strict_mode`) now accepts native `bool`; JP2 strict-mode setup forwards the predicate directly instead of casting through integer status.
- Done: JP2 color postprocessing (`opj_jp2_apply_color_postprocessing`) now returns native `bool`, and decode/get-tile callers consume it directly instead of comparing translated integer status.
- Done: JPIP index placeholder writers (`opj_jpip_write_iptr`, `opj_jpip_write_fidx`, and `opj_jpip_write_cidx`) now return native `bool` for success/failure; the separate `write_fidx` helper remains an integer byte-count return.
- Done: CIO stream seek callbacks now return native `bool`; read/write seek dispatch no longer converts low-level seek results through C integer success/failure values.
- Done: J2K encoder extra-option parsing (`opj_j2k_encoder_set_extra_options`) now returns native `bool`; JP2 forwards the predicate directly without a translated integer comparison.
- Done: J2K decoded-component completion checking (`opj_j2k_are_all_used_components_decoded`) now returns native `bool`; full-image and single-tile decode paths branch directly on the predicate.
- Done: J2K profile and POC validation predicates (`opj_j2k_check_poc_val`, `opj_j2k_is_cinema_compliant`, and `opj_j2k_is_imf_compliant`) now return native `bool`; encoder setup consumes cinema/IMF compliance directly instead of comparing translated integer status.
- Done: J2K COC/QCC comparison helpers (`opj_j2k_compare_coc`, `opj_j2k_compare_qcc`, `opj_j2k_compare_sp_cod_sp_coc`, and `opj_j2k_compare_s_qcd_s_qcc`) now return native `bool`; marker-writing loops use direct inequality predicates.
- Done: J2K encoder setup (`opj_j2k_setup_encoder`) now returns native `bool`; JP2 setup consumes the predicate directly instead of comparing translated integer status.
- Done: J2K codestream-index marker appenders (`opj_j2k_add_mhmarker` and `opj_j2k_add_tlmarker`) no longer return impossible allocation status after moving to `Vec`-backed storage; callers now append directly. Tile-part correction probing (`opj_j2k_need_nb_tile_parts_correction`) now returns native `bool` and writes a native `bool` correction flag.
- Done: J2K tile-part writer wrappers (`opj_j2k_write_first_tile_part` and `opj_j2k_write_all_tile_parts`) now return native `bool`; `opj_j2k_post_write_tile` consumes those predicates directly while lower marker writers remain the next dependency layer.
- Done: J2K MCT data-group marker writers (`opj_j2k_write_cbd`, `opj_j2k_write_mct_record`, `opj_j2k_write_mcc_record`, and `opj_j2k_write_mco`) now return native `bool`; `opj_j2k_write_mct_data_group` consumes stream-write success as predicates.
- Done: J2K tile-part marker writers (`opj_j2k_write_sot`, `opj_j2k_write_sod`, and `opj_j2k_write_plt_in_memory`) now return native `bool`; tile-part writing branches directly on those predicates while preserving marker-info cleanup on SOD failures.
- Done: J2K component-override marker writers (`opj_j2k_write_coc`, `opj_j2k_write_qcc`, and `opj_j2k_write_rgn`) now return native `bool`; all-COC/all-QCC/ROI marker loops branch on direct writer predicates.
- Done: J2K in-memory component marker writers (`opj_j2k_write_coc_in_memory` and `opj_j2k_write_qcc_in_memory`) plus their lower SP coding/quantization writers (`opj_j2k_write_sp_cod_sp_coc` and `opj_j2k_write_s_qcd_s_qcc`) now return native `bool`; COD/QCD/COC/QCC writer paths propagate those predicates directly.
- Done: The standalone J2K SOC reader (`opj_j2k_read_soc`) now returns native `bool`; header-read setup consumes it directly while marker-table parser callbacks remain on their existing status boundary.
- Done: J2K SOT field extraction (`opj_j2k_get_sot_values`) and custom MCT activation (`opj_j2k_add_mct`) now return native `bool`; their direct callers branch on predicates while keeping marker-table callbacks on the existing boundary.
- Done: Cinema 4K POC initialization (`opj_j2k_initialise_4_k_poc`) now returns a native unsigned count (`u32`) instead of a signed translated C integer; cinema parameter setup assigns the count directly.
- Done: Thread-pool setup/submission status functions (`opj_thread_pool_setup` and `opj_thread_pool_submit_job`) now return native `bool`; worker job-completion signaling is carried as `bool` through `opj_thread_pool_get_next_job`.
- Done: Thread-pool worker counts now use native `usize` through `RustThreadPool`, `opj_thread_pool_create`, `opj_thread_pool_setup`, `opj_thread_pool_get_thread_count`, and `opj_j2k_get_default_thread_count`; J2K thread setup no longer detours explicit or environment-derived counts through signed integers.
- Done: Matrix inversion status functions (`opj_matrix_inversion_f` and `opj_lup_decompose`) now return `Result<(), InvertError>` because false was singular-matrix error signaling; encoder MCT setup branches on `is_err()`. These functions remain `unsafe` only because matrix/permutation traversal still takes raw pointers until a later slice API exists.
- Done: CIO stream status is no longer a translated bitset: `StreamMode` models input/output/unconfigured state, while end-of-stream and error are explicit booleans on `StreamStatus`; stream setup and I/O branches no longer use `OPJ_STREAM_STATUS_*`-style flag checks.
- Done: Sparse-array storage now exposes the Rust-named `SparseArrayInt32` type at DWT call sites while retaining one-to-one `opj_sparse_array_int32_*` function names for source audit mapping; block storage remains `Vec<Option<Vec<i32>>>`.
- Done: Tag-tree storage now exposes Rust-named `TgtNode` and `TgtTree` types; precinct inclusion/IMSBT trees store `Option<Box<tgt::TgtTree>>` while the original `opj_tgt_*` function names remain one-to-one with the C source.
- Done: T2 packet-layer types now use Rust names (`T2Mode` and `T2`) through T2/PI/TCD call sites while preserving the original `opj_t2_*` function names for source audit mapping.
- Done: PI iterator storage types now use Rust names (`PiResolution`, `PiComp`, and `PiIterator`) through PI/T2 call sites while preserving the original `opj_pi_*` function names for source audit mapping.
- Done: MQC arithmetic-coder storage now uses Rust names (`MqcState` and `Mqc`), and the MQC/T1 boundary now passes `&mut Mqc`/`&Mqc` instead of `*mut Mqc`; the original `opj_mqc_*` function names remain one-to-one with the C source for audit mapping.
- Done: DWT local storage, V8 wavelet lanes, and typed thread job payload structs now use Rust names (`DwtLocal`, `V8DwtLocal`, `V8`, and `Dwt*Job`) through DWT/thread call sites while preserving the original `opj_dwt_*` function names for source audit mapping.
- Done: T1 coder storage and typed thread job payload structs now use Rust names (`T1`, `T1CblkEncodeProcessingJob`, and `T1CblkDecodeProcessingJob`) through T1/thread/HT decode call sites while preserving the original `opj_t1_*` function names for source audit mapping.
- Done: T1 buffer allocation boundaries now accept `&mut T1` instead of `*mut T1` in both MQ and HT paths, with allocation/reset logic operating directly on Rust-owned `Vec` storage.
- Done: T1 TLS ownership now uses `Option<Box<T1>>`; `opj_t1_create` returns a `Box<T1>`, TLS destruction drops owned state directly, and the unused translated T1 destructor wrapper is removed.
- Done: J2K encoder byte buffers and storage-backed J2K/TCP views now expose concrete pointer types: encoder TLM/encoded-tile/header-tile buffers as `*mut u8`, decoder marker header bytes as `*mut u8`, CP tile/comment/fixed-matrix views as `*mut opj_tcp`/`*mut u8`/`*mut i32`, and TCP TCCP/MCT matrix/record views as typed pointers instead of `c_void`.
- Done: HT decoder local bitstream cursor structs now store `*mut u8` byte pointers, and their little-endian reader takes `*const u8`; MEL/VLC/MRP/MSP cursor arithmetic no longer detours through `c_void`.
- Done: OpenJPEG public parameter/index structs now expose concrete pointer views for fixed allocation matrices, comments, custom MCT byte data, tile thresholds, packet/marker/tile-part info arrays, component decomposition counts, and codestream tile arrays instead of storing those fields as `c_void`.
- Done: J2K MCC decorrelation records now link directly to `opj_mct_data` records with typed pointers for decorrelation and offset arrays; clone, resize, parse, write, and default-TCP copy paths no longer cast those links through `c_void`.
- Done: J2K MCT numeric conversion helpers now take explicit byte-buffer and numeric matrix pointer types (`*const u8`, `*mut f32`, `*mut i32`, `*const f32`, `*mut u8`) instead of erased `c_void` arguments; MCT decode/setup call sites pass typed buffers directly.
- Done: J2K intersecting tile-part offset sorting now compares `i64` offsets through typed references; `compare_off_t` no longer accepts qsort-style `c_void` pointers or casts sorted slice items through erased pointers.
- Done: DWT encode/deinterleave dispatch no longer uses erased `c_void` callback arguments; horizontal and vertical jobs now pass typed 32-bit lane storage (`*mut i32`/`*const i32`) directly, with the real-valued transform interpreting the same lanes as `f32` only inside the existing real DWT routines.
- Done: Inert dump/printf compatibility stubs and unreferenced JP2 create/dump/index wrappers no longer use `core::ffi::c_void` for their local JP2/stub arguments; the remaining explicit `core::ffi::c_void` boundary is now isolated to the J2K `fprintf`/`stdout` dump path.
- Done: J2K/JP2 dump routines now write through `std::io::Write` instead of C varargs `fprintf`/`stdout`; the explicit `core::ffi::c_void` dump/output boundary is gone from J2K, and dump formatting remains localized in the original one-to-one dump functions.
- Done: CIO streams no longer install fake default read/write/skip/seek callbacks or compare callback function pointers to detect seek support; missing stream operations are represented as `None`, and existing I/O paths already treat that as end/error.
- Done: CIO stream operation storage now uses Rust enums (`StreamReadOp`, `StreamWriteOp`, `StreamSkipOp`, and `StreamSeekOp`) instead of storing legacy callback function pointers directly; current setters wrap legacy callbacks at the boundary, leaving room for owned Rust stream variants.
- Done: Unreferenced OpenJPEG file/DLL compatibility stubs (`opj_read_from_file`, `opj_write_from_file`, `opj_skip_from_file`, `opj_seek_from_file`, `opj_close_from_file`, `opj_get_data_length_from_file`, and `dll_main`) no longer carry unused C `void*`/buffer arguments; they remain inert one-to-one named stubs.
- Done: OpenJPEG public codec dispatch now stores a concrete `CodecPayload` enum (`J2k`, `Jp2`, or `None`) and dispatches wrapper operations directly to J2K/JP2 functions; the translated callback union/table scaffold is removed from the active module.
- Done: The duplicate legacy `opj_codec.rs` scaffold is removed, leaving `openjpeg.rs` as the single codec-private representation.
- Done: JP2 codec wrapper functions now take concrete `*mut opj_jp2` handles instead of `*mut c_void`; OpenJPEG dispatch no longer casts JP2 payloads through erased pointers when forwarding operations.
- Done: OpenJPEG public codec wrapper functions now take `*mut opj_codec_private` directly instead of accepting erased `*mut c_void` handles and immediately casting them back; only event callback user-data remains an opaque C pointer.
- Done: OpenJPEG codec wrapper operations now take `&mut opj_codec_private` instead of nullable codec pointers, and codec destruction consumes `Box<opj_codec_private>` so handle ownership is explicit at that boundary.
- Done: OpenJPEG event-handler setters now take `Option<EventHandler>` directly instead of callback/user-data C pairs; default event handlers install Rust no-op closures, leaving C callback user-data isolated to the legacy `EventHandler::CCallback` variant.
- Done: CIO stream destruction now consumes `Box<opj_stream_private>`, and stream configuration setters take `&mut opj_stream_private` instead of nullable raw stream pointers; null-as-no-op behavior is removed from this Rust-only configuration boundary.
- Done: Thread synchronization construction now uses Rust-owned `Mutex`/`Condvar` allocation directly, with `opj_mutex_create` and `opj_cond_create` made safe. The unused translated platform-variant `line_*` thread wrappers/stubs were removed; remaining `unsafe` in the synchronization boundary is documented around live-handle validity and the stored mutex guard lifetime.
- Done: Matrix inversion is now slice-based end to end inside `invert.rs`: `opj_matrix_inversion_f`, `opj_lup_decompose`, `opj_lup_solve`, and `opj_lup_invert` no longer take raw matrix/vector pointers or use pointer walking. The J2K MCT setup caller passes owned temporary and decoding-matrix storage slices, leaving raw MCT bytes only at the codec storage boundary.
- Done: MQC/T1 leaf cleanup removed translated `unsafe` from pure coder-state and lookup helpers. MQC state setup (`setbits`, `numbytes`, `reset_enc`, `resetstates`, and `setstate`) is now safe, T1 context/NMSE lookup helpers are safe, `opj_t1_create` is ordinary `Box` construction, and T1 buffer border initialization uses slice fills instead of pointer writes.
- Done: T2 ownership is now Rust-managed at the TCD boundary: `opj_t2_create` returns `Box<T2>`, the translated `opj_t2_destroy` destructor is removed, and T2 packet routines take `&mut T2` instead of a nullable raw T2 pointer. Raw pointers remain only for packet/tile/codestream buffers that still perform pointer arithmetic.
- Done: Thread TLS ownership no longer erases Rust allocation to raw pointers: `RustThreadPool` owns `Box<RustTls>`, worker threads keep TLS in a local `Box`, job callbacks receive `&mut RustTls`, `opj_tls_get` returns `Option<&mut T1>`, and the translated TLS destructor is gone. Raw thread-pool handles remain for the broader scheduler/J2K boundary.
- Done: Thread TLS insertion and thread-pool worker startup now use typed `Result<(), ThreadError>` failure instead of translated boolean status. `opj_thread_pool_setup` takes `&mut RustThreadPool` directly, so its old nullable raw pool argument and null-as-false branch are gone; raw thread-pool creation/destruction remain at the J2K-owned handle boundary.
- Done: J2K now owns its thread pool as `Option<Box<RustThreadPool>>`, and `opj_thread_pool_create` returns `Result<Box<RustThreadPool>, ThreadError>` instead of a nullable owning raw pointer. `RustThreadPool` shuts workers down in `Drop`; TCD still receives a temporary raw pool view until its borrowed thread-pool field is converted.
- Done: TCD thread-pool initialization now takes `Option<&mut RustThreadPool>` from the J2K owner, and `opj_tcd.thread_pool` stores `Option<NonNull<RustThreadPool>>` as a non-owning typed handle instead of `*mut RustThreadPool`. DWT/T1 convert that handle to short-lived references only at submit/wait/count calls.
- Done: The unused destructor-shaped `opj_thread_pool_destroy` raw wrapper was removed. Thread-pool shutdown is now owned by `Drop` on `RustThreadPool` and ordinary `Box` ownership.
- Done: `opj_tcd_init` now takes `&mut opj_tcd`, `&mut opj_image`, and `&mut opj_cp`, and returns unit because its translated allocation-failure boolean is no longer meaningful under Rust `Box`/`Vec` allocation. J2K callers no longer carry impossible cleanup/error branches after TCD initialization.
- Done: CIO fixed-width float/double byte helpers now use slice inputs/outputs and value returns instead of raw buffer pointers plus output parameters. JPIP header writers pass array subslices directly; J2K MCT numeric conversion keeps unsafe only where raw codec buffers are turned into temporary slices. The wider integer byte helpers still need a larger J2K/JP2 caller migration.
- Done: T1 buffer allocation routines in both MQ and HT paths no longer return impossible allocation status after moving storage to `Vec`. `opj_t1_allocate_buffers_line_1451` and HT `opj_t1_allocate_buffers` are infallible `&mut T1` operations with assert-checked geometry, and their callers no longer preserve dead false/error branches.
- Done: HT decoder forward/reverse cursor advance helpers now take `&mut` cursor references and are safe field operations. Forward cursor read/init/fetch also take `&mut frwd_struct`; they remain `unsafe` only because they dereference and advance raw codestream byte pointers owned by the larger HT decode buffer boundary.
- Done: HT UVLC decode helpers no longer take raw output pointers. `decode_init_uvlc` and `decode_noninit_uvlc` are safe pure functions returning `(consumed_bits, [u32; 2])`, and their call sites destructure the returned values at the point of use instead of seeding translated placeholder locals.
- Done: HT cleanup/pass-local magnitude/sign decode loops no longer seed repeated `val`, `t`, `m_n`, `v_n`, `ms_val`, and `locs` temporaries with dummy zero values before immediately overwriting them. The warning count dropped from 149 to 121 while preserving the original in-function decode structure.
- Done: HT MRP/significance-propagation loops now bind local cursors, masks, symbols, and temporary codewords at point of use instead of declaring null/zero placeholders and assigning immediately afterward. The warning count dropped from 121 to 51, with remaining HT warnings concentrated in the function prologue, VLC value handoff, tail sample-mask increments, and final sample writeback loop.
- Done: The remaining translated unused-assignment warnings are gone. `ht_dec.rs` no longer carries null/zero placeholder locals in the HT decode prologue, VLC handoff loops, MRP tail masks, or final writeback loop; `t1.rs` now binds codeblock data and MQ/raw pass type at their real assignment points; `pi.rs` drops a redundant tile-part increment reset; and J2K marker dispatch now declares marker/TCP pointers in the scopes where they are valid. `cargo check --lib` is warning-clean.
- Done: HT MEL and reverse bitstream cursor helpers now take `&mut dec_mel` / `&mut rev_struct` instead of nullable raw cursor pointers; remaining `unsafe` on those helpers is limited to dereferencing the raw codestream byte buffer stored in the cursor. The pure HT arithmetic helpers `population_count` and `count_leading_zeros` are now safe functions.
- Done: HT little-endian word loading is now a safe slice helper (`read_le_uint32(&[u8])`); cursor readers perform the raw-pointer-to-slice conversion at the actual byte-buffer boundary. Remaining HT cursor `unsafe` functions now carry explicit safety contracts explaining the required codestream buffer validity.
- Done: CIO integer byte helpers now have safe slice/value APIs (`opj_write_bytes_{be,le}_buf` and `opj_read_bytes_{be,le}_buf`) with explicit endian conversion. Legacy raw-pointer wrappers remain for unmigrated call sites but are reduced to documented raw-slice adapters. JP2 IHDR/BPCC/CDEF/COLR box writers now write owned `Vec<u8>` buffers through slices and index cursors instead of raw output pointers.
- Done: Additional JP2 local-buffer byte helper calls now use the safe CIO integer APIs: box-header parsing reads from stack byte arrays with value-returning helpers, and FTYP/JP2C/JP signature/JP2H writers fill owned stack or `Vec<u8>` buffers through slices instead of raw output pointers. Remaining JP2 raw byte-helper calls are concentrated in parser functions that still receive raw header pointers and in JPIP index placeholder writers.
- Done: JP2 IHDR, BPCC, and CMAP parser internals now convert their validated raw header byte pointers to slices once and use safe value-returning CIO reads with explicit offsets. These entry points remain `unsafe` only because the dispatch layer still passes raw JP2/header/event pointers, but the byte parsing no longer walks raw pointers or writes through output parameters.
- Done: JP2 PCLR and CDEF parser internals now convert validated raw header byte pointers to slices and use explicit offsets with value-returning CIO reads. Variable-width PCLR palette entries now bounds-check the slice offset directly instead of comparing a walking raw pointer against the original header pointer.
- Done: JP2 COLR parser internals now use a slice/offset byte cursor, ICC profile method 2 copies the profile payload with `to_vec()`, and CIELab method 1 no longer casts a byte vector to `*mut u32`; it builds the stored byte payload from native-endian `u32` words, avoiding unaligned writes while preserving the transitional byte-oriented storage.
- Done: JP2 signature, file-type, JP2H, and in-memory box-header parsers now use slices and explicit offsets for header byte reads. `opj_jp2_read_jp2h` tracks IHDR presence with a native `bool` and keeps raw pointers only at the transitional image-box handler dispatch boundary.
- Done: The remaining JP2 JPIP index/header writers now fill stack buffers through safe CIO slice writers. `jp2.rs` no longer calls the legacy raw-pointer integer byte helpers; remaining raw pointer use in this file is tied to stream, codec, image, and transitional handler/storage boundaries.
- Done: J2K MCT numeric conversion helpers now take byte/numeric slices and are safe functions instead of walking raw source/destination pointers. MCT decode/setup call sites convert raw record buffers to slices at the codec-record boundary, and `opj_j2k_convert_progression_order` is safe because it only returns static C-string literals.
- Done: J2K SOC/SIZ marker byte handling now uses safe CIO value/slice helpers. `opj_j2k_write_siz` writes the encoder header buffer through a mutable slice and offset cursor, while `opj_j2k_read_siz` converts the validated marker payload to a slice once and no longer walks the raw header pointer.
- Done: J2K COM and COD fixed marker fields now use mutable/immutable header slices with offset cursors. The remaining raw pointer handoff in COD is limited to the delegated SP-COD/COC payload parser/writer, which still owns the variable coding-style syntax boundary.
- Done: J2K COC fixed marker fields now use slice cursors as well. `opj_j2k_write_coc_in_memory` accepts a mutable byte slice and `&mut u32` for its byte-count output, while `opj_j2k_read_coc` converts the marker payload to a slice before handing the remaining variable payload to the existing SP-COD/COC parser.
- Done: J2K QCD/QCC fixed marker fields now use mutable/immutable header slices and value-returning CIO reads. `opj_j2k_write_qcc_in_memory` now takes a mutable byte slice and `&mut u32`, and `opj_j2k_read_qcc` reads the component selector once via an explicit component-field width before handing the remaining quantization payload to the shared S-QCD/S-QCC parser.
- Done: J2K POC marker read/write now uses slice cursors. `opj_j2k_write_poc_in_memory` takes a mutable byte slice and `&mut u32`, both call sites build slices at their raw buffer boundaries, and `opj_j2k_read_poc` converts the validated marker payload to a slice instead of walking `p_header_data`.
- Done: J2K TLM marker parsing now converts the header payload to a slice and uses an offset cursor for Ztlm/Stlm, optional tile index, and tile-part length reads. The translated placeholder locals in the TLM tile-part loop were removed while preserving the existing warning-and-ignore behavior for invalid TLM markers.
- Done: J2K PLT/PPM/PPT marker readers now parse their marker index bytes from slices. PPM/PPT marker payload storage now uses `to_vec()` instead of allocating then copying through raw pointers; the deeper PPM merge logic still has raw chunk reads/copies and remains a separate cleanup target.
- Done: J2K PPM merge now walks marker payload vectors with slice offsets, reads `Nppm` through value-returning CIO helpers, and builds the merged packet-header buffer with `Vec::extend_from_slice`. Raw marker-buffer copies are gone from `opj_j2k_merge_ppm`, and marker storage is cleared only after the full merge validates successfully.
- Done: J2K PPT merge now concatenates marker payload vectors with `Vec::extend_from_slice` and updates compatibility pointers from owned `ppt_buffer_storage`. Raw marker-buffer copies are gone from `opj_j2k_merge_ppt`.
- Done: J2K TLM/SOT fixed marker serialization now uses header slices and safe CIO writers, including slice `fill(0)` instead of raw `write_bytes`. `opj_j2k_get_sot_values` now returns a tuple through `Option` instead of writing four output pointers, and its callers destructure those values directly.
- Done: J2K RGN/EOC marker byte handling now uses header slices and value-returning CIO reads. `opj_j2k_read_rgn` converts its validated marker payload to a slice instead of walking `p_header_data`, while `opj_j2k_write_rgn` and `opj_j2k_write_eoc` use safe CIO slice writers.
- Done: J2K MCO/CBD marker byte handling now uses mutable/immutable header slices and value-returning CIO helpers. The readers no longer mutate `p_header_data` pointer cursors or seed temporary output variables before raw reads; the writers fill the encoder tile-header buffer through explicit slice offsets.
- Done: J2K MCT marker record read/write now uses slice cursors for fixed marker fields. MCT payload storage is copied with `to_vec()` on read, and the writer only converts the stored payload pointer to a slice after handling the zero-length case explicitly.
- Done: J2K MCC marker record read/write now uses slice cursors and value-returning CIO helpers for marker fixed fields, component index lists, and transform references. The reader no longer mutates `p_header_data` while parsing collections or seeds placeholder output variables for raw byte reads.
- Done: J2K PLT/SOD tile-part writing now uses slice writers for SOD/PLT marker bytes, `copy_within`/`copy_from_slice` for PLT insertion, and `&mut [u8]`/`&mut u32` for `opj_j2k_write_plt_in_memory`. TCD marker-info creation now returns `Box<opj_tcd_marker_info>`, so J2K drops it through normal Rust ownership instead of calling a translated destructor.
- Done: J2K SP-COD/COC and S-QCD/QCC shared payload helpers now take byte slices plus `&mut u32` remaining-size counters. COD/COC/QCD/QCC callers no longer pass raw payload pointers into those helpers, and the helpers use offset cursors with value-returning CIO reads/writes instead of raw byte-helper output parameters.
- Done: J2K tile-part length patching and TLM update writing now use safe CIO slice writers. SOT `Psot` patch sites convert the exact four-byte field to a mutable slice, and `opj_j2k_update_tlm` writes through the encoder-owned TLM `Vec<u8>` storage while maintaining the transitional raw cursor pointer.
- Done: J2K main-header, tile-header, tile-data tail, and tile-specific SOT scan reads now use value-returning CIO slice helpers. `j2k.rs` no longer calls the legacy raw-pointer integer byte helpers `opj_read_bytes_be` or `opj_write_bytes_be`; remaining unsafe in these paths is tied to stream/header buffer and marker-handler pointer boundaries.
- Done: CIO no longer exposes unused raw-pointer integer byte helper wrappers. The original `opj_*bytes*` audit mappings now point at the safe slice/value functions (`opj_write_bytes_*_buf` and `opj_read_bytes_*_buf`), and repository code has no calls to the removed raw wrappers.
- Done: CIO stream constructors now return `Box<Stream>` directly instead of `Option<Box<Stream>>`. The translated impossible allocation-failure branch is gone; Rust allocation either succeeds or panics, and there were no call sites depending on `None`.
- Done: CIO stream writes now take `&[u8]` instead of raw buffer pointers plus lengths. J2K and JP2 stream-write call sites pass slices from stack arrays, `Vec<u8>` storage, or explicit raw-buffer boundaries, so the stream-write API no longer accepts arbitrary caller pointers.
- Done: CIO stream reads now take `&mut [u8]` instead of raw output pointers plus lengths. J2K and JP2 read call sites pass mutable slices from stack arrays, vectors, or explicit transitional raw-buffer boundaries; raw pointer conversion is localized where decoder storage still exposes compatibility pointers.
- Done: `tcd.rs` no longer imports the whole core namespace. It now imports only the DWT/event/J2K/MCT/OpenJPEG/intmath/T1/T2/TGT/thread modules used at the remaining tile-coder boundary.
- Done: `dwt.rs` no longer imports the whole core namespace; it imports only J2K/intmath/sparse-array/TCD/thread dependencies. Its pure norm lookup functions are now safe Rust functions rather than `unsafe fn`, because they only clamp indices and read local tables.
- Done: `jp2.rs`, `t1.rs`, and `j2k.rs` no longer import the whole core namespace. The remaining codec-topology imports are explicit per file, and `rg '^use super::\*;' src/lib/openjp2` now finds no broad core imports.
- Done: DWT resolution and quantization utility APIs now use Rust references instead of raw output pointers. `opj_dwt_max_resolution` takes a `&[opj_tcd_resolution]`, and `opj_dwt_calc_explicit_stepsizes`/`opj_dwt_encode_stepsize` take `&mut opj_tccp`/`&mut opj_stepsize` while writing through owned `stepsizes_storage`.
- Done: TCD encoder tile-size/copy APIs are narrower and more idiomatic. `opj_tcd_get_encoder_input_buffer_size` now takes `&opj_tcd` with a documented raw-field invariant, while `opj_tcd_copy_tile_data` takes `&mut opj_tcd` and `&[u8]` and returns `Result<(), TcdError>` for size mismatch instead of a translated boolean sentinel. Tile input byte traversal now uses slices and native-endian byte conversion rather than casting the input byte pointer to wider integer pointers.
- Done: TCD allocation helpers no longer model impossible Rust allocation failure with translated `bool` returns. `opj_alloc_tile_component_data`, `opj_tcd_code_block_enc_allocate`, `opj_tcd_code_block_enc_allocate_data`, `opj_tcd_reinit_segment`, and `opj_tcd_code_block_dec_allocate` now take references and return unit; callers keep only real validation/error branches.
- Done: TCD decoded-size querying no longer uses `u32::MAX` as an overflow sentinel. `opj_tcd_get_decoded_tile_size` now takes `&opj_tcd` and returns `Result<u32, TcdError>`, while callers branch on `Err` for overflow. `opj_tcd_is_whole_tilecomp_decoding` also takes `&opj_tcd` and indexes component slices instead of accepting a raw TCD pointer.
- Done: TCD decoded tile output now writes through a Rust byte slice. `opj_tcd_update_tile_data` takes `&opj_tcd` and `&mut [u8]`, returns `Result<(), TcdError>` for decoded output-size failures, and serializes native-endian sample bytes with slice writes instead of casting and advancing the destination pointer.
- Done: TCD encode-stage wrappers continue moving away from C boolean sentinels. `opj_tcd_mct_encode` takes `&mut opj_tcd` and returns `Result<(), TcdError>` for custom MCT failures, while `opj_tcd_dc_level_shift_encode` takes `&mut opj_tcd` and returns unit because it never fails under Rust allocation/ownership semantics.
- Done: More TCD stage wrappers now reflect actual error behavior. `opj_tcd_dc_level_shift_decode` takes `&mut opj_tcd` and returns unit because it has no failure path, while `opj_tcd_dwt_encode` and `opj_tcd_t1_encode` take `&mut opj_tcd` and return `Result<(), TcdError>` for lower-stage transform/T1 failures.
- Done: `opj_tcd_dwt_decode` now takes `&mut opj_tcd` and returns `Result<(), TcdError>` for lower DWT decode failures. The remaining TCD boolean-returning functions are now limited to the layer-building routine and the whole-tile predicate rather than generic transform-stage wrappers.
- Done: `opj_tcd_makelayer` now takes `&mut opj_tcd` and a Rust `bool` finalization flag. Its boolean return is documented as "layer allocation unchanged" rather than error status, and the remaining `opj_tcd_* -> bool` surface is only the whole-tile predicate.
- Done: `opj_tcd_is_whole_tilecomp_decoding` is now a safe geometry predicate over `&opj_tcd_tilecomp`, `&opj_image_comp`, and the decode window bounds. The caller performs the remaining raw TCD/image pointer-to-slice conversion once at its existing boundary.
- Done: HT MEL initialization now returns `Result<(), HtDecodeError>` instead of an error-signaling `bool`. The direct HT decode caller preserves the existing malformed-codeblock diagnostic on `Err`, while `mel_init` remains `unsafe` only because it dereferences and advances the raw cleanup-pass byte buffer.
- Done: DWT transform entry points now return `Result<(), DwtError>` instead of error-signaling `bool`: reversible/irreversible encode, whole-tile decode, and partial decode map size-overflow and sparse-array failures explicitly. TCD callers now consume those results and preserve their existing stage-level `TcdError` mapping.
- Done: T2 segment initialization is now a safe, infallible `&mut opj_tcd_cblk_dec` operation returning unit; dead allocation-failure branches at the packet-header caller were removed. T2 packet data read/skip helpers now return `Result<u32, T2Error>` for strict segment-too-long failures and return byte counts directly instead of writing through `p_data_read`.
- Done: T2 decode packet, skip packet, and decode-packets wrappers now return `Result<u32, T2Error>` with byte counts as return values instead of `p_data_read` output pointers. The TCD T2 decode wrapper now returns `Result<u32, TcdError>`, and `opj_tcd_decode_tile` no longer keeps the unused translated `l_data_read` local.
- Done: T2 packet-header decoding now returns `Result<PacketHeader, T2Error>` instead of writing through `p_is_data_present` and `p_data_read` output pointers. Its direct decode/skip packet callers consume the returned data-present flag and byte count directly; remaining `unsafe` is still tied to raw tile, packet-header buffer, PPM/PPT cursor, and packet-info pointers.
- Done: T2 packet encoding now returns byte counts through `Result<u32, T2Error>` instead of `bool` plus `p_data_written`: `opj_t2_encode_packet` and `opj_t2_encode_packets` report packet size directly, encode threshold probes no longer mutate the external byte-count pointer, and the TCD T2 encode wrapper now returns `Result<u32, TcdError>` with `opj_tcd_encode_tile` as the remaining output-count boundary.
- Done: J2K/JP2 thread setup no longer returns an error-signaling `bool`. `opj_j2k_set_threads` now takes `&mut opj_j2k` and returns `Result<(), J2kThreadError>` for invalid setup state or thread-pool creation failure; `opj_jp2_set_threads` forwards that result through `&mut opj_jp2`, and the public OpenJPEG wrapper maps it to `OpenJpegError::ThreadSetupFailed`.
- Done: Infallible JP2 procedure/validation setup helpers are now safe `&mut opj_jp2` unit functions instead of always-true boolean status functions, and callers no longer preserve impossible setup-failure branches. The J2K read-header setup pair (`opj_j2k_setup_decoding_validation` and `opj_j2k_setup_header_reading`) received the same safe `&mut opj_j2k` unit cleanup.
- Done: The remaining public J2K procedure-list setup helpers are now safe `&mut opj_j2k` unit functions: decode, decode-tile, end-compress, encoding-validation, and header-writing setup no longer return always-true `bool` status or carry impossible caller failure branches. The codestream-index tile allocation shim now takes `&mut opj_j2k` and returns unit because `Vec` allocation removed the translated allocation-failure status.
- Done: Event emission no longer reports ignored callback status as a boolean. `EventManager::emit_cstr` and `opj_event_msg` now return unit because all call sites use them for diagnostics only. The unused OpenJPEG file/Windows stubs no longer expose translated boolean status: `opj_seek_from_file` returns `Result<(), StreamError>` and `dll_main` returns unit.
- Done: CIO stream status is now an enum (`Unconfigured`, `Input(Active|End)`, `Output(Active|Error)`) instead of a C-style status-flag struct. `opj_stream_set_read_function` and `opj_stream_set_write_function` now directly pattern-match stream direction and assign callbacks without translated null/early-return scaffolding.
- Done: `sparse_array.rs` no longer exposes raw `i32` buffer pointers or unsafe read/write entry points. Sparse array read/write now take slices, validate strided coverage with `BufferTooSmall`, use an explicit `SparseArrayOperation` enum instead of an `is_read_op` boolean, and DWT callers convert raw scratch/tile/codeblock buffers to slices at their existing unsafe boundary.
- Done: MQC initialization no longer accepts arbitrary raw byte pointers. `opj_mqc_init_enc` takes a mutable byte slice plus the sentinel-backed start offset, decode initialization takes mutable segment slices including the required scratch tail, and T1 now converts raw codeblock/segment storage to slices at its existing unsafe boundary.
- Done: MQC zero-coding context orientation is now a native `u32` field instead of a fake `*const u8` carrying an integer through pointer casts. T1 reads and writes the orientation directly.
- Done: Image header copying no longer clones component sample buffers just to clear them. `opj_copy_image_header` now constructs header-only component records directly, preserving component metadata while leaving sample storage empty under Rust `Vec` ownership.
- Done: Event diagnostics no longer pass raw C-string pointers through `opj_event_msg`. The API now takes `&CStr`, diagnostic call sites pass `c"..."` literals directly, and the remaining unsafe is limited to the transitional nullable/raw `EventManager` pointer boundary.
- Done: MQC decode initialization and finish are now safe slice-boundary operations. `opj_mqc_init_dec`, `opj_mqc_raw_init_dec`, and `opq_mqc_finish_dec` no longer expose unsafe APIs; T1 restores the temporary two-byte decode tail through the live segment slice and carries the PTERM remaining-byte warning as an explicit boolean instead of retaining a translated `mqc.end` raw cursor field.
- Done: J2K/JP2 procedure-list execution no longer reports callback failure as a predicate. `opj_j2k_exec` and `opj_jp2_exec` now return `Result<(), J2kProcedureError/Jp2ProcedureError>`; callers branch on `is_err()`/`is_ok()` at the current outer boolean boundaries while preserving J2K's stop-on-first-failure behavior and JP2's run-all-procedures accumulation behavior.
- Done: T1 code-block decode no longer returns an error-signaling boolean. `opj_t1_decode_cblk` now returns `Result<(), T1DecodeError>` for the unsupported bit-plane path, while HT decode failures are mapped to the same typed decode-result path in the threaded processor. The higher `opj_t1_decode_cblks` `pret` pointer remains for now because it is shared with asynchronous decode jobs until the TCD wait-completion boundary.
- Done: TCD tier-1 decode now propagates T1 decode failure as `Result<(), TcdError>`. `opj_tcd_t1_decode` returns `TcdError::T1DecodeFailed` instead of an error-signaling `bool`, while the remaining outer `opj_tcd_decode_tile` boolean boundary branches on `.is_err()` until that tile-level API is converted.
- Done: TCD tile decode now returns `Result<(), TcdError>` instead of an error-signaling `bool`. `opj_tcd_decode_tile` maps tile data size overflow, invalid partial tile windows, T2/T1/DWT decode failures, and MCT decode failure into explicit `TcdError` variants; the direct J2K tile-decode caller preserves its current outer boolean API by branching on `.is_err()`.
- Done: TCD tile encode now returns the encoded byte count as `Result<u32, TcdError>` instead of `bool` plus a `p_data_written` output pointer. `opj_tcd_encode_tile` maps MCT/DWT/T1/rate-allocation/T2 encode failures into explicit `TcdError` variants, `opj_tcd_rate_allocate_encode` returns `Result<(), TcdError>`, and the direct J2K SOD writer assigns the returned byte count before adding marker bytes.
- Done: TCD rate-allocation cleanup removed the dead `p_data_written` pointer and impossible boolean/`Result` status. `opj_tcd_rateallocate` and `opj_tcd_rate_allocate_encode` are now infallible unit operations for their actual behavior, nullable codestream-info state is represented as `Option<&mut opj_codestream_info>` at this layer, and the fixed-rate path carries `&mut opj_tcd` plus a native `bool` finalization flag.
- Done: J2K SOD writing now returns `Result<u32, J2kSodError>` instead of `bool` plus a `p_data_written` output pointer. `opj_j2k_write_sod` reports output-buffer, tile-encode, and PLT-write failures explicitly, and tile-part writers consume the returned byte count directly while keeping their current outer boolean boundaries.
- Done: J2K tile-part writers now return byte counts as `Result<u32, J2kTilePartError>` instead of `bool` plus `p_data_written`. `opj_j2k_write_first_tile_part` and `opj_j2k_write_all_tile_parts` map SOT/SOD failures explicitly, and `opj_j2k_post_write_tile` consumes the returned counts while preserving its current outer boolean boundary.
- Done: J2K in-memory COC/QCC/POC marker writers no longer use output-count pointer arguments. COC/QCC return `Result<u32, J2kMarkerWriteError>` for lower body-write failures, POC returns its infallible byte count directly, and tile/header writer callers consume returned sizes while preserving their current outer boolean stream-write boundaries.

1. Add Rust enum/newtype definitions without converting all callers:
   - `EventKind`
   - `ProgressionOrder`
   - `StreamStatus`
   - `CodecFormat`
   - `J2kProfile`
2. Convert `event.rs` to `EventManager` and `EventKind`.
3. Convert `function_list.rs` to `ProcedureList<C>`.
4. Convert `bio.rs` to `Bio<'a>` over slices.
5. Convert `tgt.rs` from parent pointers to parent indices.
6. Convert `sparse_array.rs` to owned vectors.
7. Convert `cio.rs` to stream traits and buffered stream.
8. Convert `image.rs` ownership.
9. Convert `pi.rs` ownership and signatures.
10. Convert `tcd.rs`, then `t2/t1/dwt/mct`, then `j2k/jp2`.

This order intentionally starts with small modules that force caller updates, then moves into the codec core after enough ownership primitives exist.
