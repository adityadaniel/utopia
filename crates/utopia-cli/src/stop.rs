use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn request_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

pub fn install_handlers() {
    STOP.store(false, Ordering::SeqCst);
    // SAFETY: `request_stop` only stores to an atomic, which is async-signal-safe.
    unsafe {
        libc::signal(
            libc::SIGTERM,
            request_stop as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGINT,
            request_stop as *const () as libc::sighandler_t,
        );
    }
}

pub fn requested() -> bool {
    STOP.load(Ordering::SeqCst)
}

pub struct DiscoveryGuard(pub PathBuf);

impl Drop for DiscoveryGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
