//! Unified online-source models and JSON adapters for the GPUI shell.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineSource {
    Netease,
    Qq,
    Kugou,
    Bilibili,
    Navidrome,
}

impl OnlineSource {
    pub fn key(self) -> &'static str {
        match self {
            Self::Netease => "netease",
            Self::Qq => "qq",
            Self::Kugou => "kugou",
            Self::Bilibili => "bilibili",
            Self::Navidrome => "navidrome",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Netease => "网易云",
            Self::Qq => "QQ 音乐",
            Self::Kugou => "酷狗",
            Self::Bilibili => "B 站",
            Self::Navidrome => "Navidrome",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Netease => "网易",
            Self::Qq => "QQ",
            Self::Kugou => "酷狗",
            Self::Bilibili => "B站",
            Self::Navidrome => "ND",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "qq" => Self::Qq,
            "kugou" => Self::Kugou,
            "bilibili" => Self::Bilibili,
            "navidrome" => Self::Navidrome,
            _ => Self::Netease,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineSection {
    Search,
    Charts,
    Recommend,
}

#[derive(Clone, Debug)]
pub struct OnlineTrack {
    pub source: OnlineSource,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: String,
    pub duration_ms: u64,
    pub vip: bool,
    pub media_mid: String,
    pub album_mid: String,
    pub album_audio_id: u64,
    pub hq_hash: String,
    pub sq_hash: String,
    pub super_hash: String,
}

impl OnlineTrack {
    pub fn key(&self) -> String {
        format!("{}:{}", self.source.key(), self.id)
    }

    pub fn duration_text(&self) -> String {
        let seconds = self.duration_ms / 1000;
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

#[derive(Clone, Debug)]
pub struct OnlineCard {
    pub id: String,
    pub title: String,
    pub subtitle: String,
}

fn text_at(value: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(|v| v.as_str()) {
            if !text.is_empty() {
                return text.to_string();
            }
        }
    }
    String::new()
}

fn number_at(value: &Value, keys: &[&str]) -> u64 {
    for key in keys {
        if let Some(number) = value.get(*key).and_then(|v| v.as_u64()) {
            if number > 0 {
                return number;
            }
        }
    }
    0
}

fn bool_at(value: &Value, keys: &[&str]) -> bool {
    for key in keys {
        match value.get(*key) {
            Some(Value::Bool(flag)) => {
                if *flag {
                    return true;
                }
            }
            Some(Value::Number(number)) => {
                if number.as_i64().unwrap_or(0) != 0 {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn nested_artist(value: &Value) -> String {
    if let Some(items) = value.get("ar").and_then(|v| v.as_array()) {
        let names: Vec<String> = items
            .iter()
            .filter_map(|item| item.get("name").and_then(|v| v.as_str()))
            .map(|name| name.to_string())
            .collect();
        if !names.is_empty() {
            return names.join(" / ");
        }
    }
    if let Some(items) = value.get("artists").and_then(|v| v.as_array()) {
        let names: Vec<String> = items
            .iter()
            .filter_map(|item| item.get("name").and_then(|v| v.as_str()))
            .map(|name| name.to_string())
            .collect();
        if !names.is_empty() {
            return names.join(" / ");
        }
    }
    String::new()
}

fn nested_album(value: &Value) -> (String, String) {
    if let Some(album) = value.get("al").or_else(|| value.get("album")) {
        let name = text_at(album, &["name"]);
        let cover = text_at(album, &["picUrl", "pic", "cover"]);
        if !name.is_empty() || !cover.is_empty() {
            return (name, cover);
        }
    }
    (String::new(), String::new())
}

pub fn parse_track(source: OnlineSource, value: &Value) -> Option<OnlineTrack> {
    let id = text_at(value, &["id", "songmid", "hash", "rid", "bvid", "songId"]);
    if id.is_empty() {
        return None;
    }
    let title = text_at(value, &["name", "title", "songName"]);
    if title.is_empty() {
        return None;
    }
    let mut artist = text_at(value, &["singer", "artist", "author"]);
    if artist.is_empty() {
        artist = nested_artist(value);
    }
    let (album, album_cover) = nested_album(value);
    let mut cover = text_at(value, &["cover", "pic", "coverUrl", "picUrl", "cover_url"]);
    if cover.is_empty() {
        cover = album_cover;
    }
    let duration_ms = number_at(
        value,
        &["duration_ms", "durationMs", "duration", "dt", "interval"],
    );
    Some(OnlineTrack {
        source,
        id,
        title,
        artist,
        album,
        cover,
        duration_ms,
        vip: bool_at(value, &["vip", "fee", "pay"]),
        media_mid: text_at(value, &["media_mid", "mediaMid"]),
        album_mid: text_at(value, &["album_mid", "albumMid"]),
        album_audio_id: number_at(value, &["album_audio_id", "albumAudioId"]),
        hq_hash: text_at(value, &["hq_hash", "hqHash"]),
        sq_hash: text_at(value, &["sq_hash", "sqHash"]),
        super_hash: text_at(value, &["super_hash", "superHash"]),
    })
}

pub fn parse_songs(source: OnlineSource, value: &Value) -> Vec<OnlineTrack> {
    let list = if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value.get("songs").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("items").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("data").and_then(|v| v.as_array()) {
        array
    } else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|item| parse_track(source, item))
        .collect()
}

pub fn parse_cards(value: &Value, id_keys: &[&str]) -> Vec<OnlineCard> {
    let list = if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value.get("toplists").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("playlists").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("items").and_then(|v| v.as_array()) {
        array
    } else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|item| {
            let id = text_at(item, id_keys);
            let title = text_at(item, &["name", "title"]);
            if id.is_empty() || title.is_empty() {
                return None;
            }
            let subtitle = text_at(item, &["updateFrequency", "subtitle", "creator"]);
            Some(OnlineCard {
                id,
                title,
                subtitle,
            })
        })
        .collect()
}
