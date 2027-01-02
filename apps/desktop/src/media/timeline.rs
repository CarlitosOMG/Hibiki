//! Translate a provider position into an immutable monotonic playback anchor.
use std::time::{Duration, Instant};

/// All values are in milliseconds relative to the start of the track.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reading {
    pub position: i64,
    pub end: Option<i64>,
    pub revision: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timeline {
    reading: Reading,
    anchor: Instant,
    position: i64,
    speed: u32,
}

impl Timeline {
    /// Repeated notifications can carry an unchanged sample. In particular
    /// some providers only update their position on seeks, not on pause.
    pub fn sample(
        previous: Option<Self>,
        reading: Reading,
        now: Instant,
        age: Duration,
        rate: f64,
    ) -> Option<Self> {
        if reading.position < 0
            || reading.end.is_some_and(|end| end <= 0)
            || !rate.is_finite()
            || !(0.0..=32.0).contains(&rate)
        {
            return None;
        }
        let speed = (rate * 1000.0).round() as u32;
        let mut clock = Self {
            reading,
            anchor: now,
            position: reading.position,
            speed,
        };
        if let Some(last) = previous
            && last.reading == reading
        {
            if last.speed == speed {
                return Some(last);
            }
            clock.position = last.position_ms(now);
        } else {
            clock.position = clock.advance(age);
        }
        Some(clock)
    }

    fn advance(self, elapsed: Duration) -> i64 {
        let delta = elapsed.as_micros().saturating_mul(self.speed.into()) / 1_000_000;
        self.position
            .saturating_add(i64::try_from(delta).unwrap_or(i64::MAX))
            .min(self.reading.end.unwrap_or(i64::MAX))
    }

    pub fn position_ms(self, now: Instant) -> i64 {
        self.advance(now.saturating_duration_since(self.anchor))
    }

    /// Only schedule the next visible line, never a fixed refresh interval.
    pub fn deadline(self, now: Instant, next_ms: i64) -> Option<Instant> {
        if self.speed == 0 || self.reading.end.is_some_and(|end| next_ms > end) {
            return None;
        }
        let remaining = next_ms.checked_sub(self.position_ms(now))?;
        if remaining <= 0 {
            return None;
        }
        let micros = (remaining as u64)
            .checked_mul(1_000_000)?
            .div_ceil(self.speed.into());
        now.checked_add(Duration::from_micros(micros))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(position: i64) -> Reading {
        Reading {
            position,
            end: Some(90_000),
            revision: position,
        }
    }

    #[test]
    fn playing_seeks_both_ways_and_paused_seeks_have_no_ticks() {
        let now = Instant::now();
        let play =
            Timeline::sample(None, reading(0), now, Duration::from_millis(200), 1.5).unwrap();
        assert_eq!(play.position_ms(now), 300);
        let later = now + Duration::from_secs(2);
        assert_eq!(play.position_ms(later), 3300);
        assert_eq!(play.deadline(now, 3300), Some(later));
        let forward =
            Timeline::sample(Some(play), reading(44000), later, Duration::ZERO, 1.0).unwrap();
        let back =
            Timeline::sample(Some(forward), reading(240), later, Duration::ZERO, 0.0).unwrap();
        assert_eq!(forward.position_ms(later), 44000);
        assert_eq!(back.position_ms(later + Duration::from_secs(35)), 240);
        assert_eq!(back.deadline(later, 1000), None);
        assert!(play.deadline(now, 90001).is_none());
        assert_eq!(play.position_ms(now + Duration::from_secs(200)), 90000);
    }

    #[test]
    fn same_anchor_survives_noise_pause_and_resume_without_including_paused_time() {
        let t = Instant::now();
        let t1 = t + Duration::from_secs(4);
        let t2 = t1 + Duration::from_secs(42);
        let input = reading(1000);
        let sample =
            |last, now, rate| Timeline::sample(last, input, now, Duration::ZERO, rate).unwrap();
        let live = sample(None, t, 1.0);
        assert_eq!(sample(Some(live), t1, 1.0), live);
        let paused = sample(Some(live), t1, 0.0);
        assert_eq!(paused.position_ms(t2), 5000);
        let resumed = sample(Some(paused), t2, 1.0);
        assert_eq!(resumed.position_ms(t2 + Duration::from_secs(1)), 6000);
        let restart = Timeline::sample(
            Some(resumed),
            Reading {
                revision: 99,
                ..input
            },
            t2,
            Duration::ZERO,
            1.0,
        )
        .unwrap();
        assert_eq!(restart.position_ms(t2), 1000);
    }

    #[test]
    fn no_invalid_samples_or_unbounded_wakes() {
        let now = Instant::now();
        for rate in [f64::NAN, f64::INFINITY, -1.0, 100.0] {
            assert!(Timeline::sample(None, reading(400), now, Duration::ZERO, rate).is_none());
        }
        assert!(Timeline::sample(None, reading(-1), now, Duration::ZERO, 1.0).is_none());
    }
}
