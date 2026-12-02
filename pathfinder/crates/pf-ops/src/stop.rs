//! The handle a supervisor ends a loop with, and Ctrl-C as one.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;

/// A flag shared by every clone: set it once and every loop holding a clone
/// ends at its next look, which is within a tenth of a second.
///
/// A stop taken from [`Stop::on_signals`] is also set by SIGINT and SIGTERM.
#[derive(Debug, Clone, Default)]
pub struct Stop {
    flag: Arc<AtomicBool>,
    signals: bool,
}

impl Stop {
    pub fn new() -> Stop {
        Stop::default()
    }

    /// Installs handlers for SIGINT and SIGTERM and returns a stop they set.
    ///
    /// The first signal asks every loop to end cleanly: a recorder flushes
    /// its files, a sequence runs its `finally` steps. A second one, for a
    /// loop that cannot end because no tick comes, kills the process as the
    /// signal would have without a handler.
    pub fn on_signals() -> std::io::Result<Stop> {
        signals::install()?;
        Ok(Stop {
            flag: Arc::new(AtomicBool::new(false)),
            signals: true,
        })
    }

    pub fn stop(&self) {
        self.flag.store(true, SeqCst);
    }

    pub fn is_stopped(&self) -> bool {
        self.flag.load(SeqCst) || (self.signals && signals::SIGNALLED.load(SeqCst))
    }
}

/// Signal handling through the C library's `signal`, which std already links
/// on Linux, so it needs no crate. The handler only stores to an atomic, or
/// on a second signal restores the default and raises it again; `signal` and
/// `raise` are both async-signal-safe.
mod signals {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

    pub static SIGNALLED: AtomicBool = AtomicBool::new(false);

    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    const SIG_DFL: usize = 0;
    const SIG_ERR: usize = usize::MAX;

    extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
        fn raise(sig: i32) -> i32;
    }

    extern "C" fn on_signal(sig: i32) {
        if SIGNALLED.swap(true, SeqCst) {
            // SAFETY: both calls are async-signal-safe and take plain
            // integers.
            unsafe {
                signal(sig, SIG_DFL);
                raise(sig);
            }
        }
    }

    pub fn install() -> std::io::Result<()> {
        let handler = on_signal as extern "C" fn(i32) as usize;
        for sig in [SIGINT, SIGTERM] {
            // SAFETY: `handler` is an `extern "C" fn(i32)`, which is what
            // `signal` takes, and it does only async-signal-safe work.
            if unsafe { signal(sig, handler) } == SIG_ERR {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    }
}
