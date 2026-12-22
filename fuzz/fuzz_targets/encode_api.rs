#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "logic/encode_api.rs"]
mod logic;
#[path = "logic/check.rs"]
mod check;
mod catcher;

fuzz_target!(|data: &[u8]| catcher::run("encode_api", data, logic::run));
