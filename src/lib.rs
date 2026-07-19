#![deny(unsafe_op_in_unsafe_fn)]
#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused_imports,
    unused_variables
)]
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]
// Clippy lints that are inherent to this being a faithful, byte-exact translation
// of the OpenJPEG C reference. Each was reviewed; "fixing" them would either break
// the `dd__off` bit-buffer macro (auto-fix drops its loop index) or diverge from the
// C control flow / arithmetic the parity gate pins.
#![allow(
    // `>= y + 1` / range-loop index patterns live inside the dd__off macro loops;
    // clippy's rewrites move the index out of the macro's scope and fail to compile.
    clippy::int_plus_one,
    clippy::needless_range_loop,
    // Faithful C branch structure: identical arms in gain/quant lookup cascades, and
    // one-sided `thresh - x < EPSILON` rate-allocation tests (NOT approx-equality).
    clippy::if_same_then_else,
    clippy::float_equality_without_abs,
    // Faithful C boolean expressions / copy loops that clippy cannot mechanically
    // simplify without changing the translated form.
    clippy::nonminimal_bool,
    clippy::manual_memcpy,
    // Translated fns mirror C's `int` success convention as `Result<_, ()>`, and the
    // c2rust-generated signatures carry inherently complex types.
    clippy::result_unit_err,
    clippy::type_complexity
)]

#[path = "lib/openjp2/mod.rs"]
pub mod openjp2;
