//! Platform media-session message types.
//!
//! The actual SMTC / MPRIS integration lives in `rgmusic-platform`; the core
//! only needs the message type used by the engine.

use crate::engine::TrackInfo;

pub enum SmtcMsg {
    Update {
        info: Option<TrackInfo>,
        playing: bool,
        pos_ms: u64,
    },
    Position { playing: bool, pos_ms: u64 },
    RefreshCover,
}
