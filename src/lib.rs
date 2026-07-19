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

#[path = "lib/openjp2/mod.rs"]
pub mod openjp2;
