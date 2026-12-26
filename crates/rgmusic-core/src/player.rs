//! Authoritative player queue state machine.
//!
//! Ported from the Zustand `player/*`, `playSession.ts` and `playStateSync.ts`
//! modules.  It intentionally contains no network or audio code: callers apply
//! engine snapshots through [`PlayerController::apply_play_state`] and execute
//! the returned [`PlayerEffect`]s.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl Default for RepeatMode {
    fn default() -> Self {
        RepeatMode::Off
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nid: Option<i64>,
}

impl QueueItem {
    pub fn track(id: i64) -> Self {
        Self {
            kind: "track".into(),
            id: Some(id),
            nid: None,
        }
    }

    pub fn netease(id: i64) -> Self {
        Self {
            kind: "netease".into(),
            id: Some(id),
            nid: Some(id),
        }
    }

    pub fn url(id: i64) -> Self {
        Self {
            kind: "url".into(),
            id: Some(id),
            nid: None,
        }
    }

    pub fn key(&self) -> String {
        format!(
            "{}:{}",
            self.kind,
            self.id
                .map(|v| v.to_string())
                .or_else(|| self.nid.map(|v| v.to_string()))
                .unwrap_or_default()
        )
    }

    fn matches_state(&self, p: &PlayState) -> bool {
        if self.kind != p.kind {
            return false;
        }
        if p.kind == "url" {
            return true;
        }
        let sid = queue_state_id(p);
        match sid {
            Some(v) => self.id == Some(v) || self.nid == Some(v),
            None => false,
        }
    }
}

