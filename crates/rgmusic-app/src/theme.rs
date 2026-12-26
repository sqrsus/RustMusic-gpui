//! Design tokens and appearance presets for the GPUI shell.

use std::path::PathBuf;

use gpui::{
    linear_color_stop, linear_gradient, px, rgb, rgba, Background, Pixels, Rgba,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeKind {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeStyle {
    Standard,
    Skeuo,
    Liquid,
    Sheep,
}

impl ThemeStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "标准",
            Self::Skeuo => "拟物",
            Self::Liquid => "液态",
            Self::Sheep => "羊羊",
        }
    }
    pub const ALL: [Self; 4] = [Self::Standard, Self::Skeuo, Self::Liquid, Self::Sheep];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skin {
    Starry,
    Aurora,
    Sunset,
    Ink,
    Neon,
    Forest,
    Snow,
    Desert,
    Sakura,
    Abyss,
    Wheat,
    Firefly,
    Vinyl,
    XmasNight,
    XmasHearth,
}

impl Skin {
    pub const ALL: [Self; 15] = [
        Self::Starry,
        Self::Aurora,
        Self::Sunset,
        Self::Ink,
        Self::Neon,
        Self::Forest,
        Self::Snow,
        Self::Desert,
        Self::Sakura,
        Self::Abyss,
        Self::Wheat,
        Self::Firefly,
        Self::Vinyl,
        Self::XmasNight,
        Self::XmasHearth,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Starry => "starry",
            Self::Aurora => "aurora",
            Self::Sunset => "sunset",
            Self::Ink => "ink",
            Self::Neon => "neon",
            Self::Forest => "forest",
            Self::Snow => "snow",
            Self::Desert => "desert",
            Self::Sakura => "sakura",
            Self::Abyss => "abyss",
            Self::Wheat => "wheat",
            Self::Firefly => "firefly",
            Self::Vinyl => "vinyl",
            Self::XmasNight => "xmas-night",
            Self::XmasHearth => "xmas-hearth",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Starry => "星夜",
            Self::Aurora => "极光",
            Self::Sunset => "晚霞",
            Self::Ink => "水墨",
            Self::Neon => "霓虹",
            Self::Forest => "晨林",
            Self::Snow => "初雪",
            Self::Desert => "大漠",
            Self::Sakura => "樱雨",
            Self::Abyss => "深海",
            Self::Wheat => "麦浪",
            Self::Firefly => "萤火",
            Self::Vinyl => "黑胶",
            Self::XmasNight => "圣诞夜",
            Self::XmasHearth => "暖冬壁炉",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Starry => "静谧深蓝 · 山月相伴",
            Self::Aurora => "寒夜雪原 · 光幕流动",
            Self::Sunset => "海面落日 · 云霞归鸟",
            Self::Ink => "远山淡影 · 留白朱砂",
            Self::Neon => "合成波 · 网格都市",
            Self::Forest => "雾中林线 · 斜阳流萤",
            Self::Snow => "冬日暮雪 · 灯火可亲",
            Self::Desert => "长河落日 · 沙丘驼影",
            Self::Sakura => "春山樱雪 · 落英缤纷",
            Self::Abyss => "光柱入海 · 鲸游深蓝",
            Self::Wheat => "金色麦田 · 暮色四合",
            Self::Firefly => "夏夜塘畔 · 流萤点点",
            Self::Vinyl => "聆听室 · 唱片与频谱",
            Self::XmasNight => "冬夜雪村 · 圣诞树与雪橇",
            Self::XmasHearth => "烛火红丝绒 · 雪窗与壁炉",
        }
    }

    /// ARGB start/end used for the GPUI background approximation.
    pub fn colors(self) -> (u32, u32) {
        match self {
            Self::Starry => (0x080d28ff, 0x2c3a6eff),
            Self::Aurora => (0x040b18ff, 0x0d3542ff),
            Self::Sunset => (0x2a1545ff, 0xf3aa84ff),
            Self::Ink => (0xf5f1e6ff, 0xd9cfb8ff),
            Self::Neon => (0x0c0322ff, 0x4c1168ff),
            Self::Forest => (0xf2eecfff, 0x8fbe9bff),
            Self::Snow => (0x1c2740ff, 0xcfd9eaff),
            Self::Desert => (0xf6c47aff, 0x8c4a2fff),
            Self::Sakura => (0xffe3eeff, 0xf4a7c0ff),
            Self::Abyss => (0x02121fff, 0x0a4a63ff),
            Self::Wheat => (0xf5d98aff, 0xb8742fff),
            Self::Firefly => (0x0b1a24ff, 0x2c5a4aff),
            Self::Vinyl => (0x1b1512ff, 0x5b3a2aff),
            Self::XmasNight => (0x0b1730ff, 0x2c4a6aff),
            Self::XmasHearth => (0x2a1410ff, 0x7a3a24ff),
        }
    }

    /// Whether this skin has a dedicated audio-reactive accent design.
    /// `Vinyl` reproduces the legacy 36-band spectrum + ripple motif;
    /// other skins share a subtle ambient pulse.
    pub fn supports_fx(self) -> bool {
        matches!(self, Self::Vinyl | Self::Neon | Self::Aurora | Self::Firefly)
    }

    pub fn preferred_kind(self) -> ThemeKind {
        match self {
            Self::Ink | Self::Forest | Self::Sakura | Self::Wheat | Self::Desert => {
                ThemeKind::Light
            }
            _ => ThemeKind::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub kind: ThemeKind,
    pub style: ThemeStyle,
    pub skin: Option<Skin>,
    pub accent_custom: Option<u32>,
    pub bg: Rgba,
    pub bg_soft: Rgba,
    pub bg_elevated: Rgba,
    pub bg_sidebar: Rgba,
    pub bg_player: Rgba,
    pub bg_hover: Rgba,
    pub bg_active: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub text: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub accent_text: Rgba,
    pub success: Rgba,
    pub danger: Rgba,
}

fn default_skin_opacity() -> u8 {
    70
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearancePrefs {
    pub kind: ThemeKind,
    pub style: ThemeStyle,
    pub skin: Option<Skin>,
    pub accent: Option<u32>,
    #[serde(default)]
    pub custom_skin: Option<String>,
    #[serde(default = "default_skin_opacity")]
    pub skin_opacity: u8,
    #[serde(default = "default_true")]
    pub fx_enabled: bool,
}

impl Default for AppearancePrefs {
    fn default() -> Self {
        Self {
            kind: ThemeKind::Light,
            style: ThemeStyle::Standard,
            skin: None,
            accent: None,
            custom_skin: None,
            skin_opacity: default_skin_opacity(),
            fx_enabled: true,
        }
    }
}

impl AppearancePrefs {
    pub fn load() -> Self {
        let Ok(raw) = std::fs::read_to_string(prefs_path()) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let path = prefs_path();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, raw);
        }
    }

    pub fn update(f: impl FnOnce(&mut Self)) {
        let mut prefs = Self::load();
        f(&mut prefs);
        prefs.save();
    }
}

