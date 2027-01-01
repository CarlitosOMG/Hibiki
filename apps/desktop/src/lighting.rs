//! A playback-driven light envelope. Only transitions need frame deadlines.
use std::time::{Duration, Instant};

const RISE: Duration = Duration::from_millis(180);
const FALL: Duration = Duration::from_millis(500);
const PREVIEW: Duration = Duration::from_secs(2);
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Palette {
    #[default]
    Aurora,
    Sunset,
    Lagoon,
    Frost,
}

impl Palette {
    pub fn colors(self) -> [[u8; 3]; 2] {
        match self {
            Self::Aurora => [[48, 225, 255], [178, 94, 255]],
            Self::Sunset => [[255, 185, 72], [255, 57, 118]],
            Self::Lagoon => [[154, 255, 160], [0, 179, 201]],
            Self::Frost => [[255, 255, 255]; 2],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Thickness {
    Fine,
    #[default]
    Medium,
    Wide,
    ExtraWide,
}

impl Thickness {
    pub fn logical_pixels(self) -> u32 {
        match self {
            Self::Fine => 4,
            Self::Medium => 12,
            Self::Wide => 24,
            Self::ExtraWide => 40,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Change {
    Toggle,
    Preview,
    Palette(Palette),
    Thickness(Thickness),
    Reset,
}

#[derive(Default)]
pub struct Lighting {
    pub palette: Palette,
    pub thickness: Thickness,
    muted: bool,
    playing: bool,
    glow: Option<Glow>,
}

struct Glow {
    start: Instant,
    from: f32,
    release: Option<Instant>,
}

impl Lighting {
    pub fn enabled(&self) -> bool {
        !self.muted
    }

    pub fn can_preview(&self) -> bool {
        self.enabled() && !self.playing
    }

    pub fn playback(&mut self, playing: bool, now: Instant) -> bool {
        if self.playing == playing {
            return false;
        }
        self.playing = playing;
        if self.muted {
            return false;
        }
        self.transition(now, (!playing).then_some(now));
        true
    }

    pub fn suspend(&mut self) -> bool {
        self.playing = false;
        self.glow.take().is_some()
    }

    pub fn apply(&mut self, change: Change, now: Instant) {
        match change {
            Change::Toggle => self.muted = !self.muted,
            Change::Palette(palette) => self.palette = palette,
            Change::Thickness(thickness) => self.thickness = thickness,
            Change::Reset => {
                self.palette = Palette::default();
                self.thickness = Thickness::default();
                self.muted = false;
            }
            Change::Preview => {}
        }
        let release = if self.muted {
            Some(now)
        } else if self.playing {
            None
        } else {
            Some(now + PREVIEW)
        };
        self.transition(now, release);
    }

    fn transition(&mut self, start: Instant, release: Option<Instant>) {
        let (from, _) = self.sample(start);
        self.glow = Some(Glow {
            start,
            from,
            release,
        });
    }

    /// Return opacity and the next wakeup. A held preview needs only one
    /// wakeup at its release time. The terminal clear has no successor.
    pub fn sample(&self, now: Instant) -> (f32, Option<Instant>) {
        let Some(Glow {
            start,
            from,
            release,
        }) = self.glow
        else {
            return (0.0, None);
        };
        let peak = release.map_or(now, |end| end.min(now));
        let rise = ease(peak.saturating_duration_since(start), RISE);
        let level = from + (1.0 - from) * rise;
        if let Some(end) = release
            && now >= end
        {
            let fade = ease(now - end, FALL);
            let next = (fade < 1.0 && level > 0.0).then(|| (now + FRAME).min(end + FALL));
            return (level * (1.0 - fade), next);
        }
        if level < 1.0 {
            return (level, Some((now + FRAME).min(start + RISE)));
        }
        (level, release)
    }
}

fn ease(elapsed: Duration, duration: Duration) -> f32 {
    let t = (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_is_static_and_pause_ends_on_a_clear_frame() {
        let start = Instant::now();
        let mut light = Lighting::default();
        assert_eq!(light.sample(start), (0.0, None));
        assert!(light.playback(true, start));
        assert!(light.sample(start).1.is_some());
        let pause = start + RISE;
        assert_eq!(light.sample(pause), (1.0, None));
        assert!(light.playback(false, pause));
        let middle = pause + FALL / 2;
        assert!(!light.playback(false, middle));
        assert_eq!(light.sample(middle).0, 0.5);
        assert_eq!(light.sample(pause + FALL), (0.0, None));
    }

    #[test]
    fn resume_reverses_a_fade_without_a_jump() {
        let mut light = Lighting::default();
        let now = Instant::now();
        light.playback(true, now);
        light.playback(false, now + RISE);
        let resume = now + RISE + FALL / 2;
        light.playback(true, resume);
        assert_eq!(light.sample(resume).0, 0.5);
        assert_eq!(light.sample(resume + FALL), (1.0, None));
    }

    #[test]
    fn preview_sleeps_until_release_and_skips_overdue_frames() {
        let now = Instant::now();
        let mut light = Lighting::default();
        assert!(light.can_preview());
        light.apply(Change::Palette(Palette::Sunset), now);
        light.apply(Change::Thickness(Thickness::Wide), now);
        assert_eq!(light.palette, Palette::Sunset);
        assert_eq!(light.thickness.logical_pixels(), 24);
        assert_eq!(light.sample(now + RISE), (1.0, Some(now + PREVIEW)));
        assert_eq!(light.sample(now + PREVIEW + FALL * 2), (0.0, None));
    }

    #[test]
    fn muting_survives_updates_and_lock_cancels_the_preview() {
        let mut light = Lighting::default();
        let start = Instant::now();
        light.apply(Change::Toggle, start);
        assert!(!light.can_preview());
        assert!(!light.playback(true, start));
        assert_eq!(light.sample(start + RISE), (0.0, None));
        light.apply(Change::Reset, start);
        assert!(!light.can_preview());
        assert_eq!(light.sample(start + RISE), (1.0, None));
        light.playback(false, start + RISE);
        light.apply(Change::Preview, start + RISE);
        assert!(light.suspend());
        assert_eq!(light.sample(start + RISE), (0.0, None));
        assert!(light.playback(true, start + RISE));
    }
}
