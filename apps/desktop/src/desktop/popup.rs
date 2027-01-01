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

/// Own the popup and its command table throughout the modal Win32 call.
pub(super) struct Popup<T> {
    handle: HMENU,
    choices: Vec<T>,
}

impl<T> Drop for Popup<T> {
    fn drop(&mut self) {
        // SAFETY: The menu is owned by this popup and never attached to a bar.
        let _ = unsafe { DestroyMenu(self.handle) };
    }
}

impl<T: Copy> Popup<T> {
    pub fn new() -> Result<Self> {
        // SAFETY: CreatePopupMenu returns a fresh, unattached handle.
        let handle = unsafe { CreatePopupMenu()? };
        Ok(Self {
            handle,
            choices: Vec::new(),
        })
    }

    pub fn item(&mut self, caption: &str, checked: bool, choice: Option<T>) -> Result<()> {
        let (flags, id) = match choice {
            Some(choice) => {
                self.choices.push(choice);
                (
                    if checked { MF_CHECKED } else { MF_STRING },
                    self.choices.len(),
                )
            }
            None => (MF_GRAYED, 0),
        };
        // SAFETY: AppendMenuW copies the terminated label. All entries are
        // plain strings. Disabled information rows have no command ID.
        unsafe { AppendMenuW(self.handle, flags, id, &HSTRING::from(caption)) }
    }

    pub fn separator(&self) -> Result<()> {
        // SAFETY: The popup owns this handle. Separators take no label.
        unsafe { AppendMenuW(self.handle, MF_SEPARATOR, 0, PCWSTR::null()) }
    }

    pub fn show(self, window: &Window, at_cursor: bool) -> Result<Option<T>> {
        let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
            return Ok(None);
        };
        let mut point = POINT::default();
        // SAFETY: The window and popup outlive the synchronous call. The
        // returned command is a one-based index into the frozen choices.
        let command = unsafe {
            if at_cursor {
                GetCursorPos(&mut point)?;
            } else if let Ok(origin) = window.inner_position() {
                point.x = origin.x + 16;
                point.y = origin.y + 16;
            }
            TrackPopupMenuEx(
                self.handle,
                (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0,
                point.x,
                point.y,
                HWND(handle.hwnd.get() as *mut _),
                None,
            )
        }
        .0 as usize;
        Ok(command
            .checked_sub(1)
            .and_then(|index| self.choices.get(index))
            .copied())
    }
}
