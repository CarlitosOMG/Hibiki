//! One explicitly loaded file. Session selection remains owned by the media model.
mod menu;
use hibiki::lyrics::file as storage;

use hibiki::{
    lyrics::MAX_OFFSET,
    media::{InstanceId, Selection, Session, Timeline, Track},
};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
    time::Instant,
};
use storage::Document;
use winit::{event_loop::EventLoopProxy, window::Window};

#[derive(Clone, Copy)]
pub(super) enum Action {
    Open,
    Shift(i64),
    Reset,
    Save,
    Close,
}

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

enum Done {
    Loaded(Document, Option<Binding>),
    Saved(i64),
}

type Reply = Result<Done, &'static str>;

#[derive(Default)]
pub(super) struct Local {
    document: Option<Document>,
    owner: Option<Binding>,
    clock: Option<Timeline>,
    hidden: bool,
    notice: Option<&'static str>,
    pending: Option<Receiver<Reply>>,
    saving: Option<SaveJob>,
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

    pub fn active(&self) -> bool {
        self.document.is_some() && !self.hidden && self.pending.is_none()
    }

    pub fn install(&mut self, proxy: EventLoopProxy<()>) {
        self.proxy = Some(proxy);
    }

    // At most one read or explicit save is in flight. Capture all inputs
    // before leaving the UI thread, including the selected media instance.
    fn start(&mut self, saving: bool, task: impl FnOnce() -> Reply + Send + 'static) {
        let Some(proxy) = self.proxy.clone() else {
            return;
        };
        let (tx, rx) = mpsc::sync_channel(1);
        self.notice = Some(if saving {
            "Saving adjustment…"
        } else {
            "Opening LRC…"
        });
        if let Ok(job) = thread::Builder::new()
            .name("local-lrc".into())
            .spawn(move || {
                let _ = tx.send(task());
                let _ = proxy.send_event(());
            })
        {
            if saving {
                self.saving = Some(SaveJob(Some(job)));
            }
            self.pending = Some(rx);
        } else {
            self.notice = Some("Cannot start lyrics worker");
        }
    }

    pub fn load(&mut self, path: PathBuf, media: &Selection) {
        if self.pending.is_some() || media.locked() {
            return;
        }
        let owner = media.selected().map(Binding::from);
        self.start(false, move || {
            storage::load(path).map(|file| Done::Loaded(file, owner))
        });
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
        self.saving = None;
        self.notice = match result {
            Ok(Done::Loaded(file, owner)) => {
                self.document = Some(file);
                self.owner = owner;
                None
            }
            Ok(Done::Saved(value)) => {
                if let Some(file) = &mut self.document {
                    file.saved = value;
                }
                Some("Adjustment saved")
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

    pub fn choose(&mut self, window: &Window, media: &Selection) {
        if media.locked() {
            return;
        }
        match menu::show(window, self) {
            Ok(Some(Action::Open)) => match menu::pick(window) {
                Ok(Some(path)) => self.load(path, media),
                Ok(None) => {}
                Err(_) => self.notice = Some("Cannot open the file picker"),
            },
            Ok(Some(action)) => self.apply(action),
            Ok(None) => {}
            Err(error) => eprintln!("Cannot open lyrics menu: {error}"),
        }
    }

    pub fn apply(&mut self, action: Action) {
        if self.pending.is_some() {
            return;
        }
        self.notice = None;
        if matches!(action, Action::Close) {
            self.document = None;
            self.owner = None;
            self.clock = None;
            return;
        }
        let Some(file) = &mut self.document else {
            return;
        };
        match action {
            Action::Shift(delta) => {
                file.adjustment = file
                    .adjustment
                    .saturating_add(delta)
                    .clamp(-MAX_OFFSET, MAX_OFFSET)
            }
            Action::Reset => file.adjustment = 0,
            Action::Save => {
                let path = file.path.clone();
                let value = file.adjustment;
                self.start(true, move || {
                    storage::save(&path, value)
                        .map(|()| Done::Saved(value))
                        .map_err(|_| "Cannot save · Check folder permissions or companion file")
                });
            }
            _ => {}
        }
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

struct SaveJob(Option<thread::JoinHandle<()>>);

impl Drop for SaveJob {
    fn drop(&mut self) {
        // A close immediately after Save must not truncate a new companion.
        if let Some(worker) = self.0.take() {
            let _ = worker.join();
        }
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
        lyrics.apply(Action::Shift(50));
        assert_eq!(lyrics.view(now).0.unwrap().current, "middle");
        assert!(lyrics.badge().ends_with("ms*"));
        lyrics.apply(Action::Reset);
        assert_eq!(lyrics.view(now).0.unwrap().current, "start");
        lyrics.apply(Action::Close);
        assert_eq!(lyrics.view(now), (None, None));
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
        assert!(lyrics.active());
        for (id, title) in [(1, "different"), (2, "first")] {
            select(&mut selection, id, title, None);
            lyrics.sync(&selection);
            assert_eq!(lyrics.view(now), (None, None));
            assert!(!lyrics.active());
        }
        select(&mut selection, 1, "first", None);
        lyrics.sync(&selection);
        assert!(lyrics.active());
        selection.update(Snapshot::Locked);
        lyrics.sync(&selection);
        assert_eq!(lyrics.view(now), (None, None));
    }
}
