//! UI-facing library model (demo fixture + SQLite projection).

use gpui::SharedString;
use rgmusic_core::models::TrackMeta;

#[derive(Debug, Clone)]
pub struct UiTrack {
    pub id: i64,
    pub title: SharedString,
    pub artist: SharedString,
    pub album: SharedString,
    pub album_artist: String,
    pub track_no: i64,
    pub year: i64,
    pub cover: String,
    pub duration_ms: u64,
    pub liked: bool,
    pub last_played: i64,
    pub missing: bool,
    pub is_demo: bool,
    pub quality: SharedString,
}

impl UiTrack {
    pub fn duration_text(&self) -> String {
        let total = self.duration_ms / 1000;
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

#[derive(Debug, Clone)]
pub struct UiPlaylist {
    pub id: i64,
    pub name: SharedString,
    pub count: usize,
    pub track_ids: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct LibraryData {
    pub tracks: Vec<UiTrack>,
    pub playlists: Vec<UiPlaylist>,
    pub demo: bool,
}

fn quality_label(meta: &TrackMeta) -> String {
    if meta.bit_depth >= 16 && meta.sample_rate >= 44100 {
        format!(
            "{}kHz/{}bit",
            meta.sample_rate / 1000,
            meta.bit_depth.max(16)
        )
    } else if meta.bitrate > 0 {
        format!("{}kbps", meta.bitrate / 1000)
    } else if !meta.format.is_empty() {
        meta.format.to_uppercase()
    } else {
        String::new()
    }
}

pub fn from_tracks(tracks: Vec<TrackMeta>, playlists: Vec<UiPlaylist>) -> LibraryData {
    let tracks = tracks
        .into_iter()
        .map(|m| {
            let quality = quality_label(&m);
            UiTrack {
                id: m.id,
                title: m.title.into(),
                artist: m.artist.into(),
                album: m.album.into(),
                album_artist: m.album_artist,
                track_no: m.track_no,
                year: m.year,
                cover: m.cover,
                duration_ms: (m.duration * 1000.0) as u64,
                liked: m.liked,
                last_played: m.last_played,
                missing: m.missing,
                is_demo: false,
                quality: quality.into(),
            }
        })
        .collect();
    LibraryData {
        tracks,
        playlists,
        demo: false,
    }
}

pub fn demo_data() -> LibraryData {
    let titles = [
        "夜航星",
        "Violet Rain",
        "山丘",
        "Dreaming in Neon",
        "风起长林",
        "Paper Plane",
        "晚风里的信",
        "Aurora",
        "白噪音",
        "Slow Motion",
        "深海灯塔",
        "Coffee at 2AM",
        "旧巷",
        "Summer Loop",
        "云层之上",
        "Echo Garden",
        "雨停之前",
        "Moonlit Drive",
        "海边旅店",
        "Polaroid",
        "无声告白",
        "Glass Horizon",
        "北纬三十度",
        "Last Train Home",
    ];
    let artists = [
        "林墨",
        "Nova Lane",
        "陈一川",
        "Kite Club",
        "山野乐队",
        "Mira",
        "周晚",
        "Polaris",
        "夏之",
        "Tide",
        "岛屿电台",
        "Mellow",
        "顾南",
        "Daylight",
        "许星河",
        "Echo Garden",
        "程雨",
        "Neon Youth",
        "海风计划",
        "Polaroid",
        "白屿",
        "Glass Horizon",
        "远方",
        "Last Train",
    ];
    let albums = [
        "星海",
        "Neon",
        "山丘",
        "Night Drive",
        "长林",
        "Paper",
        "信",
        "Aurora",
        "静",
        "Motion",
        "灯塔",
        "2AM",
        "旧巷",
        "Summer",
        "云层",
        "Garden",
        "雨",
        "Drive",
        "旅店",
        "Polaroid",
        "告白",
        "Horizon",
        "北纬",
        "Home",
    ];
    let durations = [
        245_000, 198_000, 312_000, 226_000, 268_000, 187_000, 254_000, 221_000, 301_000,
        214_000, 276_000, 205_000, 233_000, 190_000, 262_000, 248_000, 229_000, 217_000,
        288_000, 201_000, 240_000, 235_000, 259_000, 196_000,
    ];
    let tracks = (0..titles.len())
        .map(|i| UiTrack {
            id: -(i as i64 + 1),
            title: titles[i].into(),
            artist: artists[i].into(),
            album: albums[i].into(),
            album_artist: String::new(),
            track_no: i as i64 + 1,
            year: 0,
            cover: String::new(),
            duration_ms: durations[i],
            liked: i % 6 == 0,
            last_played: 0,
            missing: false,
            is_demo: true,
            quality: if i % 5 == 0 { "FLAC".into() } else { "320kbps".into() },
        })
        .collect();
    let playlists = vec![
        UiPlaylist {
            id: 1,
            name: "夜间通勤".into(),
            count: 32,
            track_ids: Vec::new(),
        },
        UiPlaylist {
            id: 2,
            name: "专注写码".into(),
            count: 48,
            track_ids: Vec::new(),
        },
        UiPlaylist {
            id: 3,
            name: "城市漫游".into(),
            count: 21,
            track_ids: Vec::new(),
        },
        UiPlaylist {
            id: 4,
            name: "周末慢摇".into(),
            count: 16,
            track_ids: Vec::new(),
        },
    ];
    LibraryData {
        tracks,
        playlists,
        demo: true,
    }
}
