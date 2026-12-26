//! Lyric display helpers shared by the desktop lyrics and now-playing views.

#[derive(Debug, Clone, Default)]
pub struct Word {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LyricLine {
    pub time_ms: Option<u64>,
    pub text: String,
    pub words: Vec<Word>,
}

/// Pick the last timed line at or before `pos`.  Lines without a timestamp
/// (e.g. credits) never steal the active line.
pub fn find_active_lyric_index(lines: &[LyricLine], pos_ms: u64) -> Option<usize> {
    let mut active = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(t) = line.time_ms {
            if t <= pos_ms {
                active = Some(i);
            } else {
                break;
            }
        }
    }
    active
}

/// Text shown for the current position.  Falls back to `♪ title` for
/// unsynced lyrics, shared across UI views.
pub fn resolve_current_lyric_text(
    lines: &[LyricLine],
    synced: bool,
    pos_ms: u64,
    offset_ms: i64,
    title: Option<&str>,
) -> String {
    if let Some(title) = title {
        if synced && !lines.is_empty() {
            let pos = (pos_ms as i64 + offset_ms).max(0) as u64;
            if let Some(idx) = find_active_lyric_index(lines, pos) {
                return lines[idx].text.trim().to_string();
            }
            return String::new();
        }
        let title = title.trim();
        return if title.is_empty() {
            String::new()
        } else {
            format!("♪ {title}")
        };
    }
    String::new()
}

/// Singing progress `0..=1` of a line at `pos`.
pub fn lyric_line_progress(line: &LyricLine, pos_in: u64, line_end: u64) -> f32 {
    let start = line.time_ms.unwrap_or(0);
    let word_end = line.words.last().map(|w| w.end_ms).unwrap_or(0);
    let end = (start + 400).max(line_end).max(word_end);
    if end <= start {
        return 0.0;
    }
    let pos = pos_in.clamp(start, end);
    if !line.words.is_empty() {
        let total: u64 = line
            .words
            .iter()
            .map(|w| w.end_ms.saturating_sub(w.start_ms))
            .sum();
        if total == 0 {
            return 0.0;
        }
        let mut sung = 0u64;
        for w in &line.words {
            if pos >= w.end_ms {
                sung += w.end_ms - w.start_ms;
            } else if pos > w.start_ms {
                sung += pos - w.start_ms;
            }
        }
        return (sung as f32 / total as f32).clamp(0.0, 1.0);
    }
    ((pos - start) as f32 / (end - start) as f32).clamp(0.0, 1.0)
}
