//! Local, line-timed LRC. Positive offsets advance the words relative to audio.
pub mod file;

use std::sync::Arc;

const MAX_STAMPS: usize = 16_384;
const MAX_LINE: usize = 512;
pub const MAX_OFFSET: i64 = 600_000;

#[derive(Debug, PartialEq, Eq)]
struct Cue {
    ms: i64,
    text: Arc<str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lyrics {
    cues: Vec<Cue>,
    pub offset_ms: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lines<'a> {
    pub previous: &'a str,
    pub current: &'a str,
    pub next: &'a str,
    pub change_ms: Option<i64>,
}

fn timestamp(tag: &str) -> Option<i64> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    if minutes.is_empty()
        || minutes.len() > 6
        || seconds.len() != 2
        || fraction.len() > 3
        || !minutes
            .bytes()
            .chain(seconds.bytes())
            .chain(fraction.bytes())
            .all(|n| n.is_ascii_digit())
        || (fraction.is_empty() && rest != seconds)
    {
        return None;
    }
    let seconds = seconds.parse::<i64>().ok()?;
    if seconds >= 60 {
        return None;
    }
    let sub = match fraction.len() {
        0 => 0,
        digits => fraction.parse::<i64>().ok()? * 10_i64.pow(3 - digits as u32),
    };
    Some((minutes.parse::<i64>().ok()? * 60 + seconds) * 1000 + sub)
}

impl Lyrics {
    pub fn parse(input: &str) -> Result<Self, &'static str> {
        let mut cues = Vec::new();
        let mut offset_ms = 0;
        for raw in input.trim_start_matches('\u{feff}').lines() {
            let mut rest = raw.trim();
            let mut stamps = Vec::new();
            while let Some((tag, tail)) = rest.strip_prefix('[').and_then(|v| v.split_once(']')) {
                if let Some(ms) = timestamp(tag) {
                    if cues.len() + stamps.len() >= MAX_STAMPS {
                        return Err("Too many LRC timestamps");
                    }
                    stamps.push(ms);
                } else if !stamps.is_empty() {
                    break; // Bracketed text after a timestamp is part of the line.
                } else if let Some((key, value)) = tag.split_once(':')
                    && key.trim().eq_ignore_ascii_case("offset")
                {
                    offset_ms = value
                        .trim()
                        .parse::<i64>()
                        .ok()
                        .filter(|v| (-MAX_OFFSET..=MAX_OFFSET).contains(v))
                        .ok_or("Invalid LRC offset")?;
                }
                rest = tail.trim_start();
            }
            if stamps.is_empty() {
                continue;
            }
            let line: Arc<str> = rest
                .chars()
                .filter(|c| !c.is_control())
                .take(MAX_LINE)
                .collect::<String>()
                .into();
            // Share the text of repeated choruses. Never expand unbounded input per stamp.
            cues.extend(stamps.into_iter().map(|ms| Cue {
                ms,
                text: line.clone(),
            }));
        }
        if !cues.iter().any(|c| !c.text.is_empty()) {
            return Err("No timed lines in this LRC");
        }
        // For colliding timestamps prefer the last line in source order.
        cues.sort_by_key(|c| c.ms);
        cues.reverse();
        cues.dedup_by_key(|c| c.ms);
        cues.reverse();
        Ok(Self { cues, offset_ms })
    }

    /// Resolve the complete view from one absolute position. No cursor survives a seek.
    pub fn at(&self, position_ms: i64, adjustment_ms: i64) -> Lines<'_> {
        let shift = self.offset_ms.saturating_add(adjustment_ms);
        let time = position_ms.saturating_add(shift);
        let next = self.cues.partition_point(|cue| cue.ms <= time);
        let line = |index: usize| self.cues.get(index).map_or("", |cue| cue.text.as_ref());
        Lines {
            previous: line(next.wrapping_sub(2)),
            current: line(next.wrapping_sub(1)),
            next: line(next),
            change_ms: self.cues.get(next).map(|cue| cue.ms.saturating_sub(shift)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_bom_unicode_repeated_stamps_and_mixed_precision() {
        let song=Lyrics::parse("\u{feff}[ar:Test]\r\n[01:00.125][00:02.5] 響 & café\r\n[00:03.09]two\n[00:04] [bridge]").unwrap();
        assert_eq!(
            song.at(0, 0),
            Lines {
                previous: "",
                current: "",
                next: "響 & café",
                change_ms: Some(2500)
            }
        );
        assert_eq!(song.at(2500, 0).current, "響 & café");
        assert_eq!(song.at(3090, 0).current, "two");
        assert_eq!(song.at(4000, 0).current, "[bridge]");
        assert_eq!(song.at(60125, 0).current, "響 & café");
        assert_eq!(song.at(70000, 0).change_ms, None);
    }

    #[test]
    fn seeks_recompute_neighbors_and_clear_on_instrumental_breaks() {
        let song =
            Lyrics::parse("[00:05.00]end\n[00:02.00]early\n[00:03.00]\n[00:04.00]middle").unwrap();
        assert_eq!(song.at(5000, 0).current, "end");
        assert_eq!(
            song.at(3200, 0),
            Lines {
                previous: "early",
                current: "",
                next: "middle",
                change_ms: Some(4000)
            }
        );
        assert_eq!(song.at(2000, 0).next, "");
        assert_eq!(song.at(1999, 0).current, "");
        assert_eq!(song.at(4500, 0).next, "end");
    }

    #[test]
    fn equal_times_use_the_last_line_without_a_zero_duration_neighbor() {
        let song = Lyrics::parse("[00:01]draft\n[00:01]final\n[00:02]next").unwrap();
        assert_eq!(song.at(0, 0).next, "final");
        assert_eq!(song.at(1000, 0).previous, "");
        assert_eq!(song.at(2000, 0).previous, "final");
    }

    #[test]
    fn source_offset_and_signed_user_correction_move_the_same_boundary() {
        let song = Lyrics::parse("[offset:+100]\n[00:01.00]point").unwrap();
        assert_eq!(song.at(0, -150).change_ms, Some(1050));
        assert_eq!(song.at(1049, -150).current, "");
        assert_eq!(song.at(1050, -150).current, "point");
        assert_eq!(song.at(850, 50).current, "point");
        assert_eq!(song.at(0, 1000).current, "point");
    }

    #[test]
    fn rejects_untimed_and_invalid_input_without_panicking() {
        for invalid in [
            "",
            "text",
            "[00:99.2]bad",
            "[00:01.0005]bad",
            "[00:01]",
            "[offset:abc]\n[00:00]a",
            "[offset:99999999999999999999]\n[00:00]a",
            "[99999999999999:00]bad",
        ] {
            assert!(Lyrics::parse(invalid).is_err());
        }
        assert!(Lyrics::parse(&"[00:01]x\n".repeat(MAX_STAMPS + 1)).is_err());
    }
}
