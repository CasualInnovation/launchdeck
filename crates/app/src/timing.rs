//! Startup timing for `LAUNCHDECK_TIMING=1`: milliseconds since the process started, printed when
//! the first window is shown and when the first terminal prints something.
use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// Call first thing in `main`.
pub fn start() {
    START.get_or_init(Instant::now);
}

pub fn enabled() -> bool {
    std::env::var_os("LAUNCHDECK_TIMING").is_some()
}

/// Print `what` with the time since `start()`, when timing is enabled.
pub fn mark(what: &str) {
    if enabled() {
        if let Some(s) = START.get() {
            eprintln!("startup: {what} at {} ms", s.elapsed().as_millis());
        }
    }
}
