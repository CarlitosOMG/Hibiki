//! Listen for desktop changes in the session owning the native window.
use std::{io, sync::Arc};

use super::{Monitor, Wake};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    },
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            PostMessageW, WM_CANCELMODE, WM_NCDESTROY, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK,
            WTS_SESSION_UNLOCK,
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

impl Monitor {
    pub fn watch_desktop(&self, window: &Window) -> io::Result<()> {
        let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
            return Err(io::Error::other("No Win32 window"));
        };
        let hwnd = handle.hwnd.get();
        let wake = Box::into_raw(Box::new(Arc::downgrade(&self.wake)));
        // SAFETY: Registration happens once on the HWND's owning thread.
        // WM_NCDESTROY owns the weak reference after successful installation.
        unsafe {
            if SetWindowSubclass(hwnd, Some(session_proc), 1, wake as usize) == 0 {
                drop(Box::from_raw(wake));
                return Err(io::Error::other("Cannot install session callback"));
            }
            if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) == 0 {
                let error = io::Error::last_os_error();
                if RemoveWindowSubclass(hwnd, Some(session_proc), 1) != 0 {
                    drop(Box::from_raw(wake));
                }
                return Err(error);
            }
        }
        Ok(())
    }
}

unsafe extern "system" fn session_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: Windows passes our original data on this window's UI thread.
    // The pointer is private to the subclass, not supplied in the message.
    unsafe {
        if msg == WM_WTSSESSION_CHANGE && matches!(wp as u32, WTS_SESSION_LOCK | WTS_SESSION_UNLOCK)
        {
            let locked = wp as u32 == WTS_SESSION_LOCK;
            let wake = &*(data as *const Wake);
            if let Some(signal) = wake.upgrade() {
                signal.session_changed(locked);
            }
            if locked {
                // Dismiss any frozen menu that predates the lock.
                PostMessageW(hwnd, WM_CANCELMODE, 0, 0);
            }
        } else if msg == WM_NCDESTROY {
            WTSUnRegisterSessionNotification(hwnd);
            RemoveWindowSubclass(hwnd, Some(session_proc), id);
            // Final notification on this HWND. Release the box exactly once.
            drop(Box::from_raw(data as *mut Wake));
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}
