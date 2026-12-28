//! The title's frame time as Intel's swap chain is told it. From Tequila v0.7.1 (`pacing.rs`, GPL-3.0-or-later).

use std::time::Instant;

/// The frame times a generator is told, in milliseconds: shorter ones are held to the low end, and a gap past the
/// high end (a loading screen, a pause, a window drag) starts the estimate anew rather than counting as a frame.
pub(crate) const FRAME_TIME_MS: std::ops::RangeInclusive<f32> = 1.0..=250.0;
/// The share of a new frame time taken into the estimate (one eighth: about the last eight frames).
const FRAME_TIME_WEIGHT: f32 = 0.125;
/// A frame time counts no further than this factor from the estimate. One 40 ms streaming hitch at a steady 26 ms
/// moves the estimate by under 1 ms (not the 1.75 ms an unclamped eighth would), so the generated frames that pace
/// off it keep their cadence; a lasting change of rate still moves it by up to about 3% a frame (settled in some thirty frames).
const FRAME_TIME_SPREAD: f32 = 1.25;

/// A smoothed frame time that a single long or short frame cannot throw off, for a generator that paces its frames
/// off the title's rate (XeSS FG's `frameRenderTime`, `crate::xefg`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameTime {
    last: Option<Instant>,
    /// 0: not known yet.
    smoothed_ms: f32,
}

impl FrameTime {
    /// A frame begins at `now` (once a frame, at the same point of each): the smoothed time of the frames before it
    /// in milliseconds, within [`FRAME_TIME_MS`], or 0 while not known (the first frame, the first after a gap).
    pub(crate) fn tick(&mut self, now: Instant) -> f32 {
        let Some(last) = self.last.replace(now) else {
            return 0.0;
        };
        let ms = now.saturating_duration_since(last).as_secs_f32() * 1000.0;
        if ms > *FRAME_TIME_MS.end() {
            self.smoothed_ms = 0.0;
            return 0.0;
        }
        let ms = ms.max(*FRAME_TIME_MS.start());
        self.smoothed_ms = if self.smoothed_ms == 0.0 { ms } else { smooth_frame_time(self.smoothed_ms, ms) };
        self.smoothed_ms
    }
}

/// `estimate` moved toward `sample`, the sample first held within [`FRAME_TIME_SPREAD`] of the estimate.
fn smooth_frame_time(estimate: f32, sample: f32) -> f32 {
    let held = sample.clamp(estimate / FRAME_TIME_SPREAD, estimate * FRAME_TIME_SPREAD);
    (estimate + FRAME_TIME_WEIGHT * (held - estimate)).clamp(*FRAME_TIME_MS.start(), *FRAME_TIME_MS.end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_frame_time_shrugs_off_one_hitch_and_follows_a_lasting_change() {
        let ms = |v: f32| Duration::from_secs_f32(v / 1000.0);
        let mut at = Instant::now();
        let mut t = FrameTime::default();
        // The first frame has no frame before it.
        assert_eq!(t.tick(at), 0.0);
        let mut step = |t: &mut FrameTime, v: f32| {
            at += ms(v);
            t.tick(at)
        };
        // A steady 38.7 FPS base (the RTX 5070 4K report): the estimate is the frame time.
        for _ in 0..30 {
            step(&mut t, 25.8);
        }
        let steady = step(&mut t, 25.8);
        assert!((steady - 25.8).abs() < 0.01, "{steady}");
        // One 40 ms streaming frame: under 1 ms off, and the next ten frames stay within it.
        let hitch = step(&mut t, 40.0);
        assert!(hitch > steady && hitch - steady < 1.0, "{hitch}");
        for _ in 0..10 {
            let after = step(&mut t, 25.8);
            assert!((after - steady).abs() < 1.0, "{after}");
        }
        // Unclamped, the eighth of one hitch would have moved it 1.75 ms.
        assert!(smooth_frame_time(25.8, 40.0) - 25.8 < 0.82);
        assert!(25.8 - smooth_frame_time(25.8, 1.0) < 0.65);
        // A lasting change of rate (to 40 ms) is followed within thirty frames.
        let mut last = 0.0;
        for _ in 0..30 {
            last = step(&mut t, 40.0);
        }
        assert!((last - 40.0).abs() < 1.0, "{last}");
        // A gap past 250 ms (a pause, a loading screen) is not a frame: unknown, then seeded anew.
        assert_eq!(step(&mut t, 400.0), 0.0);
        assert!((step(&mut t, 16.7) - 16.7).abs() < 0.01);
        // Within range always: a frame time under 1 ms counts as 1 ms.
        let mut fast = FrameTime::default();
        fast.tick(at);
        assert_eq!(fast.tick(at), *FRAME_TIME_MS.start());
        for (estimate, sample) in [(1.0, 0.0), (250.0, 250.0), (250.0, 1e9), (1.0, f32::MAX)] {
            assert!(FRAME_TIME_MS.contains(&smooth_frame_time(estimate, sample)), "{estimate} {sample}");
        }
    }
}
