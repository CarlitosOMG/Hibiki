//! One explicitly loaded file. Session selection remains owned by the media model.
use hibiki::lyrics::file as storage;

use hibiki::media::{InstanceId, Selection, Session, Timeline, Track};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
    time::Instant,
};
use storage::Document;
use winit::event_loop::EventLoopProxy;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Caption {
    pub heading: String,
    pub current: String,
    pub next: String,
}

struct Binding(InstanceId, Track);

impl From<&Session> for Binding {
    fn from(s: &Session) -> Self {
        Self(s.instance, s.track.clone())
    }
}

impl Binding {
    fn matches(&self, s: &Session) -> bool {
        self.0 == s.instance && self.1 == s.track
    }
}

type Reply = Result<(Document, Option<Binding>), &'static str>;

#[derive(Default)]
pub(super) struct Local {
    document: Option<Document>,
    owner: Option<Binding>,
    clock: Option<Timeline>,
    hidden: bool,
    notice: Option<&'static str>,
    pending: Option<Receiver<Reply>>,
    proxy: Option<EventLoopProxy<()>>,
}

impl Local {
    pub fn badge(&self) -> String {
        if self.hidden {
            return "lyrics".into();
        }
        if self.pending.is_some() {
            return "working".into();
        }
        if let Some(file) = &self.document {
            let flag = if file.adjustment == file.saved {
                ""
            } else {
                "*"
            };
            return format!("{:+} ms{flag}", file.adjustment);
        }
        if self.notice.is_some() {
            "check LRC"
        } else {
            "lyrics"
        }
        .into()
    }

    pub fn install(&mut self, proxy: EventLoopProxy<()>) {
        self.proxy = Some(proxy);
    }

    pub fn load(&mut self, path: PathBuf, media: &Selection) {
        if self.pending.is_some() || media.locked() {
            return;
        }
        let owner = media.selected().map(Binding::from);
        let Some(proxy) = self.proxy.clone() else {
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        self.notice = Some("Opening LRC…");
        if thread::Builder::new()
            .name("local-lrc".into())
            .spawn(move || {
                let _ = tx.send(storage::load(path).map(|file| (file, owner)));
                let _ = proxy.send_event(());
            })
            .is_ok()
        {
            self.pending = Some(rx);
        } else {
            self.notice = Some("Cannot start lyrics worker");
        }
    }

    pub fn receive(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => Err("Lyrics worker stopped"),
        };
        self.pending = None;
        self.notice = match result {
            Ok((file, owner)) => {
                self.document = Some(file);
                self.owner = owner;
                None
            }
            Err(error) => Some(error),
        };
        true
    }

    /// Bind an early load once, then never display this file on a different
    /// session or track. Suppress even previews when the desktop is locked.
    pub fn sync(&mut self, media: &Selection) -> bool {
        if self.document.is_none() && self.notice.is_none() {
            return false;
        }
        let selected = media.selected();
        if self.document.is_some() && self.owner.is_none() {
            self.owner = selected.map(Binding::from);
        }
        let hidden = media.locked()
            || self
                .owner
                .as_ref()
                .is_some_and(|key| !selected.is_some_and(|s| key.matches(s)));
        let clock = if hidden {
            None
        } else {
            selected.and_then(|s| s.timeline)
        };
        let changed = self.hidden != hidden || self.clock != clock;
        self.hidden = hidden;
        self.clock = clock;
        changed
    }

