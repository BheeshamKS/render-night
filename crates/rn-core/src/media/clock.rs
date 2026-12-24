// Render Night - monotonic playback clock with clean frame dropping.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Instant;

/// One clock tick result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tick {
    /// Frame index to show now.
    pub frame: i32,
    /// True when the shown frame changed since the last tick.
    pub changed: bool,
    /// Frames skipped on this tick because the UI was late.
    pub dropped: u64,
}

/// Wall-clock driven playback clock for a frame range `start..=end`.
/// Playback position is always `anchor + elapsed * fps * speed`, so a slow
/// decode drops late frames instead of building a lag queue or slowing the
/// event loop.
#[derive(Clone, Debug)]
pub struct MonotonicClock {
    pub start: i32,
    pub end: i32,
    pub frame: i32,
    pub fps: f64,
    pub speed: f64,
    pub playing: bool,
    pub looped: bool,
    anchor: Instant,
    anchor_frame: f64,
    pub dropped: u64,
    pub presented: u64,
}

impl MonotonicClock {
    pub fn new(start: i32, end: i32, fps: f64) -> Self {
        let end = end.max(start);
        Self {
            start,
            end,
            frame: start,
            fps: if fps > 0.0 { fps } else { 24.0 },
            speed: 1.0,
            playing: false,
            looped: true,
            anchor: Instant::now(),
            anchor_frame: start as f64,
            dropped: 0,
            presented: 0,
        }
    }

    pub fn play(&mut self, now: Instant) {
        if !self.playing {
            self.playing = true;
            self.anchor = now;
            self.anchor_frame = self.frame as f64;
        }
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn seek(&mut self, frame: i32, now: Instant) {
        self.frame = frame.clamp(self.start, self.end);
        self.anchor_frame = self.frame as f64;
        self.anchor = now;
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed.clamp(-8.0, 8.0);
    }

    /// Advance the clock to `now`. Late frames are dropped and counted.
    pub fn tick(&mut self, now: Instant) -> Tick {
        if !self.playing {
            return Tick {
                frame: self.frame,
                changed: false,
                dropped: 0,
            };
        }
        let len = (self.end - self.start + 1).max(1) as f64;
        let elapsed = now.saturating_duration_since(self.anchor).as_secs_f64();
        let raw = self.anchor_frame + elapsed * self.fps * self.speed;
        let next = if self.looped {
            let offset = (raw - self.start as f64).rem_euclid(len);
            self.start + offset.floor() as i32
        } else {
            if raw >= self.end as f64 && self.speed >= 0.0 {
                self.pause();
                self.end
            } else if raw <= self.start as f64 && self.speed < 0.0 {
                self.pause();
                self.start
            } else {
                raw.floor() as i32
            }
        };
        if next == self.frame {
            return Tick {
                frame: self.frame,
                changed: false,
                dropped: 0,
            };
        }
        let step_abs = if self.looped {
            let d = (next - self.frame).rem_euclid(len as i32);
            if self.speed >= 0.0 {
                d
            } else {
                (self.frame - next).rem_euclid(len as i32)
            }
        } else {
            (next - self.frame).abs()
        };
        let dropped = (step_abs.max(1) - 1) as u64;
        self.dropped += dropped;
        self.presented += 1;
        self.frame = next;
        Tick {
            frame: next,
            changed: true,
            dropped,
        }
    }

    pub fn drop_rate_pct(&self) -> f64 {
        let total = self.presented + self.dropped;
        if total == 0 {
            0.0
        } else {
            self.dropped as f64 / total as f64 * 100.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn advances_with_wall_clock_and_drops_late_frames() {
        let t0 = Instant::now();
        let mut c = MonotonicClock::new(1, 100, 24.0);
        c.play(t0);
        let a = c.tick(t0 + Duration::from_millis(42));
        assert_eq!(a.frame, 2);
        assert_eq!(a.dropped, 0);
        // 250 ms late: 6 frames ahead of frame 2 -> frames 3..7 dropped.
        let late = c.tick(t0 + Duration::from_millis(292));
        assert_eq!(late.frame, 8);
        assert_eq!(late.dropped, 5);
        assert_eq!(c.dropped, 5);
        // Same instant again: no change, no drops.
        let same = c.tick(t0 + Duration::from_millis(292));
        assert!(!same.changed);
        assert_eq!(same.dropped, 0);
    }

    #[test]
    fn shuttle_speed_scales_position() {
        let t0 = Instant::now();
        let mut c = MonotonicClock::new(0, 99, 10.0);
        c.set_speed(4.0);
        c.play(t0);
        let t = c.tick(t0 + Duration::from_millis(250));
        assert_eq!(t.frame, 10); // 0.25 s * 10 fps * 4x
    }

    #[test]
    fn loops_without_counting_drops_and_pauses_at_end() {
        let t0 = Instant::now();
        let mut c = MonotonicClock::new(1, 10, 24.0);
        c.seek(10, t0);
        c.play(t0);
        let t = c.tick(t0 + Duration::from_millis(50));
        assert_eq!(t.frame, 1);
        assert_eq!(t.dropped, 0);
        c.looped = false;
        c.seek(9, t0);
        c.play(t0);
        let t = c.tick(t0 + Duration::from_millis(500));
        assert_eq!(t.frame, 10);
        assert!(!c.playing);
        assert_eq!(c.drop_rate_pct(), 0.0);
    }
}
