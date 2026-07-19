//! Decode-parity integration test.
//!
//! Runs the committed `tools/parity_check.sh` gate (decode each HTJ2K fixture
//! with the CLI, md5 the output against the byte-exact-with-C baseline) as part
//! of `cargo test`. Skips gracefully when the (git-ignored, downloadable) test
//! data is absent, so `cargo test` still passes in a clean checkout.
//!
//! Fetch the fixtures with `tools/fetch_htj2k_testdata.sh` (or set OPJ_TESTDATA).

use std::path::Path;
use std::process::Command;

#[test]
fn decode_parity_against_baseline() {
    let root = env!("CARGO_MANIFEST_DIR");
    let testdata =
        std::env::var("OPJ_TESTDATA").unwrap_or_else(|_| format!("{root}/testdata/htj2k"));
    if !Path::new(&testdata).is_dir() {
        eprintln!(
            "skipping parity test: no fixtures at {testdata} (run tools/fetch_htj2k_testdata.sh)"
        );
        return;
    }

    let status = Command::new("bash")
        .arg(format!("{root}/tools/parity_check.sh"))
        .arg(&testdata)
        .status()
        .expect("failed to run tools/parity_check.sh");

    assert!(
        status.success(),
        "decode parity gate failed (see output above)"
    );
}