    pub fn view(&self, now: Instant) -> (Option<Caption>, Option<Instant>) {
        if self.hidden {
            return (None, None);
        }
        let status = self.notice.unwrap_or_default();
        let Some(file) = &self.document else {
            return (
                self.notice.map(|message| Caption {
                    heading: "Local lyrics  ·  F9".into(),
                    current: message.into(),
                    next: String::new(),
                }),
                None,
            );
        };
        let position = self.clock.map(|c| c.position_ms(now)).unwrap_or(0);
        let lines = file.lyrics.at(position, file.adjustment);
        let deadline = self.clock.and_then(|c| c.deadline(now, lines.change_ms?));
        let mode = if !status.is_empty() {
            status
        } else if self.clock.is_none() {
            "Waiting for media position"
        } else if file.adjustment != file.saved {
            "Unsaved"
        } else {
            "Lyrics"
        };
        let heading = if mode == "Lyrics" && !lines.previous.is_empty() {
            lines.previous.into()
        } else {
            format!("{mode}  ·  {:+} ms  ·  F9", file.adjustment)
        };
        let current = if self.clock.is_none() && lines.current.is_empty() {
            lines.next
        } else {
            lines.current
        };
        let next = if self.clock.is_none() && lines.current.is_empty() {
            ""
        } else {
            lines.next
        };
        (
            Some(Caption {
                heading,
                current: current.into(),
                next: next.into(),
            }),
            deadline,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hibiki::{
        lyrics::Lyrics,
        media::{Playback, Reading, SessionId, Snapshot},
    };
    use std::time::Duration;

    fn local() -> Local {
        Local {
            document: Some(Document {
                lyrics: Lyrics::parse("[00:00.00]start\n[00:02.00]middle\n[00:08.00]finish")
                    .unwrap(),
                path: "test.lrc".into(),
                adjustment: 0,
                saved: 0,
            }),
            ..Default::default()
        }
    }

    fn select(state: &mut Selection, id: u64, title: &str, timeline: Option<Timeline>) {
        state.update(Snapshot::Ready {
            sessions: vec![Session {
                id: SessionId(id),
                instance: InstanceId(id),
                source: "Local test".into(),
                track: Track {
                    title: title.into(),
                    artist: String::new(),
                },
                playback: Playback::Playing,
                timeline,
                controls: None,
            }],
            current: Some(SessionId(id)),
        });
    }

    #[test]
    fn changes_lines_at_deadlines_and_resolves_paused_seeks_immediately() {
        let now = Instant::now();
        let mut lyrics = local();
        let mut selection = Selection::default();
        let clock = |position, rate| {
            Timeline::sample(
                None,
                Reading {
                    position,
                    end: Some(10000),
                    revision: position,
                },
                now,
                Duration::ZERO,
                rate,
            )
        };
        select(&mut selection, 1, "track", clock(0, 1.0));
        assert!(lyrics.sync(&selection));
        let (first, deadline) = lyrics.view(now);
        assert_eq!(first.unwrap().current, "start");
        assert_eq!(deadline, Some(now + Duration::from_secs(2)));
        assert_eq!(lyrics.view(deadline.unwrap()).0.unwrap().current, "middle");
        for (time, line) in [(9000, "finish"), (1950, "start")] {
            select(&mut selection, 1, "track", clock(time, 0.0));
            assert!(lyrics.sync(&selection));
            let (cue, deadline) = lyrics.view(now + Duration::from_secs(15));
            assert_eq!(cue.unwrap().current, line);
            assert_eq!(deadline, None);
        }
    }

    #[test]
    fn preview_has_no_timer_and_does_not_leak_across_tracks_sessions_or_lock() {
        let now = Instant::now();
        let mut lyrics = local();
        let mut selection = Selection::default();
        lyrics.sync(&selection);
        assert!(lyrics.view(now).0.is_some());
        assert!(lyrics.view(now).1.is_none());
        select(&mut selection, 1, "first", None);
        lyrics.sync(&selection);
        assert!(lyrics.view(now).0.is_some());
        for (id, title) in [(1, "different"), (2, "first")] {
            select(&mut selection, id, title, None);
            lyrics.sync(&selection);
            assert_eq!(lyrics.view(now), (None, None));
            assert!(lyrics.view(now).0.is_none());
        }
        select(&mut selection, 1, "first", None);
        lyrics.sync(&selection);
        assert!(lyrics.view(now).0.is_some());
        selection.update(Snapshot::Locked);
        lyrics.sync(&selection);
        assert_eq!(lyrics.view(now), (None, None));
    }
}