fn prefs_path() -> PathBuf {
    if let Ok(dir) = std::env::var("RGMUSIC_APPDATA") {
        return PathBuf::from(dir).join("appearance.json");
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("RGmusic").join("appearance.json");
    }
    std::env::temp_dir().join("rgmusic-appearance.json")
}

impl Theme {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn standard(kind: ThemeKind) -> Self {
        Self::new(kind, ThemeStyle::Standard, None)
    }

    pub fn new(kind: ThemeKind, style: ThemeStyle, skin: Option<Skin>) -> Self {
        let mut theme = Self::palette(kind, style);
        theme.style = style;
        theme.skin = skin;
        if let Some(skin) = skin {
            theme = theme.skin_surfaces(skin);
        }
        theme
    }

    fn palette(kind: ThemeKind, style: ThemeStyle) -> Self {
        match style {
            ThemeStyle::Skeuo if kind == ThemeKind::Light => Self {
                kind,
                style,
                skin: None,
                accent_custom: None,
                bg: rgb(0xece3d2),
                bg_soft: rgb(0xe3d8c3),
                bg_elevated: rgb(0xfaf4e8),
                bg_sidebar: rgb(0xf1e8d8),
                bg_player: rgb(0xf8f1e4),
                bg_hover: rgb(0xe7dcc8),
                bg_active: rgb(0xf0e0c0),
                border: rgb(0xc8b89a),
                border_strong: rgb(0xb09a76),
                text: rgb(0x3b2d20),
                text_secondary: rgb(0x6d5a43),
                text_muted: rgb(0x9a866d),
                accent: rgb(0xb47b2f),
                accent_soft: rgb(0xf0dfbd),
                accent_text: rgb(0xfffaf0),
                success: rgb(0x4f8a54),
                danger: rgb(0xb84a3a),
            },
            ThemeStyle::Skeuo => Self {
                kind,
                style,
                skin: None,
                accent_custom: None,
                bg: rgb(0x1d1814),
                bg_soft: rgb(0x29221c),
                bg_elevated: rgb(0x352b22),
                bg_sidebar: rgb(0x221c17),
                bg_player: rgb(0x2e251d),
                bg_hover: rgba(0xffe0b022),
                bg_active: rgb(0x4a3927),
                border: rgb(0x4a3b2b),
                border_strong: rgb(0x6b5540),
                text: rgb(0xf8eeda),
                text_secondary: rgb(0xd2bea2),
                text_muted: rgb(0x9c886f),
                accent: rgb(0xd6a24a),
                accent_soft: rgb(0x4a3720),
                accent_text: rgb(0x24180b),
                success: rgb(0x7abf86),
                danger: rgb(0xe0705e),
            },
            ThemeStyle::Liquid if kind == ThemeKind::Light => Self {
                kind,
                style,
                skin: None,
                accent_custom: None,
                bg: rgb(0xedf5ff),
                bg_soft: rgba(0xffffff66),
                bg_elevated: rgba(0xffffffd9),
                bg_sidebar: rgba(0xf4f9ffcc),
                bg_player: rgba(0xffffffd9),
                bg_hover: rgba(0x9fd8ff40),
                bg_active: rgba(0x7cc6ff40),
                border: rgba(0x7da7cc55),
                border_strong: rgba(0x5f8fb866),
                text: rgb(0x102333),
                text_secondary: rgb(0x456278),
                text_muted: rgb(0x8098a8),
                accent: rgb(0x0ea5c6),
                accent_soft: rgba(0x22d3ee33),
                accent_text: rgb(0xffffff),
                success: rgb(0x0f9f74),
                danger: rgb(0xe25576),
            },
            ThemeStyle::Liquid => Self {
                kind,
                style,
                skin: None,
                accent_custom: None,
                bg: rgb(0x08111d),
                bg_soft: rgba(0xffffff0a),
                bg_elevated: rgba(0x1b2a3a99),
                bg_sidebar: rgba(0x0c1724bb),
                bg_player: rgba(0x122132c9),
                bg_hover: rgba(0x6ee7ff1f),
                bg_active: rgba(0x22d3ee2e),
                border: rgba(0x63b8d733),
                border_strong: rgba(0x7dd3fc55),
                text: rgb(0xeaf8ff),
                text_secondary: rgb(0xa8c6d8),
                text_muted: rgb(0x6f8fa3),
                accent: rgb(0x22d3ee),
                accent_soft: rgba(0x22d3ee33),
                accent_text: rgb(0x03141b),
                success: rgb(0x5eead4),
                danger: rgb(0xfb7185),
            },
            ThemeStyle::Sheep if kind == ThemeKind::Light => Self {
                kind,
                style,
                skin: None,
                accent_custom: None,
                bg: rgb(0xfbf4e7),
                bg_soft: rgb(0xf7ead7),
                bg_elevated: rgb(0xfffbf3),
                bg_sidebar: rgb(0xfdf6ea),
                bg_player: rgb(0xfffbf3),
                bg_hover: rgb(0xf4e4d1),
                bg_active: rgb(0xf6dfe6),
                border: rgb(0xead8c6),
                border_strong: rgb(0xd8c1a9),
                text: rgb(0x3d3038),
                text_secondary: rgb(0x79636b),
                text_muted: rgb(0xa58f94),
                accent: rgb(0xd77f95),
                accent_soft: rgb(0xf9e2e8),
                accent_text: rgb(0xffffff),
                success: rgb(0x6aa87a),
                danger: rgb(0xd8616e),
            },
            ThemeStyle::Sheep => Self {
                kind,
                style,
                skin: None,
                accent_custom: None,
                bg: rgb(0x1b171d),
                bg_soft: rgb(0x241e26),
                bg_elevated: rgb(0x2e2630),
                bg_sidebar: rgb(0x201a22),
                bg_player: rgb(0x2a222c),
                bg_hover: rgba(0xffd7e51a),
                bg_active: rgb(0x44313d),
                border: rgb(0x443543),
                border_strong: rgb(0x5e4858),
                text: rgb(0xfaf0f3),
                text_secondary: rgb(0xcdb8c2),
                text_muted: rgb(0x9c868f),
                accent: rgb(0xf0b6c2),
                accent_soft: rgb(0x4a303a),
                accent_text: rgb(0x2a171d),
                success: rgb(0x9ed4a8),
                danger: rgb(0xf58d9b),
            },
            ThemeStyle::Standard => Self::standard_palette(kind),
        }
    }

