//! The player binds controls to the provider instance visible at pointer down.
use crate::media::{Command, Control, Playback, Selection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Drag,
    Previous,
    Playback,
    Next,
    Menu,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Player {
    pub title: String,
    pub subtitle: String,
    pub playing: bool,
    previous: Option<Command>,
    playback: Option<Command>,
    next: Option<Command>,
}

impl Player {
    pub fn from_selection(media: &Selection, failed: bool) -> Self {
        let mut player = Self {
            title: "Hibiki".into(),
            ..Self::default()
        };
        if let Some(session) = media.selected() {
            if !session.track.title.is_empty() {
                player.title.clone_from(&session.track.title);
            } else if !session.source.is_empty() {
                player.title.clone_from(&session.source);
            }
            let artist = if session.track.artist.is_empty() {
                &session.source
            } else {
                &session.track.artist
            };
            player.subtitle = session.playback.label().into();
            if !artist.is_empty() {
                player.subtitle.push_str("  ·  ");
                player.subtitle.push_str(artist);
            }
            if media.target().is_none() {
                player.subtitle = "Reselect this session with F6".into();
            }
            player.playing = session.playback == Playback::Playing;
            let control = if player.playing {
                Control::Pause
            } else {
                Control::Play
            };
            player.playback = media
                .command(control)
                .or_else(|| media.command(Control::PlayPauseToggle));
            player.previous = media.command(Control::Previous);
            player.next = media.command(Control::Next);
        } else {
            player.subtitle = media.caption();
        }
        if failed && media.selected().is_some() {
            player.subtitle = "Command failed  ·  Check controls with F6".into();
        }
        player
    }

    pub fn command(&self, hit: Hit) -> Option<Command> {
        match hit {
            Hit::Previous => self.previous,
            Hit::Playback => self.playback,
            Hit::Next => self.next,
            Hit::Drag | Hit::Menu => None,
        }
    }
}

#[derive(Default)]
pub struct Pointer {
    pub hover: Option<Hit>,
    pressed: Option<(Hit, Option<Command>, bool)>,
}

impl Pointer {
    pub fn cancel(&mut self) {
        self.pressed = None;
    }

    pub fn press(&mut self, player: &Player) {
        self.pressed = self
            .hover
            .filter(|hit| *hit != Hit::Drag)
            .map(|hit| (hit, player.command(hit), player.playing));
    }

    pub fn release(&mut self, player: &Player) -> Option<Hit> {
        let (hit, captured, was_playing) = self.pressed.take()?;
        (Some(hit) == self.hover
            && captured == player.command(hit)
            && (hit != Hit::Playback || was_playing == player.playing))
            .then_some(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::{InstanceId, Session, SessionId, Snapshot, Track};

    #[test]
    fn transport_uses_the_pinned_instance_and_only_its_live_controls() {
        let mut media = Selection::default();
        let session = |id, playback, controls| Session {
            id: SessionId(id),
            instance: InstanceId(id),
            source: "Test".into(),
            track: Track {
                title: format!("Session {id}"),
                artist: "Artist".into(),
            },
            playback,
            timeline: None,
            controls: Some(controls),
        };
        let catalog = |current| Snapshot::Ready {
            sessions: vec![
                session(2, Playback::Playing, vec![Control::Pause, Control::Next]),
                session(1, Playback::Paused, vec![Control::PlayPauseToggle]),
            ],
            current: Some(SessionId(current)),
        };
        media.update(catalog(2));
        let live = Player::from_selection(&media, false);
        assert_eq!(live.command(Hit::Playback).unwrap().control, Control::Pause);
        assert!(live.command(Hit::Next).is_some());
        media.pin(Some(SessionId(1)));
        let pinned = Player::from_selection(&media, false);
        assert_eq!(pinned.title, "Session 1");
        assert_eq!(
            pinned.command(Hit::Playback),
            Some(Command {
                target: InstanceId(1),
                control: Control::PlayPauseToggle
            })
        );
        assert!(pinned.command(Hit::Next).is_none());
        let mut pointer = Pointer {
            hover: Some(Hit::Playback),
            ..Default::default()
        };
        pointer.press(&live);
        assert_eq!(pointer.release(&pinned), None);
        pointer.press(&pinned);
        assert_eq!(pointer.release(&pinned), Some(Hit::Playback));
        pointer.press(&pinned);
        pointer.hover = Some(Hit::Previous);
        assert_eq!(pointer.release(&pinned), None);
        pointer.hover = Some(Hit::Drag);
        pointer.press(&live);
        assert_eq!(pointer.release(&live), None);
        pointer.hover = Some(Hit::Playback);
        pointer.press(&pinned);
        let mut resumed = pinned.clone();
        resumed.playing = true;
        assert_eq!(pointer.release(&resumed), None);
        let mut replacement = session(1, Playback::Playing, vec![Control::Pause]);
        replacement.instance = InstanceId(3);
        media.update(Snapshot::Ready {
            sessions: vec![replacement],
            current: None,
        });
        assert!(
            Player::from_selection(&media, false)
                .command(Hit::Playback)
                .is_none()
        );
        media.update(Snapshot::Locked);
        let locked = Player::from_selection(&media, false);
        assert_eq!(locked.title, "Hibiki");
        assert!(locked.command(Hit::Playback).is_none());
    }
}
