//! Single-instance guard.

pub use single_instance::SingleInstance;

pub const INSTANCE_NAME: &str = "RGmusic-GPUI";

/// Outcome of acquiring the per-user single-instance lock.
///
/// "Already running" and "failed to create the lock" are kept distinct so
/// startup can activate the existing window in the first case while still
/// allowing the app to start (with a logged warning) in the second.
pub enum AcquireOutcome {
    Acquired(SingleInstance),
    AlreadyRunning,
    Failed(String),
}

pub fn acquire() -> AcquireOutcome {
    match SingleInstance::new(INSTANCE_NAME) {
        Ok(guard) if guard.is_single() => AcquireOutcome::Acquired(guard),
        Ok(_) => AcquireOutcome::AlreadyRunning,
        Err(err) => AcquireOutcome::Failed(err.to_string()),
    }
}

/// Bring the main window of an already-running instance to the foreground.
pub fn activate_existing() {
    let hwnd = crate::win::find_window_by_title("RGmusic");
    if hwnd != 0 {
        crate::win::restore_window(hwnd);
    } else {
        log::warn!("[single-instance] existing instance found but main window was not located");
    }
}
