//! Keep a single libFuzzer process running past *unwinding* panics: each panic
//! is caught, and the smallest input seen per panic location is saved as
//! fuzz/artifacts/<target>/panic-<file_line>.bin (plus a .txt with the message).
//! Non-unwinding failures (UB precondition checks, ASan reports, OOM, timeouts,
//! stack overflow) still terminate the process; fuzz/run_seq.sh restarts it.
use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}
static HOOK: Once = Once::new();

pub fn run(target: &'static str, data: &[u8], f: impl FnOnce(&[u8])) {
    HOOK.call_once(|| {
        panic::set_hook(Box::new(move |info| {
            let loc = info
                .location()
                .map(|l| format!("{}_{}", l.file().rsplit('/').next().unwrap_or("?"), l.line()))
                .unwrap_or_else(|| "unknown".into());
            let msg = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_default();
            let dir = format!("{}/artifacts/{target}", env!("CARGO_MANIFEST_DIR"));
            let _ = std::fs::create_dir_all(&dir);
            let bin = format!("{dir}/panic-{loc}.bin");
            let cur = INPUT.with(|i| i.borrow().clone());
            // Input may be from a worker thread (empty INPUT); fall back to main.
            let keep = match std::fs::metadata(&bin) {
                Ok(m) => !cur.is_empty() && (cur.len() as u64) < m.len(),
                Err(_) => true,
            };
            if keep {
                let _ = std::fs::write(&bin, &cur);
                let _ = std::fs::write(format!("{dir}/panic-{loc}.txt"), format!("{info}\n{msg}\n"));
                eprintln!("NEW/SMALLER PANIC {loc}: {msg}");
            }
        }));
    });
    INPUT.with(|i| *i.borrow_mut() = data.to_vec());
    let _ = panic::catch_unwind(AssertUnwindSafe(|| f(data)));
}
