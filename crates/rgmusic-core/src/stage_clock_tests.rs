//! Ported Node tests: sheep stage clock.

use crate::stage_clock::{AudioFrame, StageClock};

#[test]
fn hidden_clock_does_not_fast_forward() {
    let mut clock = StageClock::new();
    let mut times = Vec::new();
    times.push(clock.frame().time);
    times.push(clock.tick(100.0, None, true).time);
    times.push(clock.tick(140.0, None, true).time);
    clock.reset_time();
    times.push(clock.tick(80_140.0, None, true).time);
    assert_eq!(times, vec![0.0, 0.0, 0.04, 0.04]);
}

#[test]
fn paused_clock_slow_walks_and_clears_energy() {
    let mut clock = StageClock::new();
    clock.beat();
    clock.tick(
        100.0,
        Some(&AudioFrame {
            level: 1.0,
            bands: vec![1.0],
            beat: true,
        }),
        true,
    );
    assert_eq!(clock.frame().pulse, 1.0);
    clock.reset_time();
    clock.tick(200.0, None, false);
    let frame = clock.tick(283.0, None, false);
    assert!(!frame.playing);
    assert_eq!(frame.pulse, 0.0);
    assert_eq!(frame.energy, 0.0);
    assert!(frame.time > 0.04 && frame.time < 0.05);
    let time = frame.time;
    clock.reset_time();
    let frame = clock.tick(5000.0, None, true);
    assert_eq!(frame.time, time);
}

#[test]
fn beats_between_frames_pulse_and_repeat_does_not_flicker() {
    let mut clock = StageClock::new();
    let audio = AudioFrame {
        level: 0.7,
        bands: vec![0.5, 0.8],
        beat: false,
    };
    clock.tick(100.0, Some(&audio), true);
    clock.beat();
    let frame = clock.tick(140.0, Some(&audio), true);
    assert_eq!(frame.pulse, 1.0);
    assert!(frame.energy > 0.0);
    assert_eq!(frame.bands, vec![0.5, 0.8]);
    clock.beat();
    let frame = clock.tick(180.0, Some(&audio), true);
    assert!(frame.pulse < 1.0);
    for t in (220..1200).step_by(40) {
        clock.tick(t as f64, Some(&audio), true);
    }
    assert_eq!(clock.frame().pulse, 0.0);
    let frame = clock.tick(1200.0, None, true);
    assert!(frame.bands.is_empty());
}
