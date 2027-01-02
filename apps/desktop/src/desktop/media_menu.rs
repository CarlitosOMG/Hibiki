use super::popup::Popup;
use hibiki::media::{Command, Control, Selection, SessionId};
use windows::core::Result;
use winit::window::Window;

#[derive(Clone, Copy)]
pub(super) enum Choice {
    Lighting,
    Lyrics,
    Follow,
    Pin(SessionId),
    Refresh,
    Send(Command),
}

// Only direct, parameterless playback and navigation operations belong here.
const TRANSPORT: &[(Control, &str)] = &[
    (Control::Play, "&Play"),
    (Control::Pause, "P&ause"),
    (Control::PlayPauseToggle, "&Toggle play/pause"),
    (Control::Stop, "&Stop"),
    (Control::Previous, "Pre&vious"),
    (Control::Next, "&Next"),
    (Control::Rewind, "Re&wind"),
    (Control::FastForward, "Fast f&orward"),
    (Control::ChannelUp, "Channel &up"),
    (Control::ChannelDown, "Channel &down"),
];

fn label(text: &str) -> String {
    // Ampersands are accelerators in native menus, including in song titles.
    text.replace('&', "&&")
}

fn reported_controls(controls: Option<&[Control]>) -> String {
    let Some(controls) = controls else {
        return "Controls unavailable".into();
    };
    if controls.is_empty() {
        return "No controls enabled".into();
    }
    let labels: Vec<_> = controls
        .iter()
        .map(|control| match control {
            Control::Play => "Play",
            Control::Pause => "Pause",
            Control::PlayPauseToggle => "Toggle play/pause",
            Control::Stop => "Stop",
            Control::Previous => "Previous",
            Control::Next => "Next",
            Control::PlaybackPosition => "Seek",
            Control::Rewind => "Rewind",
            Control::FastForward => "Fast forward",
            Control::PlaybackRate => "Speed",
            Control::Shuffle => "Shuffle",
            Control::Repeat => "Repeat",
            Control::Record => "Record",
            Control::ChannelUp => "Channel up",
            Control::ChannelDown => "Channel down",
        })
        .collect();
    format!("Enabled in player: {}", labels.join(", "))
}

pub(super) fn choose(
    window: &Window,
    media: &Selection,
    at_cursor: bool,
) -> Result<Option<Choice>> {
    let mut menu = Popup::new()?;
    menu.item(
        "&Follow Windows",
        media.pinned().is_none(),
        Some(Choice::Follow),
    )?;
    for (index, session) in media.sessions().iter().enumerate() {
        let number = index + 1;
        let accelerator = if number <= 9 { "&" } else { "" };
        let caption = format!("{accelerator}{number}. {}", label(&session.label()));
        menu.item(
            &caption,
            media.pinned() == Some(session.id),
            Some(Choice::Pin(session.id)),
        )?;
        let summary = reported_controls(session.controls.as_deref());
        menu.item(&summary, false, None)?;
    }
    if media.sessions().is_empty() {
        menu.item(&label(&media.caption()), false, None)?;
    }
    menu.separator()?;
    if let Some(selected) = media.selected() {
        let caption = if media.target().is_some() {
            format!("Controls for: {}", selected.label())
        } else {
            "Reselect the session to enable controls".into()
        };
        menu.item(&label(&caption), false, None)?;
        for &(control, title) in TRANSPORT {
            menu.item(title, false, media.command(control).map(Choice::Send))?;
        }
        menu.separator()?;
    }
    menu.item("&Refresh sessions", false, Some(Choice::Refresh))?;
    menu.item("&Edge lighting…\tF7", false, Some(Choice::Lighting))?;
    menu.item("&Lyrics…\tF9", false, Some(Choice::Lyrics))?;
    menu.show(window, at_cursor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reported_controls_distinguish_missing_empty_and_partial_support() {
        assert_eq!(reported_controls(None), "Controls unavailable");
        assert_eq!(reported_controls(Some(&[])), "No controls enabled");
        assert_eq!(
            reported_controls(Some(&[Control::PlayPauseToggle, Control::Next])),
            "Enabled in player: Toggle play/pause, Next"
        );
    }

    #[test]
    fn ampersands_are_literal_in_menu_items() {
        assert_eq!(super::label("Rock & Roll"), "Rock && Roll");
    }
}
