//! Shared playback-stage clock for the sheep theme art (P6 preview reuse).

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageFrame {
    pub playing: bool,
    pub time: f32,
    pub dt: f32,
    pub energy: f32,
    pub pulse: f32,
    pub bands: Vec<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct AudioFrame {
    pub level: f32,
    pub bands: Vec<f32>,
    pub beat: bool,
}

pub struct StageClock {
    frame: StageFrame,
    last: f64,
    beat_pending: bool,
    previous_beat: f32,
}

impl Default for StageClock {
    fn default() -> Self {
        Self::new()
    }
}

impl StageClock {
    pub fn new() -> Self {
        Self {
            frame: StageFrame::default(),
            last: 0.0,
            beat_pending: false,
            previous_beat: -1.0,
        }
    }

    pub fn frame(&self) -> &StageFrame {
        &self.frame
    }

    pub fn beat(&mut self) {
        self.beat_pending = true;
    }

    pub fn reset_time(&mut self) {
        self.last = 0.0;
        self.beat_pending = false;
    }

    /// Advance the clock.  Returns the painted frame.
    pub fn tick(&mut self, now_ms: f64, audio: Option<&AudioFrame>, playing: bool) -> StageFrame {
        self.frame.playing = playing;
        self.frame.dt = if self.last != 0.0 {
            let raw = ((now_ms - self.last) / 1000.0) as f32;
            (raw * if playing { 1.0 } else { 0.55 }).min(0.066)
        } else {
            0.0
        };
        self.last = now_ms;
        self.frame.time += self.frame.dt;
        if !playing {
            self.frame.bands.clear();
            self.frame.energy = 0.0;
            self.frame.pulse = 0.0;
            self.previous_beat = -1.0;
            self.beat_pending = false;
            return self.frame.clone();
        }
        self.frame.bands = audio.map(|a| a.bands.clone()).unwrap_or_default();
        let energy = audio
            .map(|a| a.level)
            .unwrap_or_else(|| 0.32 + 0.16 * (self.frame.time * 2.5).sin());
        self.frame.energy +=
            (energy - self.frame.energy) * (1.0 - (-self.frame.dt * 9.0).exp());
        let since = self.frame.time - self.previous_beat;
        if (audio.is_some() && self.beat_pending && since > 0.38)
            || (audio.is_none() && since > 2.4)
        {
            self.previous_beat = self.frame.time;
        }
        self.beat_pending = false;
        self.frame.pulse = (1.0 - (self.frame.time - self.previous_beat) / 0.86).max(0.0);
        self.frame.clone()
    }
}
