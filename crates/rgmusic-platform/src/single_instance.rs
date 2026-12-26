//! Single-instance guard.

pub use single_instance::SingleInstance;

pub const INSTANCE_NAME: &str = "RGmusic-GPUI";

pub fn acquire() -> Option<SingleInstance> {
    match SingleInstance::new(INSTANCE_NAME) {
        Ok(guard) if guard.is_single() => Some(guard),
        Ok(_) => None,
        Err(err) => {
            log::warn!("[single-instance] {err}");
            None
        }
    }
}
