#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "logic/decode_api.rs"]
mod logic;
mod catcher;

fuzz_target!(|data: &[u8]| catcher::run("decode_api", data, logic::run));
