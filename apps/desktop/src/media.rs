//! Owned presentation data. Windows handles stay with the media worker.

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
    fn label(self) -> &'static str {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub instance: InstanceId,
    pub source: String,
    pub track: Track,
    pub playback: Playback,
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

    pub fn caption(&self) -> String {
        match &self.snapshot {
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