    fn standard_palette(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Light => Self {
                kind,
                style: ThemeStyle::Standard,
                skin: None,
                accent_custom: None,
                bg: rgb(0xf4f5f7),
                bg_soft: rgb(0xeef0f3),
                bg_elevated: rgb(0xffffff),
                bg_sidebar: rgb(0xfafbfc),
                bg_player: rgb(0xffffff),
                bg_hover: rgb(0xeef1f5),
                bg_active: rgb(0xe9eefc),
                border: rgb(0xe3e6ea),
                border_strong: rgb(0xd3d8de),
                text: rgb(0x1d2129),
                text_secondary: rgb(0x626a75),
                text_muted: rgb(0x9aa1ab),
                accent: rgb(0x3b82f6),
                accent_soft: rgb(0xdbeafe),
                accent_text: rgb(0xffffff),
                success: rgb(0x22a06b),
                danger: rgb(0xe5484d),
            },
            ThemeKind::Dark => Self {
                kind,
                style: ThemeStyle::Standard,
                skin: None,
                accent_custom: None,
                bg: rgb(0x15171b),
                bg_soft: rgb(0x1b1e24),
                bg_elevated: rgb(0x23262d),
                bg_sidebar: rgb(0x191c21),
                bg_player: rgb(0x1e2127),
                bg_hover: rgba(0xffffff0a),
                bg_active: rgb(0x2b3b57),
                border: rgb(0x2c3038),
                border_strong: rgb(0x3a3f49),
                text: rgb(0xf2f4f7),
                text_secondary: rgb(0xaeb5c0),
                text_muted: rgb(0x7a828e),
                accent: rgb(0x60a5fa),
                accent_soft: rgb(0x1e3a5f),
                accent_text: rgb(0x0b1220),
                success: rgb(0x34d399),
                danger: rgb(0xf87171),
            },
        }
    }

    fn skin_surfaces(mut self, skin: Skin) -> Self {
        let light = matches!(self.kind, ThemeKind::Light);
        self.bg = rgba(0x00000000);
        if light {
            self.bg_sidebar = rgba(0xffffffb8);
            self.bg_player = rgba(0xffffffd0);
            self.bg_elevated = rgba(0xffffffd9);
            self.bg_soft = rgba(0xffffff66);
            self.bg_hover = rgba(0xffffff66);
        } else {
            self.bg_sidebar = rgba(0x0b0e14c4);
            self.bg_player = rgba(0x12151bd0);
            self.bg_elevated = rgba(0x1b1f27d9);
            self.bg_soft = rgba(0xffffff12);
            self.bg_hover = rgba(0xffffff14);
        }
        self.skin = Some(skin);
        self
    }

    pub fn with_style(self, style: ThemeStyle) -> Self {
        let mut next = Self::new(self.kind, style, self.skin);
        if let Some(accent) = self.accent_custom {
            next = next.with_accent(accent);
        }
        next
    }

    pub fn with_skin(self, skin: Option<Skin>) -> Self {
        let kind = skin.map(Skin::preferred_kind).unwrap_or(self.kind);
        let mut next = Self::new(kind, self.style, skin);
        if let Some(accent) = self.accent_custom {
            next = next.with_accent(accent);
        }
        next
    }

    pub fn with_accent(mut self, argb: u32) -> Self {
        let accent = rgba(argb);
        self.accent = accent;
        self.accent_soft = rgba((argb & 0xffffff00) | 0x33);
        self.accent_custom = Some(argb);
        self.accent_text = if brightness(accent) > 0.62 {
            rgb(0x101318)
        } else {
            rgb(0xffffff)
        };
        self
    }

    /// Recompute the style's default accent and clear the custom override.
    pub fn reset_accent(self) -> Self {
        let mut base = Self::palette(self.kind, self.style);
        base.skin = self.skin;
        if self.skin.is_some() {
            base = base.skin_surfaces(self.skin.unwrap());
        }
        base
    }

    pub fn is_skeuo(&self) -> bool {
        self.style == ThemeStyle::Skeuo
    }

    pub fn is_liquid(&self) -> bool {
        self.style == ThemeStyle::Liquid
    }

    pub fn is_sheep(&self) -> bool {
        self.style == ThemeStyle::Sheep
    }

    /// Translucent scrim laid over skin artwork to keep foreground panels legible.
    pub fn skin_scrim(&self) -> Rgba {
        if self.kind == ThemeKind::Light {
            rgba(0xfff8f0aa)
        } else {
            rgba(0x080c1499)
        }
    }

    pub fn toggle(&self) -> Self {
        let kind = match self.kind {
            ThemeKind::Light => ThemeKind::Dark,
            ThemeKind::Dark => ThemeKind::Light,
        };
        let mut next = Self::new(kind, self.style, self.skin);
        if let Some(accent) = self.accent_custom {
            next = next.with_accent(accent);
        }
        next
    }

    pub fn background(&self) -> Background {
        if let Some(skin) = self.skin {
            let (from, to) = skin.colors();
            linear_gradient(
                135.0,
                linear_color_stop(rgba(from), 0.0),
                linear_color_stop(rgba(to), 1.0),
            )
        } else {
            self.bg.into()
        }
    }

    pub fn load() -> Self {
        let prefs = AppearancePrefs::load();
        let mut theme = Self::new(prefs.kind, prefs.style, prefs.skin);
        if let Some(accent) = prefs.accent {
            theme = theme.with_accent(accent);
        }
        theme
    }

    pub fn save(&self) {
        AppearancePrefs::update(|prefs| {
            prefs.kind = self.kind;
            prefs.style = self.style;
            prefs.skin = self.skin;
            prefs.accent = self.accent_custom;
        });
    }

    pub fn r_sm(&self) -> Pixels {
        match self.style {
            ThemeStyle::Standard => px(6.0),
            ThemeStyle::Skeuo => px(4.0),
            ThemeStyle::Liquid => px(10.0),
            ThemeStyle::Sheep => px(12.0),
        }
    }
    pub fn r_md(&self) -> Pixels {
        match self.style {
            ThemeStyle::Standard => px(10.0),
            ThemeStyle::Skeuo => px(8.0),
            ThemeStyle::Liquid => px(18.0),
            ThemeStyle::Sheep => px(20.0),
        }
    }
    pub fn r_lg(&self) -> Pixels {
        match self.style {
            ThemeStyle::Standard => px(16.0),
            ThemeStyle::Skeuo => px(14.0),
            ThemeStyle::Liquid => px(26.0),
            ThemeStyle::Sheep => px(28.0),
        }
    }
    pub fn title_h(&self) -> Pixels {
        px(44.0)
    }
    pub fn player_h(&self) -> Pixels {
        px(88.0)
    }
    pub fn sidebar_w(&self) -> Pixels {
        px(228.0)
    }
}

