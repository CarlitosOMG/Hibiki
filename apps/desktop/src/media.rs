//! Owned presentation data. Windows handles stay with the media worker.

mod timeline;
pub use timeline::{Reading, Timeline};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionId(pub u64);

/// A single observed provider object. Never transferred by metadata matching.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InstanceId(pub u64);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Playback {
    Playing,
    Paused,
    Stopped,
    Changing,
    Opened,
    #[default]
    Unknown,
}

impl Playback {
    pub fn label(self) -> &'static str {
        match self {
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Stopped => "Stopped",
            Self::Changing => "Changing",
            Self::Opened => "Ready",
            Self::Unknown => "State unavailable",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub artist: String,
}

/// Commands the provider currently advertises, independent of playback state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    Play,
    Pause,
    PlayPauseToggle,
    Stop,
    Previous,
    Next,
    PlaybackPosition,
    Rewind,
    FastForward,
    PlaybackRate,
    Shuffle,
    Repeat,
    Record,
    ChannelUp,
    ChannelDown,
}

/// Captured from the session shown when the user began the interaction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Command {
    pub target: InstanceId,
    pub control: Control,
}

impl Command {
    /// Resolve once in the fresh catalog. Read capabilities and invoke the
    /// operation on that same object, even when the current player changes.
    pub fn dispatch<T: Copy>(
        self,
        mut live: impl Iterator<Item = (InstanceId, T)>,
        capabilities: impl FnOnce(T) -> Option<Vec<Control>>,
        send: impl FnOnce(T, Control) -> bool,
    ) -> bool {
        let Some((_, source)) = live.find(|(id, _)| *id == self.target) else {
            return false;
        };
        if !capabilities(source).is_some_and(|enabled| enabled.contains(&self.control)) {
            return false;
        }
        send(source, self.control)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub instance: InstanceId,
    pub source: String,
    pub track: Track,
    pub playback: Playback,
    pub timeline: Option<Timeline>,
    /// None means Windows could not report the controls. An empty list is valid.
    pub controls: Option<Vec<Control>>,
}

impl Session {
    pub fn label(&self) -> String {
        let source = if self.source.is_empty() {
            "Unknown app"
        } else {
            &self.source
        };
        let title = if self.track.title.is_empty() {
            "Unknown track"
        } else {
            &self.track.title
        };
        let mut text = format!("{} · {title}", self.playback.label());
        if !self.track.artist.is_empty() {
            text.push_str(" — ");
            text.push_str(&self.track.artist);
        }
        format!("{text} · {source}")
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Snapshot {
    #[default]
    Loading,
    Locked,
    Unavailable,
    Ready {
        sessions: Vec<Session>,
        current: Option<SessionId>,
    },
}

#[derive(Default)]
pub struct Selection {
    snapshot: Snapshot,
    pinned: Option<(SessionId, InstanceId)>,
}

impl Selection {
    pub fn update(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        // Keep only the pin while the desktop is locked. The first fresh
        // catalog will validate it or clear it if the session disappeared.
        if matches!(self.snapshot, Snapshot::Locked) {
            return;
        }
        if let Some((id, _)) = self.pinned
            && !self.sessions().iter().any(|s| s.id == id)
        {
            self.pinned = None;
        }
    }

    pub fn pin(&mut self, id: Option<SessionId>) {
        self.pinned = self
            .sessions()
            .iter()
            .find(|s| Some(s.id) == id)
            .map(|s| (s.id, s.instance));
    }

    pub fn pinned(&self) -> Option<SessionId> {
        self.pinned.map(|(id, _)| id)
    }

    /// Metadata continuity is enough for display. A replacement must be
    /// explicitly selected before it can receive a pinned session's commands.
    pub fn target(&self) -> Option<&Session> {
        self.selected().filter(|s| {
            self.pinned
                .is_none_or(|(_, instance)| instance == s.instance)
        })
    }

    pub fn locked(&self) -> bool {
        matches!(self.snapshot, Snapshot::Locked)
    }

    pub fn sessions(&self) -> &[Session] {
        match &self.snapshot {
            Snapshot::Ready { sessions, .. } => sessions,
            _ => &[],
        }
    }

    pub fn selected(&self) -> Option<&Session> {
        let Snapshot::Ready { sessions, current } = &self.snapshot else {
            return None;
        };
        let id = self.pinned().or(*current);
        sessions
            .iter()
            .find(|s| Some(s.id) == id)
            .or_else(|| sessions.iter().find(|s| s.playback == Playback::Playing))
            .or_else(|| sessions.first())
    }

    pub fn command(&self, control: Control) -> Option<Command> {
        let session = self.target()?;
        session
            .controls
            .as_ref()?
            .contains(&control)
            .then_some(Command {
                target: session.instance,
                control,
            })
    }

    pub fn caption(&self) -> String {
        match &self.snapshot {
            Snapshot::Locked => "Media suspended".into(),
            Snapshot::Loading => "Looking for media…".into(),
            Snapshot::Unavailable => "Windows media unavailable".into(),
            Snapshot::Ready { .. } => self.selected().map_or_else(
                || "No media sessions".into(),
                |session| {
                    if self.target().is_none() {
                        format!("Reselect · {}", session.label())
                    } else if self.pinned.is_some() {
                        format!("Pinned · {}", session.label())
                    } else {
                        session.label()
                    }
                },
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: u64, title: &str, playback: Playback) -> Session {
        Session {
            id: SessionId(id),
            instance: InstanceId(id),
            source: "Same browser".into(),
            track: Track {
                title: title.into(),
                artist: String::new(),
            },
            playback,
            timeline: None,
            controls: None,
        }
    }

    #[test]
    fn pin_survives_reordering_track_changes_and_pause_in_the_same_app() {
        let mut model = Selection::default();
        let a = || session(1, "First", Playback::Playing);
        model.update(Snapshot::Ready {
            sessions: vec![a(), session(2, "Second", Playback::Playing)],
            current: Some(SessionId(1)),
        });
        assert!(model.caption().contains("First"));
        model.pin(Some(SessionId(2)));
        assert!(model.caption().contains("Second"));
        model.update(Snapshot::Ready {
            sessions: vec![session(2, "Third", Playback::Paused), a()],
            current: Some(SessionId(1)),
        });
        assert_eq!(model.caption(), "Pinned · Paused · Third · Same browser");
        model.pin(None);
        assert!(model.caption().contains("First"));
    }

    #[test]
    fn locking_hides_metadata_and_revalidates_the_pin_on_return() {
        let mut player = session(1, "First", Playback::Playing);
        player.controls = Some(vec![Control::Pause]);
        let mut media = Selection::default();
        let ready = |s| Snapshot::Ready {
            sessions: vec![s],
            current: None,
        };
        media.update(ready(player.clone()));
        media.pin(Some(player.id));
        media.update(Snapshot::Locked);
        assert_eq!(media.caption(), "Media suspended");
        assert!(media.command(Control::Pause).is_none());
        player.playback = Playback::Paused;
        player.controls = Some(vec![Control::Play]);
        media.update(ready(player.clone()));
        assert_eq!(media.pinned(), Some(player.id));
        assert!(media.command(Control::Play).is_some());
        assert!(media.command(Control::Pause).is_none());
        media.update(Snapshot::Locked);
        media.update(ready(session(2, "Other", Playback::Playing)));
        assert!(media.pinned().is_none());
    }

    #[test]
    fn a_display_match_requires_an_explicit_pin_on_the_replacement() {
        let mut model = Selection::default();
        let first = session(1, "Same title", Playback::Playing);
        let mut replacement = first.clone();
        replacement.instance = InstanceId(3);
        let ready = |player| Snapshot::Ready {
            sessions: vec![player],
            current: None,
        };
        model.update(ready(first));
        model.pin(Some(SessionId(1)));
        model.update(ready(replacement));
        assert_eq!(model.pinned(), Some(SessionId(1)));
        assert!(model.caption().contains("Reselect"));
        assert!(model.target().is_none());
        model.pin(Some(SessionId(1)));
        assert_eq!(model.target().unwrap().instance, InstanceId(3));
    }

    #[test]
    fn the_menu_captures_its_own_target_and_requires_explicit_support() {
        let mut model = Selection::default();
        let mut a = session(1, "Track", Playback::Playing);
        let mut b = session(2, "Track", Playback::Playing);
        a.controls = Some(vec![Control::PlayPauseToggle]);
        b.controls = Some(vec![Control::Pause]);
        model.update(Snapshot::Ready {
            sessions: vec![a.clone(), b.clone()],
            current: Some(a.id),
        });
        assert!(model.command(Control::Pause).is_none());
        let follow = model.command(Control::PlayPauseToggle).unwrap();
        model.pin(Some(b.id));
        let pinned = model.command(Control::Pause).unwrap();
        assert!(model.command(Control::PlayPauseToggle).is_none());
        b.controls = None;
        model.update(Snapshot::Ready {
            sessions: vec![b, a],
            current: Some(SessionId(2)),
        });
        assert!(model.command(Control::Pause).is_none());
        assert_eq!(follow.target, InstanceId(1));
        assert_eq!(pinned.target, InstanceId(2));
    }

    #[test]
    fn every_action_follows_the_original_object_through_reordering() {
        let a = (InstanceId(1), "first");
        let b = (InstanceId(2), "second");
        for control in [
            Control::Play,
            Control::Pause,
            Control::PlayPauseToggle,
            Control::Stop,
            Control::Next,
            Control::Previous,
            Control::FastForward,
            Control::Rewind,
            Control::ChannelUp,
            Control::ChannelDown,
        ] {
            let request = Command {
                target: b.0,
                control,
            };
            for catalog in [[a, b], [b, a]] {
                let mut sent = Vec::new();
                assert!(request.dispatch(
                    catalog.into_iter(),
                    |_| Some(vec![control]),
                    |source, action| {
                        sent.push((source, action));
                        true
                    }
                ));
                assert_eq!(sent, [(b.1, control)]);
            }
        }
    }

    #[test]
    fn missing_or_replaced_target_never_receives_a_command() {
        let request = Command {
            target: InstanceId(1),
            control: Control::Play,
        };
        let replacement = (InstanceId(2), "identical metadata");
        assert!(!request.dispatch(
            [replacement].into_iter(),
            |_| panic!("no live target"),
            |_, _| panic!("wrong player")
        ));
    }

    #[test]
    fn revoked_support_and_read_errors_cannot_trigger_even_a_toggle() {
        let request = Command {
            target: InstanceId(1),
            control: Control::Pause,
        };
        for capabilities in [Some(vec![Control::PlayPauseToggle]), Some(vec![]), None] {
            let catalog = [(request.target, "pinned")];
            assert!(!request.dispatch(
                catalog.into_iter(),
                |_| capabilities,
                |_, _| panic!("unexpected send")
            ));
        }
    }

    #[test]
    fn refusal_is_final_even_when_another_player_can_play() {
        let request = Command {
            target: InstanceId(1),
            control: Control::Play,
        };
        let catalog = [(InstanceId(1), "busy"), (InstanceId(2), "available")];
        let mut calls = 0;
        assert!(!request.dispatch(
            catalog.into_iter(),
            |_| Some(vec![Control::Play]),
            |source, _| {
                calls += 1;
                assert_eq!(source, "busy");
                false
            }
        ));
        assert_eq!(calls, 1);
    }

    #[test]
    fn missing_sessions_and_denied_access_clear_old_metadata() {
        let mut model = Selection::default();
        model.update(Snapshot::Ready {
            sessions: vec![session(1, "Old", Playback::Paused)],
            current: None,
        });
        model.pin(Some(SessionId(1)));
        model.update(Snapshot::Ready {
            sessions: vec![session(2, "", Playback::Playing)],
            current: None,
        });
        assert_eq!(model.pinned(), None);
        assert_eq!(model.caption(), "Playing · Unknown track · Same browser");
        model.update(Snapshot::Ready {
            sessions: vec![],
            current: None,
        });
        assert_eq!(model.caption(), "No media sessions");
        model.update(Snapshot::Unavailable);
        assert!(model.selected().is_none());
        assert_eq!(model.caption(), "Windows media unavailable");
    }
}
