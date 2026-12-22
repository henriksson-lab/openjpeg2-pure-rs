#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "logic/decode_api.rs"]
mod logic;
#[path = "logic/check.rs"]
mod check;
#[path = "logic/common.rs"]
mod common;
mod catcher;

fuzz_target!(|data: &[u8]| catcher::run("decode_api", data, logic::run));