fn brightness(color: Rgba) -> f32 {
    0.299 * color.r + 0.587 * color.g + 0.114 * color.b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_styles_and_skins_are_distinct() {
        assert_eq!(ThemeStyle::ALL.len(), 4);
        assert_eq!(Skin::ALL.len(), 15);
        let keys: std::collections::HashSet<&str> = Skin::ALL.iter().map(|s| s.key()).collect();
        assert_eq!(keys.len(), 15);
        for style in ThemeStyle::ALL {
            for kind in [ThemeKind::Light, ThemeKind::Dark] {
                let theme = Theme::new(kind, style, None);
                assert_eq!(theme.style, style);
                assert_eq!(theme.kind, kind);
                assert!(theme.r_md() > px(0.0));
            }
        }
    }

    #[test]
    fn style_and_skin_switch_preserves_custom_accent() {
        let theme = Theme::standard(ThemeKind::Light).with_accent(0xd77f95ff);
        let switched = theme.with_style(ThemeStyle::Liquid).with_skin(Some(Skin::Vinyl));
        assert_eq!(switched.accent_custom, Some(0xd77f95ff));
        assert_eq!(switched.style, ThemeStyle::Liquid);
        assert_eq!(switched.skin, Some(Skin::Vinyl));
        assert_eq!(switched.kind, Skin::Vinyl.preferred_kind());
    }

    #[test]
    fn reset_accent_restores_style_default() {
        let base = Theme::new(ThemeKind::Dark, ThemeStyle::Sheep, None);
        let custom = base.with_accent(0x22d3eeff);
        let reset = custom.reset_accent();
        assert_eq!(reset.accent_custom, None);
        assert_eq!(reset.accent, base.accent);
        assert_eq!(reset.style, ThemeStyle::Sheep);
    }

    #[test]
    fn skin_surface_uses_translucent_background() {
        let themed = Theme::new(ThemeKind::Dark, ThemeStyle::Standard, Some(Skin::Starry));
        let raw = themed.bg;
        assert_eq!(raw.a, 0.0);
        assert!(themed.skin_scrim().a > 0.0);
    }
}
