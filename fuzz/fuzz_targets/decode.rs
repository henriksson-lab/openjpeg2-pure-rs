#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "logic/decode.rs"]
mod logic;
#[path = "logic/common.rs"]
mod common;
mod catcher;

fuzz_target!(|data: &[u8]| catcher::run("decode", data, logic::run));
