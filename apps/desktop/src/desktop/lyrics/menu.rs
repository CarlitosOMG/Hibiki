use super::{Action, Local};
use crate::desktop::popup::Popup;
use std::{ffi::OsString, mem, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::core::Result;
use windows_sys::{
    Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    },
    w,
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub(super) fn show(window: &Window, local: &Local) -> Result<Option<Action>> {
    let mut menu = Popup::new()?;
    if local.pending.is_some() {
        menu.item("Lyrics file operation in progress", false, None)?;
    } else {
        menu.item("&Open local LRC…", false, Some(Action::Open))?;
        if let Some(status) = local.notice {
            menu.item(status, false, None)?;
        }
        if local.hidden {
            menu.item(
                "Hidden · Return to the original track or open a file",
                false,
                None,
            )?;
        }
        if let Some(doc) = &local.document {
            menu.separator()?;
            let name = doc.path.file_name().unwrap_or_default().to_string_lossy();
            let name: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
            menu.item(&name.replace('&', "&&"), false, None)?;
            menu.item(
                &format!(
                    "LRC {:+} ms   ·   Adjustment {:+} ms",
                    doc.lyrics.offset_ms, doc.adjustment
                ),
                false,
                None,
            )?;
            for (label, delta) in [
                ("&Earlier 50 ms\tLeft", 50),
                ("&Later 50 ms\tRight", -50),
                ("Earlier 500 ms", 500),
                ("Later 500 ms", -500),
            ] {
                menu.item(label, false, Some(Action::Shift(delta)))?;
            }
            menu.item("&Reset adjustment", false, Some(Action::Reset))?;
            menu.item("&Save adjustment", false, Some(Action::Save))?;
        }
        if local.document.is_some() || local.notice.is_some() {
            menu.separator()?;
            menu.item("&Close lyrics", false, Some(Action::Close))?;
        }
    }
    menu.show(window, false)
}

pub(super) fn pick(window: &Window) -> std::io::Result<Option<PathBuf>> {
    let Ok(RawWindowHandle::Win32(owner)) = window.window_handle().map(|h| h.as_raw()) else {
        return Err(std::io::Error::other("No Win32 owner"));
    };
    let mut path = vec![0u16; 32_768];
    // SAFETY: The owner and writable UTF-16 buffer outlive the modal call.
    // All optional fields start null, and the filter ends in two terminators.
    unsafe {
        let mut dialog: OPENFILENAMEW = mem::zeroed();
        dialog.lStructSize = mem::size_of::<OPENFILENAMEW>() as u32;
        dialog.hwndOwner = owner.hwnd.get();
        dialog.lpstrFile = path.as_mut_ptr();
        dialog.nMaxFile = path.len() as u32;
        dialog.lpstrFilter = w!("Timed lyrics (*.lrc)\0*.lrc\0");
        dialog.lpstrTitle = w!("Open local lyrics");
        dialog.Flags = OFN_DONTADDTORECENT
            | OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_FILEMUSTEXIST;
        if GetOpenFileNameW(&mut dialog) == 0 {
            return match CommDlgExtendedError() {
                0 => Ok(None),
                code => Err(std::io::Error::other(format!("File picker error {code}"))),
            };
        }
    }
    let len = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    Ok(Some(OsString::from_wide(&path[..len]).into()))
}
