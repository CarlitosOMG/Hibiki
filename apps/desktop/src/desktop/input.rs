use std::{cell::Cell, io, rc::Rc};

use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{
        MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F8,
    },
    WindowsAndMessaging::{MSG, WM_HOTKEY},
};
use winit::{
    event::{ElementState, WindowEvent},
    event_loop::EventLoopBuilder,
    keyboard::{Key, ModifiersState, NamedKey},
    platform::windows::EventLoopBuilderExtWindows,
    window::Window,
};

pub(super) const TITLE: &str = "Hibiki — F8: click-through";
const PASSIVE_TITLE: &str = "Hibiki — Click-through on | Ctrl+Shift+F8: restore";
const HOTKEY_ID: i32 = 1;

#[derive(Default)]
pub(super) struct ClickThrough {
    active: bool,
    conflict: bool,
    modifiers: ModifiersState,
    restore_requested: Rc<Cell<bool>>,
}

#[derive(Debug, PartialEq)]
enum Action {
    Enable,
    Restore,
}

impl ClickThrough {
    pub(super) fn interactive(&self) -> bool {
        !self.active
    }

    pub(super) fn title(&self) -> &'static str {
        if self.active {
            PASSIVE_TITLE
        } else if self.conflict {
            "Hibiki — Click-through off: Ctrl+Shift+F8 unavailable"
        } else {
            TITLE
        }
    }

    pub(super) fn install(&self, builder: &mut EventLoopBuilder<()>) {
        let pending = self.restore_requested.clone();
        builder.with_msg_hook(move |raw| {
            // SAFETY: winit lends a valid MSG only for this callback. Copy no
            // pointers out of it and defer window mutations to the app handler.
            let msg = unsafe { &*raw.cast::<MSG>() };
            if msg.message == WM_HOTKEY && msg.hwnd == 0 && msg.wParam == HOTKEY_ID as usize {
                pending.set(true);
                return true;
            }
            false
        });
    }

    fn shortcut(active: bool, key: &Key, modifiers: ModifiersState) -> Option<Action> {
        if !modifiers.is_empty() {
            return None;
        }
        match key {
            Key::Named(NamedKey::F8) if !active => Some(Action::Enable),
            Key::Named(NamedKey::F8 | NamedKey::Escape) if active => Some(Action::Restore),
            _ => None,
        }
    }

    pub(super) fn handle_event(&mut self, window: &Window, event: &WindowEvent) {
        match event {
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed && !event.repeat => {
                match Self::shortcut(self.active, &event.logical_key, self.modifiers) {
                    Some(Action::Enable) => self.enable(window),
                    Some(Action::Restore) => self.restore(window),
                    None => {}
                }
            }
            _ => {}
        }
    }

    pub(super) fn restore_if_requested(&mut self, window: &Window) {
        if self.restore_requested.replace(false) {
            self.restore(window);
        }
    }

    fn enable(&mut self, window: &Window) {
        // SAFETY: A null HWND binds the hotkey to this event-loop thread.
        // The Rc keeps the owner on this thread through unregistration.
        let registered = unsafe {
            RegisterHotKey(
                0,
                HOTKEY_ID,
                MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                VK_F8.into(),
            )
        };
        if registered == 0 {
            eprintln!(
                "Cannot reserve Ctrl+Shift+F8: {}",
                io::Error::last_os_error()
            );
            self.conflict = true;
            return;
        }

        self.conflict = false;
        self.active = true;
        if let Err(error) = window.set_cursor_hittest(false) {
            self.unregister();
            eprintln!("Cannot enable click-through: {error}");
        }
    }

    fn restore(&mut self, window: &Window) {
        if !self.active {
            return;
        }
        // winit defers Windows style changes while the window is minimized.
        if window.is_minimized() == Some(true) {
            window.set_minimized(false);
        }
        if let Err(error) = window.set_cursor_hittest(true) {
            eprintln!("Cannot restore mouse input: {error}");
            return;
        }
        self.unregister();
        window.focus_window();
    }

    fn unregister(&mut self) {
        self.restore_requested.set(false);
        if self.active {
            // SAFETY: This thread registered this ID with a null HWND.
            if unsafe { UnregisterHotKey(0, HOTKEY_ID) } == 0 {
                eprintln!(
                    "Cannot release Ctrl+Shift+F8: {}",
                    io::Error::last_os_error()
                );
            }
            self.active = false;
        }
    }
}

impl Drop for ClickThrough {
    fn drop(&mut self) {
        self.unregister();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_only_restores_and_f8_toggles() {
        let press =
            |active, key| ClickThrough::shortcut(active, &Key::Named(key), ModifiersState::empty());
        assert_eq!(press(false, NamedKey::Escape), None);
        assert_eq!(press(false, NamedKey::F8), Some(Action::Enable));
        assert_eq!(press(true, NamedKey::Escape), Some(Action::Restore));
        assert_eq!(press(true, NamedKey::F8), Some(Action::Restore));
    }

    #[test]
    fn recovery_chord_cannot_activate_click_through() {
        let key = Key::Named(NamedKey::F8);
        let global = ModifiersState::CONTROL | ModifiersState::SHIFT;
        assert_eq!(ClickThrough::shortcut(false, &key, global), None);
    }
}
