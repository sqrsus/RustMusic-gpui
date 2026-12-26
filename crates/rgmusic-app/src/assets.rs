//! Embedded visual assets: built-in skin artwork and sheep-theme originals.
//!
//! Raster skin scenes are derived from the legacy `src/skins/presets.ts` SVG
//! scenes and `src/assets/skins/*.jpg` wallpapers, resized to a uniform
//! 1280x800 WebP budget so the exe stays compact and texture memory is bounded.

use gpui::ImageFormat;

use crate::theme::{Skin, ThemeKind};

const WEBP: ImageFormat = ImageFormat::Webp;

pub fn skin_art(skin: Skin) -> (&'static [u8], ImageFormat) {
    let bytes: &'static [u8] = match skin {
        Skin::Starry => &include_bytes!("../assets/skins/starry.webp")[..],
        Skin::Aurora => &include_bytes!("../assets/skins/aurora.webp")[..],
        Skin::Sunset => &include_bytes!("../assets/skins/sunset.webp")[..],
        Skin::Ink => &include_bytes!("../assets/skins/ink.webp")[..],
        Skin::Neon => &include_bytes!("../assets/skins/neon.webp")[..],
        Skin::Forest => &include_bytes!("../assets/skins/forest.webp")[..],
        Skin::Snow => &include_bytes!("../assets/skins/snow.webp")[..],
        Skin::Desert => &include_bytes!("../assets/skins/desert.webp")[..],
        Skin::Sakura => &include_bytes!("../assets/skins/sakura.webp")[..],
        Skin::Abyss => &include_bytes!("../assets/skins/abyss.webp")[..],
        Skin::Wheat => &include_bytes!("../assets/skins/wheat.webp")[..],
        Skin::Firefly => &include_bytes!("../assets/skins/firefly.webp")[..],
        Skin::Vinyl => &include_bytes!("../assets/skins/vinyl.webp")[..],
        Skin::XmasNight => &include_bytes!("../assets/skins/xmas-night.webp")[..],
        Skin::XmasHearth => &include_bytes!("../assets/skins/xmas-hearth.webp")[..],
    };
    (bytes, WEBP)
}

pub fn sheep_emblem(kind: ThemeKind) -> &'static [u8] {
    match kind {
        ThemeKind::Light => &include_bytes!("../assets/sheep/sheep-emblem-light.webp")[..],
        ThemeKind::Dark => &include_bytes!("../assets/sheep/sheep-emblem-dark.webp")[..],
    }
}

pub fn sheep_hero(kind: ThemeKind) -> &'static [u8] {
    match kind {
        ThemeKind::Light => &include_bytes!("../assets/sheep/sheep-hero-light.webp")[..],
        ThemeKind::Dark => &include_bytes!("../assets/sheep/sheep-hero-dark.webp")[..],
    }
}

pub fn sheep_mountains(kind: ThemeKind) -> &'static [u8] {
    match kind {
        ThemeKind::Light => &include_bytes!("../assets/sheep/mountains-light.webp")[..],
        ThemeKind::Dark => &include_bytes!("../assets/sheep/mountains-dark.webp")[..],
    }
}

pub fn sheep_album_art() -> &'static [u8] {
    include_bytes!("../assets/sheep/album-art.webp")
}

pub fn sheep_brocade() -> &'static [u8] {
    include_bytes!("../assets/sheep/brocade.svg")
}

pub fn sheep_waves() -> &'static [u8] {
    include_bytes!("../assets/sheep/waves.svg")
}

/// A compact preview thumbnail for the skin picker: reuse the full artwork for
/// now, decoded through the shared bounded texture cache.
pub fn skin_thumb_key(skin: Skin) -> String {
    format!("skin:{}", skin.key())
}