fn queue_state_id(p: &PlayState) -> Option<i64> {
    match p.kind.as_str() {
        "track" => p.id,
        "netease" => p.nid.or(p.id),
        _ => p.id,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayState {
    #[serde(default)]
    pub seq: Option<u64>,
    pub kind: String,
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub nid: Option<i64>,
    #[serde(default)]
    pub qid: Option<String>,
    #[serde(default)]
    pub kgid: Option<String>,
    #[serde(default)]
    pub playing: bool,
    #[serde(default)]
    pub preload_index: Option<usize>,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub cover: String,
}

impl PlayState {
    pub fn track(id: i64) -> Self {
        Self {
            kind: "track".into(),
            id: Some(id),
            ..Default::default()
        }
    }

    pub fn netease(id: i64) -> Self {
        Self {
            kind: "netease".into(),
            id: Some(id),
            nid: Some(id),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerEffect {
    None,
    StartIndex(usize),
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdvanceResult {
    pub q_index: i32,
    pub up_next_count: i32,
    pub shuffle_order: Vec<usize>,
    pub history: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveResult {
    pub removed_current: bool,
    /// Some(index) when the removed item was current and playback should continue.
    pub start: Option<usize>,
    /// True when the removed item was current and nothing is left to play.
    pub stop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureAction {
    /// Continue with the next item (already selected / queued).
    Skip(Option<usize>),
    Stop,
    /// Login expired: toast only, no skip.
    Ignore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerController {
    pub queue: Vec<QueueItem>,
    pub q_index: i32,
    pub play_seq: u64,
    pub history: Vec<i32>,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub up_next_count: i32,
    pub unavailable: std::collections::HashMap<String, String>,
    pub shuffle_order: Vec<usize>,
    pub current: Option<PlayState>,
    pub pos: u64,
    pub dur: u64,
    pub fail_streak: i32,
    pub sleep_stop_after_track: bool,
    pub sleep_stop_after_queue: bool,
    pub sleep_queue_target: i32,
    pub sleep_queue_count: i32,
    /// Bumped whenever the queue container is replaced, used by the session
    /// snapshot to decide between full and incremental writes.
    pub queue_generation: u64,
    pub cold_restored: bool,
    pub lyrics_for: Option<String>,
    pub has_lyrics: bool,
    pub extend_in_flight: bool,
    pub pending_cold_seek_ms: Option<u64>,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self {
            queue: Vec::new(),
            q_index: -1,
            play_seq: 0,
            history: Vec::new(),
            playing: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            up_next_count: 0,
            unavailable: std::collections::HashMap::new(),
            shuffle_order: Vec::new(),
            current: None,
            pos: 0,
            dur: 0,
            fail_streak: 0,
            sleep_stop_after_track: false,
            sleep_stop_after_queue: false,
            sleep_queue_target: 0,
            sleep_queue_count: 0,
            queue_generation: 0,
            cold_restored: false,
            lyrics_for: None,
            has_lyrics: false,
            extend_in_flight: false,
            pending_cold_seek_ms: None,
        }
    }
}

impl PlayerController {
    pub fn set_queue(&mut self, queue: Vec<QueueItem>, q_index: i32) {
        self.queue = queue;
        self.q_index = q_index;
        self.queue_generation = self.queue_generation.wrapping_add(1);
        if self.shuffle {
            self.shuffle_order = build_shuffle_order(self.queue.len(), q_index);
        }
    }

    /// Build a Fisher-Yates permutation starting with `start_idx`.
    pub fn build_shuffle_order(&self) -> Vec<usize> {
        build_shuffle_order(self.queue.len(), self.q_index)
    }

    pub fn peek_next_idx(&self, auto: bool, bypass_repeat_one: bool) -> Option<usize> {
        let queue = &self.queue;
        let q_index = self.q_index;
        if queue.is_empty() {
            return None;
        }
        if auto && !bypass_repeat_one && self.repeat == RepeatMode::One && self.current.is_some() {
            return Some(q_index.max(0) as usize);
        }
        if self.up_next_count > 0 && q_index + 1 < queue.len() as i32 {
            let limit = ((queue.len() as i32 - 1).min(q_index + self.up_next_count)).max(0);
            let mut cand = q_index.max(0) + 1;
            while cand <= limit {
                if !self
                    .unavailable
                    .contains_key(&queue[cand as usize].key())
                {
                    return Some(cand as usize);
                }
                cand += 1;
            }
        }
        if self.shuffle && queue.len() > 1 {
            if self.shuffle_order.len() == queue.len() {
                let order = &self.shuffle_order;
                let cur_pos = order
                    .iter()
                    .position(|&i| i as i32 == q_index)
                    .map(|v| v as i32)
                    .unwrap_or(-1);
                let mut step = if cur_pos >= 0 { cur_pos + 1 } else { 0 };
                let mut guard = order.len() as i32;
                while guard > 0 {
                    guard -= 1;
                    if step >= order.len() as i32 {
                        if self.repeat == RepeatMode::All {
                            step = 0;
                        } else {
                            return None;
                        }
                    }
                    let cand = order[step as usize] as i32;
                    if cand >= 0
                        && (cand as usize) < queue.len()
                        && (cand != q_index || queue.len() == 1)
                        && !self.unavailable.contains_key(&queue[cand as usize].key())
                    {
                        return Some(cand as usize);
                    }
                    step += 1;
                }
                return None;
            }
            let base = q_index.max(0) as usize;
            for step in 1..queue.len() {
                let cand = (base + step) % queue.len();
                if !self.unavailable.contains_key(&queue[cand].key()) {
                    return Some(cand);
                }
            }
            return None;
        }
        let mut idx = q_index + 1;
        let mut guard = queue.len() as i32;
        while guard > 0 {
            guard -= 1;
            if idx >= queue.len() as i32 {
                if self.repeat == RepeatMode::All {
                    idx = 0;
                } else {
                    return None;
                }
            }
            if !self
                .unavailable
                .contains_key(&queue[idx as usize].key())
            {
                return Some(idx as usize);
            }
            idx += 1;
        }
        None
    }

    /// Advance to `idx`, consuming queued-next entries and recording history.
    pub fn advance_queue(&mut self, idx: usize) -> AdvanceResult {
        if idx as i32 == self.q_index {
            return AdvanceResult {
                q_index: idx as i32,
                up_next_count: self.up_next_count,
                shuffle_order: self.shuffle_order.clone(),
                history: self.history.clone(),
            };
        }
        let mut next_up_next = if self.up_next_count > 0
            && idx as i32 > self.q_index
            && idx as i32 <= self.q_index + self.up_next_count
        {
            (self.up_next_count - (idx as i32 - self.q_index)).max(0)
        } else {
            0
        };
        if next_up_next < 0 {
            next_up_next = 0;
        }
        let mut next_shuffle_order = self.shuffle_order.clone();
        if self.shuffle
            && self.up_next_count == 0
            && self.repeat == RepeatMode::All
            && self.shuffle_order.len() == self.queue.len()
            && self.shuffle_order.first().copied() == Some(idx)
            && self.q_index != idx as i32
        {
            next_shuffle_order = build_shuffle_order(self.queue.len(), idx as i32);
        }
        let mut history = if self.history.len() > 50 {
            self.history[self.history.len() - 50..].to_vec()
        } else {
            self.history.clone()
        };
        history.push(self.q_index);
        self.q_index = idx as i32;
        self.up_next_count = next_up_next;
        self.shuffle_order = next_shuffle_order.clone();
        self.history = history.clone();
        AdvanceResult {
            q_index: self.q_index,
            up_next_count: self.up_next_count,
            shuffle_order: next_shuffle_order,
            history,
        }
    }

    pub fn next(&mut self, auto: bool, bypass_repeat_one: bool) -> Option<usize> {
        let next = self.peek_next_idx(auto, bypass_repeat_one)?;
        self.advance_queue(next);
        Some(next)
    }

    /// Apply a `player://state` snapshot.  Returns true when this was a fresh
    /// start (new seq or paused -> playing).
    pub fn apply_play_state(&mut self, p: &PlayState) -> bool {
        if let Some(seq) = p.seq {
            if seq < self.play_seq {
                return false;
            }
        }
        if !p.playing && self.current.is_none() && p.seq == Some(self.play_seq) {
            return false;
        }
        let is_fresh_start = match p.seq {
            Some(seq) => seq > self.play_seq,
            None => p.playing && !self.playing,
        };
        if let Some(seq) = p.seq {
            self.play_seq = seq;
        }
        self.playing = p.playing;
        self.dur = p.duration_ms;
        if is_fresh_start {
            self.pos = 0;
        }
        self.current = Some(p.clone());
        if p.kind == "url" {
            self.clear_lyrics();
        }
        if is_fresh_start {
            self.fail_streak = 0;
            let matches = |q: Option<&QueueItem>| q.map(|q| q.matches_state(p)).unwrap_or(false);
            if let Some(preload) = p.preload_index {
                let next = if matches(self.queue.get(preload)) {
                    Some(preload)
                } else {
                    self.peek_next_idx(true, false)
                };
                if let Some(next) = next {
                    if matches(self.queue.get(next)) {
                        self.advance_queue(next);
                    }
                }
            } else if queue_state_id(p).is_some()
                && !matches(self.queue.get(self.q_index.max(0) as usize))
            {
                if let Some(index) = self.queue.iter().position(|q| q.matches_state(p)) {
                    self.q_index = index as i32;
                }
            }
            if let Some(item) = self.queue.get(self.q_index.max(0) as usize).cloned() {
                if item.matches_state(p) || item.kind == "url" {
                    self.unavailable.remove(&item.key());
                }
            }
        }
        is_fresh_start
    }

    pub fn remove_queue_item(&mut self, i: usize) -> RemoveResult {
        if i >= self.queue.len() {
            return RemoveResult {
                removed_current: false,
                start: None,
                stop: false,
            };
        }
        let removed_current = i as i32 == self.q_index;
        self.queue.remove(i);
        self.queue_generation = self.queue_generation.wrapping_add(1);
        if i as i32 > self.q_index && i as i32 <= self.q_index + self.up_next_count {
            self.up_next_count = (self.up_next_count - 1).max(0);
        }
        if (i as i32) < self.q_index {
            self.q_index -= 1;
        }
        if removed_current {
            self.q_index = if self.queue.is_empty() {
                -1
            } else {
                (i.min(self.queue.len() - 1)) as i32
            };
            self.up_next_count = (self.up_next_count - 1).max(0);
        }
        self.history.retain(|&h| h != i as i32);
        for h in self.history.iter_mut() {
            if *h > i as i32 {
                *h -= 1;
            }
        }
        if self.shuffle {
            self.shuffle_order.retain(|&idx| idx != i);
            for idx in self.shuffle_order.iter_mut() {
                if *idx > i {
                    *idx -= 1;
                }
            }
        } else {
            self.shuffle_order.clear();
        }
        if !removed_current {
            return RemoveResult {
                removed_current,
                start: None,
                stop: false,
            };
        }
        if !self.queue.is_empty() && self.playing {
            RemoveResult {
                removed_current,
                start: Some(self.q_index.max(0) as usize),
                stop: false,
            }
        } else {
            self.current = None;
            self.playing = false;
            self.pos = 0;
            self.dur = 0;
            self.clear_lyrics();
            RemoveResult {
                removed_current,
                start: None,
                stop: true,
            }
        }
    }

    pub fn reorder_queue(&mut self, from: usize, to: usize) {
        if from == to || from >= self.queue.len() || to >= self.queue.len() {
            return;
        }
        let remap = |idx: i32| -> i32 {
            if idx == from as i32 {
                return to as i32;
            }
            if from < to && idx > from as i32 && idx <= to as i32 {
                return idx - 1;
            }
            if to < from && idx >= to as i32 && idx < from as i32 {
                return idx + 1;
            }
            idx
        };
        let moved = self.queue.remove(from);
        self.queue.insert(to, moved);
        self.queue_generation = self.queue_generation.wrapping_add(1);
        if self.q_index >= 0 {
            self.q_index = remap(self.q_index);
        }
        self.history = self.history.iter().map(|&h| remap(h)).collect();
        self.shuffle_order = if self.shuffle {
            if self.shuffle_order.len() == self.queue.len() {
                self.shuffle_order.iter().map(|&i| remap(i as i32) as usize).collect()
            } else {
                build_shuffle_order(self.queue.len(), self.q_index)
            }
        } else {
            Vec::new()
        };
        let mut priority: std::collections::HashSet<i32> = (0..self.up_next_count)
            .map(|k| remap(self.q_index + k + 1))
            .collect();
        if to as i32 == self.q_index + 1 && from as i32 != self.q_index {
            priority.insert(to as i32);
        }
        let mut up_next_count = 0;
        while priority.contains(&(self.q_index + up_next_count + 1)) {
            up_next_count += 1;
        }
        self.up_next_count = up_next_count;
        if self.shuffle && up_next_count > 0 {
            let next: Vec<usize> = (0..up_next_count)
                .map(|k| (self.q_index + k + 1) as usize)
                .collect();
            let mut others: Vec<usize> = self
                .shuffle_order
                .iter()
                .copied()
                .filter(|&i| i as i32 <= self.q_index || i as i32 > self.q_index + up_next_count)
                .collect();
            if let Some(pos) = others.iter().position(|&i| i as i32 == self.q_index) {
                for (offset, &item) in next.iter().enumerate() {
                    others.insert(pos + 1 + offset, item);
                }
            }
            self.shuffle_order = others;
        }
    }

    pub fn dedupe_queue(&mut self) -> usize {
        let cur = self.queue.get(self.q_index.max(0) as usize).cloned();
        let mut seen = std::collections::HashSet::new();
        let mut first_idx = std::collections::HashMap::new();
        let mut idx_map: Vec<usize> = Vec::new();
        let mut next = Vec::new();
        for q in &self.queue {
            let key = q.key();
            if seen.insert(key.clone()) {
                first_idx.insert(key, next.len());
                idx_map.push(next.len());
                next.push(q.clone());
            } else {
                idx_map.push(*first_idx.get(&key).unwrap());
            }
        }
        if next.len() == self.queue.len() {
            return 0;
        }
        let removed = self.queue.len() - next.len();
        let new_q_index = if cur.is_some() {
            idx_map[self.q_index.max(0) as usize] as i32
        } else {
            -1
        };
        let old_q = self.q_index;
        let old_up = self.up_next_count;
        let remap = |i: i32| -> usize { idx_map[i.max(0) as usize] };
        let old_history = self.history.clone();
        let old_order = self.shuffle_order.clone();
        self.queue = next;
        self.q_index = new_q_index;
        self.queue_generation = self.queue_generation.wrapping_add(1);
        self.history = old_history.iter().map(|&i| remap(i) as i32).collect();
        if self.shuffle {
            let mut seen = std::collections::HashSet::new();
            self.shuffle_order = old_order
                .iter()
                .map(|&i| remap(i as i32))
                .filter(|i| seen.insert(*i))
                .collect();
        } else {
            self.shuffle_order.clear();
        }
        let upcoming: std::collections::HashSet<usize> = if old_q >= 0 {
            (old_q + 1..=old_q + old_up)
                .filter(|&i| (i as usize) < idx_map.len())
                .map(|i| idx_map[i as usize])
                .collect()
        } else {
            std::collections::HashSet::new()
        };
        let mut up_next_count = 0;
        while upcoming.contains(&((new_q_index + up_next_count + 1) as usize)) {
            up_next_count += 1;
        }
        self.up_next_count = up_next_count;
        removed
    }

    pub fn set_sleep_mode(&mut self, mode: &str) {
        match mode {
            "track" => {
                self.sleep_stop_after_track = true;
                self.sleep_stop_after_queue = false;
            }
            "queue" => {
                let order: Vec<usize> = if self.shuffle && self.shuffle_order.len() == self.queue.len()
                {
                    self.shuffle_order.clone()
                } else {
                    (0..self.queue.len()).collect()
                };
                let start = order
                    .iter()
                    .position(|&i| i as i32 == self.q_index)
                    .unwrap_or(0);
                let rem = order[start..]
                    .iter()
                    .filter(|&&i| {
                        i as i32 == self.q_index
                            || !self.unavailable.contains_key(&self.queue[i].key())
                    })
                    .count()
                    .max(1);
                self.sleep_queue_target = if self.queue.is_empty() { 0 } else { rem as i32 };
                self.sleep_queue_count = 0;
                self.sleep_stop_after_track = false;
                self.sleep_stop_after_queue = true;
            }
            _ => {
                self.sleep_stop_after_track = false;
                self.sleep_stop_after_queue = false;
            }
        }
    }

    pub fn bump_sleep_queue_count(&mut self) {
        self.sleep_queue_count += 1;
    }

    pub fn sleep_queue_reached(&self) -> bool {
        self.sleep_queue_target > 0 && self.sleep_queue_count >= self.sleep_queue_target
    }

    pub fn report_playback_failure(&mut self, msg: &str) -> FailureAction {
        self.cold_restored = false;
        self.pending_cold_seek_ms = None;
        let i = self.q_index.max(0) as usize;
        let Some(item) = self.queue.get(i).cloned() else {
            return FailureAction::Ignore;
        };
        let lower = msg.to_lowercase();
        let need_relogin = [
            "登录已过期",
            "请重新登录",
            "未登录",
            "session expired",
            "not logged in",
            "please log in",
            "sign in",
        ]
        .iter()
        .any(|k| lower.contains(k));
        let permanent = !need_relogin
            && ["无版权", "下架", "已失效", "信息失效", "copyright", "unavailable", "removed", "taken down"]
                .iter()
                .any(|k| lower.contains(k));
        if permanent {
            self.unavailable.insert(item.key(), msg.to_string());
        }
        self.fail_streak += 1;
        if need_relogin {
            return FailureAction::Ignore;
        }
        let limit = (self.queue.len() + if self.q_index < 0 { 1 } else { 0 }).min(8) as i32;
        if self.fail_streak < limit {
            let next = self.next(true, true);
            FailureAction::Skip(next)
        } else {
            self.playing = false;
            self.pos = 0;
            FailureAction::Stop
        }
    }

    /// Sync the queue after a batch track delete.  `deleted` is the set of
    /// ids the backend actually removed (partial failures stay in the queue).
    pub fn sync_after_delete(&mut self, deleted: &[i64]) {
        let set: std::collections::HashSet<i64> = deleted.iter().copied().collect();
        let mut remap: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        let mut queue = Vec::new();
        for (i, q) in self.queue.iter().enumerate() {
            if q.kind == "track" && q.id.is_some_and(|id| set.contains(&id)) {
                continue;
            }
            remap.insert(i, queue.len());
            queue.push(q.clone());
        }
        let removed_current = self
            .current
            .as_ref()
            .and_then(|c| c.id)
            .is_some_and(|id| self.current.as_ref().is_some_and(|c| c.kind == "track" && set.contains(&id)));
        let surviving_before = remap.keys().filter(|&&i| (i as i32) < self.q_index).count();
        let q_index = if self.q_index < 0 {
            -1
        } else {
            remap.get(&(self.q_index as usize)).copied().unwrap_or(
                surviving_before.min(queue.len().saturating_sub(1)),
            ) as i32
        };
        let old_upcoming = remap
            .keys()
            .filter(|&&i| {
                (i as i32) > self.q_index && (i as i32) <= self.q_index + self.up_next_count
            })
            .count();
        let history = self
            .history
            .iter()
            .filter_map(|h| remap.get(&(*h as usize)).map(|v| *v as i32))
            .collect();
        let shuffle_order = self
            .shuffle_order
            .iter()
            .filter_map(|i| remap.get(i).copied())
            .collect();
        let old_generation = self.queue_generation;
        self.queue = queue;
        self.q_index = q_index;
        self.history = history;
        self.shuffle_order = shuffle_order;
        self.up_next_count = (old_upcoming as i32 - if removed_current { 1 } else { 0 }).max(0);
        self.queue_generation = old_generation.wrapping_add(1);
        if removed_current {
            self.current = None;
            self.playing = false;
            self.pos = 0;
            self.dur = 0;
            self.lyrics_for = None;
            self.has_lyrics = false;
            self.cold_restored = false;
            self.pending_cold_seek_ms = None;
        }
    }

    /// True when the queue is at its tail and an extender may be called.
    pub fn needs_extend(&self) -> bool {
        !self.queue.is_empty()
            && self.q_index == self.queue.len() as i32 - 1
            && self.fail_streak == 0
            && !self.extend_in_flight
    }

    /// Apply a finished extension.  Returns false when the queue was replaced
    /// in the meantime (stale response).
    pub fn finish_extend(&mut self, tail: &QueueItem, items: Vec<QueueItem>) -> bool {
        self.extend_in_flight = false;
        if self.queue.last() != Some(tail) {
            return false;
        }
        self.queue.extend(items);
        true
    }

    /// Clear lyric state when switching to a URL source or removing the
    /// current (paused) track.
    pub fn clear_lyrics(&mut self) {
        self.lyrics_for = None;
        self.has_lyrics = false;
    }

    pub fn reset_fail_streak(&mut self) {
        self.fail_streak = 0;
    }

    pub fn mark_cold_restored(&mut self, pos_ms: u64) {
        self.cold_restored = true;
        self.pending_cold_seek_ms = if pos_ms > 1000 { Some(pos_ms) } else { None };
    }

    pub fn consume_pending_cold_seek(&mut self) -> Option<u64> {
        let v = self.pending_cold_seek_ms.take();
        self.cold_restored = false;
        v
    }
}

/// Fisher-Yates shuffle order starting with `start_idx`.
pub fn build_shuffle_order(length: usize, start_idx: i32) -> Vec<usize> {
    if length == 0 {
        return Vec::new();
    }
    let clamped = if start_idx >= 0 && (start_idx as usize) < length {
        Some(start_idx as usize)
    } else {
        None
    };
    let mut rest: Vec<usize> = (0..length).filter(|&i| Some(i) != clamped).collect();
    // Deterministic-but-shuffled using a simple xorshift seeded from len/start.
    let mut seed = (length as u64)
        .wrapping_mul(0x9E3779B97F4A7C15)
        .wrapping_add(start_idx as u64 + 1);
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in (1..rest.len()).rev() {
        let j = (rnd() % (i as u64 + 1)) as usize;
        rest.swap(i, j);
    }
    let mut order = Vec::with_capacity(length);
    if let Some(c) = clamped {
        order.push(c);
    }
    order.extend(rest);
    order
}

