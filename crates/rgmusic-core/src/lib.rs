//! RGmusic core crate.
//!
//! This crate contains every piece of business logic that does not depend on a
//! concrete UI toolkit. It must never depend on `gpui` or any other UI framework.

pub mod app_core;
pub mod api;
pub mod bilibili;
pub mod cover;
pub mod credentials;
pub mod db;
pub mod engine;
pub mod eq;
pub mod events;
pub mod fs_util;
pub mod fx;
pub mod host;
pub mod kugou;
pub mod library;
pub mod lyrics;
pub mod lyric_util;
pub mod models;
pub mod navidrome;
pub mod net;
pub mod netease;
pub mod online_search;
pub mod player;
pub mod provider_auth;
pub mod qq;
pub mod qrc;
pub mod quality_audit;
pub mod recognize;
pub mod session;
pub mod smtc;
pub mod stage_clock;
pub mod streaming;
pub mod symdec;
pub mod ui_helpers;
pub mod update_state;
pub mod updater;

#[cfg(windows)]
pub mod wasapi_out;
#[cfg(not(windows))]
#[path = "wasapi_out_stub.rs"]
pub mod wasapi_out;

pub use app_core::AppCore;
pub use events::{CoreEvent, EventBus};

#[cfg(test)]
mod player_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod ui_helpers_tests;
#[cfg(test)]
mod stage_clock_tests;
#[cfg(test)]
mod state_machine_tests;
