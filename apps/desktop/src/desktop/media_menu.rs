use hibiki::media::{Command, Control, Selection, SessionId};
use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_CHECKED, MF_GRAYED,
            MF_SEPARATOR, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
            TrackPopupMenuEx,
        },
    },
    core::{HSTRING, PCWSTR, Result},
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub(super) enum Choice {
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

struct Menu(HMENU);

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: This is an owned popup, never attached to a menu bar.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn label(text: &str) -> HSTRING {
    // Ampersands are accelerators in native menus, including in song titles.
    HSTRING::from(text.replace('&', "&&"))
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
    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
        return Ok(None);
    };
    // SAFETY: The window outlives this synchronous menu. AppendMenuW copies
    // the NUL-terminated labels, and no item uses owner-drawn data.
    unsafe {
        let menu = Menu(CreatePopupMenu()?);
        let mut point = POINT::default();
        if at_cursor {
            GetCursorPos(&mut point)?;
        } else if let Ok(origin) = window.inner_position() {
            point.x = origin.x + 16;
            point.y = origin.y + 16;
        }
        let mut choices = vec![Choice::Follow];
        let checked = |id| {
            if id == media.pinned() {
                MF_CHECKED
            } else {
                MF_STRING
            }
        };
        AppendMenuW(menu.0, checked(None), 1, &HSTRING::from("&Follow Windows"))?;
        for (index, session) in media.sessions().iter().enumerate() {
            choices.push(Choice::Pin(session.id));
            let number = index + 1;
            let accelerator = if number <= 9 { "&" } else { "" };
            let caption = HSTRING::from(format!(
                "{accelerator}{number}. {}",
                label(&session.label())
            ));
            AppendMenuW(menu.0, checked(Some(session.id)), choices.len(), &caption)?;
            let summary = reported_controls(session.controls.as_deref());
            AppendMenuW(menu.0, MF_GRAYED, 0, &HSTRING::from(summary))?;
        }
        if media.sessions().is_empty() {
            AppendMenuW(menu.0, MF_GRAYED, 0, &label(&media.caption()))?;
        }
        AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null())?;
        if let Some(selected) = media.selected() {
            let caption = if media.target().is_some() {
                format!("Controls for: {}", selected.label())
            } else {
                "Reselect the session to enable controls".into()
            };
            AppendMenuW(menu.0, MF_GRAYED, 0, &label(&caption))?;
            for &(control, title) in TRANSPORT {
                let (flags, id) = match media.command(control) {
                    Some(command) => {
                        choices.push(Choice::Send(command));
                        (MF_STRING, choices.len())
                    }
                    None => (MF_GRAYED, 0),
                };
                AppendMenuW(menu.0, flags, id, &HSTRING::from(title))?;
            }
            AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null())?;
        }
        choices.push(Choice::Refresh);
        AppendMenuW(
            menu.0,
            MF_STRING,
            choices.len(),
            &HSTRING::from("&Refresh sessions"),
        )?;
        let command = TrackPopupMenuEx(
            menu.0,
            (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0,
            point.x,
            point.y,
            HWND(handle.hwnd.get() as *mut _),
            None,
        )
        .0 as usize;
        Ok(command
            .checked_sub(1)
            .and_then(|i| choices.into_iter().nth(i)))
    }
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
        assert_eq!(
            super::label("Rock & Roll").to_string_lossy(),
            "Rock && Roll"
        );
    }
}
