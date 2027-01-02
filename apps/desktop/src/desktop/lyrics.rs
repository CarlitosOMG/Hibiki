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

// Only the latest open can commit. Taking the path starts its read;
// replacing this slot while busy queues one successor behind the worker.
struct Open {
    owner: Option<Binding>,
    queued_path: Option<PathBuf>,
}

enum Done {
    Loaded(Document),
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
    opening: Option<Open>,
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
            self.opening = None;
            self.notice = Some("Cannot start lyrics worker");
        }
    }

    pub fn load(&mut self, path: PathBuf, media: &Selection) {
        if media.locked() {
            return;
        }
        self.opening = Some(Open {
            owner: media.selected().map(Binding::from),
            queued_path: Some(path),
        });
        if self.pending.is_none() {
            self.start_open();
        } else {
            self.notice = Some("Latest LRC queued…");
        }
    }

    fn start_open(&mut self) {
        if let Some(path) = self
            .opening
            .as_mut()
            .and_then(|open| open.queued_path.take())
        {
            self.start(false, move || storage::load(path).map(Done::Loaded));
        }
    }

    fn receive(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => Err("Lyrics worker stopped"),
        };
        self.pending = None;
        let saving = self.saving.take().is_some();
        if !saving {
            let Some(open) = &self.opening else {
                return true; // Canceled by Close, lock or selection change.
            };
            if open.queued_path.is_some() {
                // A newer open supersedes both success and failure.
                self.start_open();
                return true;
            }
        }
        self.notice = match result {
            Ok(Done::Loaded(file)) => {
                self.document = Some(file);
                self.owner = self.opening.take().and_then(|open| open.owner);
                None
            }
            Ok(Done::Saved(value)) => {
                if let Some(file) = &mut self.document {
                    file.saved = value;
                }
                Some("Adjustment saved")
            }
            Err(error) => {
                // A failed save must leave the unsaved document available.
                let canceled = self.opening.take();
                if saving && canceled.is_some() {
                    Some("Save failed · Open canceled · Retry saving")
                } else {
                    Some(error)
                }
            }
        };
        self.start_open();
        true
    }

    /// Bind early opens to the first selection. A mismatch cancels pending
    /// opens but only hides a document that was already installed.
    pub fn sync(&mut self, media: &Selection) -> bool {
        let selected = media.selected();
        // Invalidate before polling: the catalog and the worker can wake winit
        // together. Even returning to the same track cannot revive an old read.
        let mut changed = false;
        if let Some(open) = &mut self.opening {
            if open.owner.is_none() {
                open.owner = selected.map(Binding::from);
            }
            let owner = open.owner.as_ref();
            if media.locked() || owner.is_some_and(|key| !selected.is_some_and(|s| key.matches(s)))
            {
                self.opening = None;
                self.notice = None;
                changed = true;
            }
        }
        changed |= self.receive();
        if self.document.is_none() && self.notice.is_none() {
            self.hidden = false;
            self.clock = None;
            return changed;
        }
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
        changed |= self.hidden != hidden || self.clock != clock;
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
        if self.pending.is_some() && (self.saving.is_some() || !matches!(action, Action::Close)) {
            return;
        }
        self.notice = None;
        if matches!(action, Action::Close) {
            self.opening = None;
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

    // With no winit proxy installed, supply controlled worker completions.
    // Deliver in event order without depending on disk speed or sleeps.
    fn hold(local: &mut Local) -> mpsc::SyncSender<Reply> {
        let (tx, rx) = mpsc::sync_channel(1);
        assert!(local.pending.replace(rx).is_none());
        tx
    }

    fn loaded(path: &str) -> Reply {
        let mut file = local().document.unwrap();
        file.path = path.into();
        Ok(Done::Loaded(file))
    }

    #[test]
    fn latest_open_waits_for_the_old_read_and_ignores_its_result() {
        let mut media = Selection::default();
        let mut lyrics = Local::default();
        select(&mut media, 1, "A", None);
        lyrics.load("A.lrc".into(), &media);
        let a = hold(&mut lyrics);
        select(&mut media, 1, "B", None);
        lyrics.sync(&media);
        lyrics.load("first.lrc".into(), &media);
        lyrics.load("B.lrc".into(), &media);
        let open = lyrics.opening.as_ref().unwrap();
        assert_eq!(open.queued_path, Some("B.lrc".into()));

        a.send(loaded("A.lrc")).unwrap();
        lyrics.sync(&media);
        assert!(lyrics.document.is_none());
        assert!(lyrics.opening.as_ref().unwrap().queued_path.is_none());
        let b = hold(&mut lyrics);
        b.send(loaded("B.lrc")).unwrap();
        lyrics.sync(&media);
        assert!(lyrics.active());
        assert_eq!(lyrics.document.unwrap().path, PathBuf::from("B.lrc"));
    }

    #[test]
    fn a_selection_change_invalidates_a_ready_reply_before_commit() {
        let mut media = Selection::default();
        let mut lyrics = Local::default();
        lyrics.load("startup.lrc".into(), &media);
        let tx = hold(&mut lyrics);
        select(&mut media, 1, "same title", None);
        lyrics.sync(&media);
        tx.send(loaded("startup.lrc")).unwrap();
        select(&mut media, 2, "same title", None);
        lyrics.sync(&media);
        assert!(lyrics.document.is_none());
        assert!(lyrics.notice.is_none());
    }

    #[test]
    fn closing_or_locking_cancels_a_read_even_if_the_track_returns() {
        let mut media = Selection::default();
        select(&mut media, 1, "A", None);
        for close in [true, false] {
            let mut lyrics = Local::default();
            lyrics.load("A.lrc".into(), &media);
            let tx = hold(&mut lyrics);
            if close {
                lyrics.apply(Action::Close);
            } else {
                media.update(Snapshot::Locked);
                lyrics.sync(&media);
                select(&mut media, 1, "A", None);
            }
            tx.send(loaded("A.lrc")).unwrap();
            lyrics.sync(&media);
            assert!(lyrics.document.is_none());
            assert!(lyrics.notice.is_none());
        }
    }

    #[test]
    fn delayed_open_cannot_replace_the_current_tracks_document() {
        let mut lyrics = local();
        let mut media = Selection::default();
        select(&mut media, 1, "B", None);
        lyrics.sync(&media);
        lyrics.apply(Action::Shift(50));

        select(&mut media, 1, "A", None);
        lyrics.sync(&media);
        lyrics.load("A.lrc".into(), &media);
        let tx = hold(&mut lyrics);
        select(&mut media, 1, "B", None);
        lyrics.sync(&media);

        tx.send(loaded("A.lrc")).unwrap();
        lyrics.sync(&media);
        assert!(lyrics.active());
        let current = lyrics.document.unwrap();
        assert_eq!(current.path, PathBuf::from("test.lrc"));
        assert_eq!(current.adjustment, 50);
    }

    #[test]
    fn reopening_waits_for_the_original_documents_save_after_a_track_change() {
        let mut media = Selection::default();
        let mut lyrics = local();
        select(&mut media, 1, "A", None);
        lyrics.sync(&media);
        lyrics.apply(Action::Shift(-150));
        let tx = hold(&mut lyrics);
        lyrics.saving = Some(SaveJob(None));

        select(&mut media, 1, "B", None);
        lyrics.sync(&media);
        lyrics.load("test.lrc".into(), &media);
        lyrics.apply(Action::Close);
        lyrics.sync(&media);
        let open = lyrics.opening.as_ref().unwrap();
        assert_eq!(open.queued_path, Some("test.lrc".into()));
        assert_eq!(lyrics.document.as_ref().unwrap().saved, 0);
        assert!(lyrics.saving.is_some());

        tx.send(Ok(Done::Saved(-150))).unwrap();
        lyrics.sync(&media);
        assert_eq!(lyrics.document.as_ref().unwrap().saved, -150);
        assert!(lyrics.saving.is_none());
        assert!(lyrics.opening.as_ref().unwrap().queued_path.is_none());
        let next = hold(&mut lyrics);
        next.send(Err("Read failed")).unwrap();
        lyrics.sync(&media);
        assert_eq!(lyrics.notice, Some("Read failed"));
        select(&mut media, 1, "A", None);
        lyrics.sync(&media);
        assert!(lyrics.active());
        assert_eq!(lyrics.badge(), "-150 ms");
    }

    #[test]
    fn a_failed_save_cancels_the_waiting_open_and_keeps_the_edit() {
        let media = Selection::default();
        let mut lyrics = local();
        lyrics.apply(Action::Shift(50));
        let tx = hold(&mut lyrics);
        lyrics.saving = Some(SaveJob(None));
        lyrics.load("replacement.lrc".into(), &media);
        tx.send(Err("Write failed")).unwrap();
        lyrics.sync(&media);

        assert!(lyrics.active());
        assert!(lyrics.opening.is_none());
        assert!(lyrics.notice.unwrap().contains("Open canceled"));
        let original = lyrics.document.unwrap();
        assert_eq!(original.path, PathBuf::from("test.lrc"));
        assert_eq!((original.saved, original.adjustment), (0, 50));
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
