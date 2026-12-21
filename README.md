# openjpeg2-pure-rs

Pure Rust translation of OpenJPEG `libopenjp2` for JPEG 2000 / HTJ2K.

* 2026-08-15: Faster API added
* 2026-08-01: CI added
* 2026-07-29: after many iterations, consider this crate ready for early adoption.

## Status

- Decodes and encodes J2K codestreams and JP2/JPH files.
- Supports reversible 5/3 and irreversible 9/7 DWT, RCT/ICT color transforms, MQ tier-1/tier-2 coding, and HTJ2K block decoding.
- Provides one clean public API in `openjp2`; translated OpenJPEG internals are not part of the supported public surface.
- Uses a pure-`std` worker pool for multi-threaded decode/encode.
- Uses runtime-dispatched SIMD on x86/x86_64 where available, with scalar fallbacks for other targets.

## Below is a blurb that we should add to all our crates; it is the latest version
## ⚠ This is an LLM-mediated faithful (hopefully) translation, not the original code!

Most users should probably first see if the existing original code works for them, unless they have
reason otherwise. The original source may have newer features and it has had more love in terms of
fixing bugs. For valid input we aim for byte-exact output with the original, for the sake of reproducibility.
For this crate, upstream is thinly maintained, so we treat it as the reference only for sensible
scenarios: malformed input gets a clean error rather than replicating crashes, and clear upstream bugs
are fixed and listed under [Known differences from OpenJPEG](#known-differences-from-openjpeg).
(but then we might have added a few more bugs in the process)

There are however cases when you might prefer this Rust version. We generally agree with
[this manifesto](https://rewrites.bio/) but more specifically:

* We have had many issues with ensuring that our software works using existing containers (Docker,
  PodMan, Singularity). One size does not fit all and it eats our resources trying to keep up with
  every way of delivering software
* Common package managers do not work well. It was great when we had a few Linux distributions with
  stable procedures, but now there are just too many ecosystems (Homebrew, Conda). Conda has an
  NP-complete resolver which does not scale. Homebrew is only so-stable. And our dependencies in
  Python still break. These can no longer be considered professional serious options. Meanwhile, Cargo
  enables multiple versions of packages to be available, even within the same program(!)
* The future is the web. We deploy software in the web browser, and until now that has meant
  Javascript. This is a language where even the == operator is broken. Typescript is one step up, but
  a game changer is the ability to compile Rust code into webassembly, enabling performance and
  sharing of code with the backend. Translating code to Rust enables new ways of deployment and
  running code in the browser has especial benefits for science - researchers do not have deep pockets
  to run servers, so pushing compute to the user enables deployment that otherwise would be impossible
* Old CLI-based utilities are bad for the environment(!). A large amount of compute resources are
  spent creating and communicating via small files, which we can bypass by using code as libraries.
  Even better, we can avoid frequent reloading of databases by hoisting this stage, with up to 100x
  speedups in some cases. Less compute means faster compute and less electricity wasted
* LLM-mediated translations may actually be safer to use than the original code. This article shows
  that
  [running the same code on different operating systems can give somewhat different answers](https://doi.org/10.1038/nbt.3820).
  This is a gap that Rust+Cargo can reduce. Typesafe interfaces also reduce coding mistakes and error
  handling, as opposed to typical command-line scripting

But:

* **LLM-mediated translation should still be considered experimental**. The LLM technology is immature and has
  sharp corners. But there are opportunities to reap, and the genie is not going back into the bottle.
  This translation is as much aimed to learn how to improve the translation technology and get feedback
  on the results.
* Translations are not endorsed by the original authors unless otherwise noted. **Do not send bug
  reports to the original developers**. Use our Github issues page instead.
* **Do not trust the benchmarks on this page**. They are used to audit the translation and not aimed to be precise
* **If you want improved performance, you should use this crate as a library, not as a CLI utility**.
  By calling the code directly you avoid startup cost and the need to read/write the results. You also
  get type-safety, and it will be easier to have multiple versions installed in parallel.
* **Check the original Github pages for information about the package**. This README is kept sparse on
  purpose. It is not meant to be the primary source of information.
* **If you are the author of the original code and wish to move to Rust, you can obtain ownership of
  this repository and crate**. Until then, our commitment is to offer an as-faithful-as-possible
  translation of a snapshot of your code. If we find serious bugs, we will report them to you.
  Logical bugs that affect valid input are otherwise replicated, to ensure comparability across studies
  that claim to use package XYZ v.666 (for this crate, see the exceptions listed below). Think of this like a fancy Ubuntu .deb-package of your software - that is how we
  treat it

This blurb might be out of date. Go to
[this page](https://github.com/henriksson-lab/rustification) for the latest information and further
information about how we approach translation.


## Build

```sh
cargo build --release
cargo test
```

The `openjp2` CLI is built with the crate:

```sh
target/release/openjp2 info input.j2k
target/release/openjp2 decode input.j2k output.pgm
target/release/openjp2 decode input.jp2 output.ppm --threads 4
```

An internal DWT benchmark binary is excluded from default builds:

```sh
cargo run --release --features internal-benches --bin bench_dwt_rs -- -decode -check
```

## Library API

Use the high-level facade in [`openjp2`](src/lib/api.rs) for ordinary decoding and encoding:

```rust
use openjp2::{ColorSpace, Decoder, EncodeOptions, Encoder, Format, Image, ImageComponent};

let bytes = std::fs::read("in.jp2")?;
let format = Format::detect(&bytes).unwrap_or(Format::J2k);
let image = Decoder::new(format)?.with_threads(4).decode(bytes)?;

println!(
    "{}x{}, {} components",
    image.width,
    image.height,
    image.components.len()
);

// Component samples are stored as i32 planes.
let first_component = &image.components[0].data;

let source = Image::new(
    1,
    1,
    ColorSpace::Greyscale,
    vec![ImageComponent::new(1, 1, 8, false, vec![128])?],
)?;
let codestream: Vec<u8> = Encoder::encode(&source, &EncodeOptions::default())?;
```

Runnable examples:

```sh
cargo run --release --example encode -- out.j2k
cargo run --release --example decode -- out.j2k out.ppm
```

## Packed 8-bit Decode

For callers that need packed bytes instead of component planes, use `Decoder::decode_to_u8`:

```rust
use openjp2::{DecodeOptions, Decoder, Format, OutputFormat, Upsampling};
use std::num::NonZeroUsize;

let bytes = std::fs::read("in.j2k")?;
let decoded = Decoder::decode_to_u8(
    &bytes,
    DecodeOptions {
        format: Format::J2k,
        threads: 0,
        output: OutputFormat::Interleaved8 {
            channels: NonZeroUsize::new(3).unwrap(),
        },
        upsampling: Upsampling::Nearest,
        expected: None,
    },
)?;

println!("{}x{} packed bytes", decoded.width, decoded.height);
```

Packed decode does not apply color conversion automatically. For example, YCbCr codestream components are emitted as Y, Cb, Cr unless the caller explicitly converts them.

## Validation

The test suite includes unit tests, lossless encode/decode round trips, and a decode parity gate against fixture baselines captured from the OpenJPEG C reference:

```sh
cargo test
bash tools/parity_check.sh
```

The decoder is byte-exact against the C reference on the checked fixture set, except for a known +/-1 rounding difference on some 9/7 lossy images caused by floating-point operation ordering.

## Known differences from OpenJPEG

Output on valid, conformant codestreams is intended to be byte-exact with OpenJPEG (see Validation).
Deliberate differences:

- **Malformed or hostile input** returns an error instead of reproducing upstream crashes, heap
  overflows, out-of-bounds reads, infinite loops or header-driven multi-gigabyte allocations. Where
  upstream merely warns and continues (e.g. a corrupt code-block is zeroed), that tolerance is kept.
- **HTJ2K region decoding** (`Decoder::decode_region*`) returns the decoded samples; upstream returns
  a flat (all mid-grey) region for HT code-blocks.
- **MQ encoder output buffer**: tiny code-blocks with many terminated passes (e.g. `TERMALL`) no longer
  overflow the code-block buffer (upstream issue #1283); the buffer grows instead.
- **Custom multi-component transforms** (MCT/MCC markers) require every affected component to hold
  enough samples; upstream checks only the first three and can overflow the heap.
- **Matrix inversion** for custom MCT treats a zero or NaN final pivot as singular instead of producing
  an inf/NaN matrix.
- **Precinct indices** outside the precinct grid in RPCL/PCRL/CPRL progressions are skipped instead of
  being accessed out of bounds.
- **Packet headers** with a zero pass count, or more than 8192 segments in one code-block, are rejected
  (upstream loops forever allocating segments).
- **User-supplied fixed-quality layer matrices** (`cp_matrice`) that decrease from one layer to the next
  are clamped instead of reading out of bounds.
- **Encoder parameter validation**: invalid images and options (e.g. precision outside 1..=24, more than
  100 rates, out-of-range resolution counts) return an error up front.

## Benchmarks

The repository includes `tools/benchmark.sh` for comparing the Rust CLI with OpenJPEG `opj_decompress`. Current local results show:

- Rust single-threaded decode is usually somewhat slower than optimized C on large HTJ2K fixtures.
- Rust multi-threaded decode scales better on the tested HTJ2K fixtures and is faster than C at 8 threads there.
- Peak RSS is comparable to the C reference on the tested fixtures.

Benchmark results are hardware-sensitive. Re-run the script on the target machine before making performance claims.

## Translation Source

- Upstream project: OpenJPEG, `openjpeg/src/lib/openjp2`
- Upstream git hash: `402ef5862195b177ea0a7788f2a6ef2804e62285`
- Initial scope: core `OPENJPEG_SRCS` from OpenJPEG's `src/lib/openjp2/CMakeLists.txt`

## Citation

This project translates OpenJPEG. You can cite the upstream project as:

> OpenJPEG Project. OpenJPEG: an open-source JPEG 2000 codec. https://www.openjpeg.org/

If you use our translation, we recommend that you also cite the precise version you use. If you link to [crates.io](http://crates.io), you can cite the version number;
but if you link to our Git repository, for reproducibility, it is better that you provide the URL to the repository and git hash (Github lists it high up on the page as 7 letters, under Code button, e.g. '21751cd')

In addition, we appreciate if you cite the paper below describing the translation approach. If for some reason you struggle with journal citation limits, please prioritizing citing the original software over our translation paper.

> Johan Henriksson. Static analysis-guided agentic AI translation enables Rust as a full stack bioinformatics language. arXiv:2608.13029, 2026. https://doi.org/10.48550/arXiv.2608.13029


## License

2-clause BSD. See `LICENSE`
