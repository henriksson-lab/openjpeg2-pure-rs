#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "logic/encode.rs"]
mod logic;
mod catcher;

fuzz_target!(|data: &[u8]| catcher::run("encode", data, logic::run));
