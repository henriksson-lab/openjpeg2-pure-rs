#![no_main]
use libfuzzer_sys::fuzz_target;

#[path = "logic/inspect.rs"]
mod logic;
#[path = "logic/check.rs"]
mod check;
mod catcher;

fuzz_target!(|data: &[u8]| catcher::run("inspect", data, logic::run));
