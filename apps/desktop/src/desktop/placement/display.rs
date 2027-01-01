use super::{super::player::Card, Position};
use hibiki::player::Hit;
use std::io;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, ScreenToClient,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetClientRect, GetWindowRect, HTCAPTION, HTCLIENT, IsIconic, IsZoomed, SWP_NOACTIVATE,
            SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos, WM_DISPLAYCHANGE, WM_EXITSIZEMOVE,
            WM_NCDESTROY, WM_NCHITTEST, WM_SETTINGCHANGE,
        },
    },
};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

fn handle(window: &Window) -> io::Result<HWND> {
    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
        return Err(io::Error::other("No Win32 window"));
    };
    Ok(handle.hwnd.get())
}

pub(super) fn install(window: &Window, saved: Option<Position>) -> io::Result<()> {
    let hwnd = handle(window)?;
    // SAFETY: The hidden window belongs to this UI thread. The subclass
    // stores no Rust pointer and remains installed until WM_NCDESTROY.
    unsafe {
        if SetWindowSubclass(hwnd, Some(display_proc), 1, 0) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    fit(hwnd, saved);
    Ok(())
}

pub(super) fn recover(window: &Window) {
    if let Ok(hwnd) = handle(window) {
        fit(hwnd, None);
    }
}

fn drag_surface(hwnd: HWND, lp: LPARAM) -> bool {
    // WM_NCHITTEST packs two signed screen coordinates, including left and
    // upper displays. Convert to physical client pixels before hit testing.
    let mut point = POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    };
    // SAFETY: This callback runs on the window thread. Both out parameters
    // are writable and the UI thread uses per-monitor DPI awareness.
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if ScreenToClient(hwnd, &mut point) == 0 || GetClientRect(hwnd, &mut rect) == 0 {
            return false;
        }
        let size = PhysicalSize::new(rect.right as u32, rect.bottom as u32);
        let scale = f64::from(GetDpiForWindow(hwnd)) / 96.0;
        Card::layout(size, scale)
            .and_then(|card| card.hit(PhysicalPosition::new(point.x as f64, point.y as f64)))
            == Some(Hit::Drag)
    }
}

unsafe extern "system" fn display_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Windows invokes the subclass on the HWND's owning thread.
    // Forward the original parameters, including borrowed message data, once.
    unsafe {
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(display_proc), id);
        }
        let result = DefSubclassProc(hwnd, msg, wp, lp);
        // Preserve the native resize frame, caption buttons and click-through.
        // Windows owns capture, snap, cancellation and cross-monitor dragging.
        if msg == WM_NCHITTEST && result == HTCLIENT as isize && drag_surface(hwnd, lp) {
            return HTCAPTION as isize;
        }
        if matches!(msg, WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_EXITSIZEMOVE) {
            fit(hwnd, None);
        }
        result
    }
}

// Fit to a single work area. The union of two displays may contain gaps.
fn constrain(rect: RECT, work: RECT) -> RECT {
    let width = rect
        .right
        .saturating_sub(rect.left)
        .min(work.right - work.left);
    let height = rect
        .bottom
        .saturating_sub(rect.top)
        .min(work.bottom - work.top);
    let left = rect.left.clamp(work.left, work.right - width);
    let top = rect.top.clamp(work.top, work.bottom - height);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn fit(hwnd: HWND, saved: Option<Position>) {
    // SAFETY: The caller supplies the application HWND on its owner thread.
    // Read only initialized output on success. SetWindowPos borrows no data.
    unsafe {
        let mut current: RECT = std::mem::zeroed();
        if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 || GetWindowRect(hwnd, &mut current) == 0 {
            return;
        }
        let mut wanted = current;
        if let Some(point) = saved {
            let width = current.right - current.left;
            let height = current.bottom - current.top;
            if let (Some(right), Some(bottom)) =
                (point.x.checked_add(width), point.y.checked_add(height))
            {
                wanted = RECT {
                    left: point.x,
                    top: point.y,
                    right,
                    bottom,
                };
            }
        }
        let monitor = MonitorFromRect(&wanted, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if monitor == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let work = info.rcWork;
        if work.right <= work.left || work.bottom <= work.top {
            return;
        }
        let next = constrain(wanted, work);
        if (next.left, next.top, next.right, next.bottom)
            != (current.left, current.top, current.right, current.bottom)
        {
            SetWindowPos(
                hwnd,
                0,
                next.left,
                next.top,
                next.right - next.left,
                next.bottom - next.top,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_negative_desktops_and_recover_after_unplug() {
        let window = RECT {
            left: -1600,
            top: 300,
            right: -800,
            bottom: 800,
        };
        let left = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let primary = RECT {
            left: 0,
            top: 40,
            right: 1366,
            bottom: 768,
        };
        let kept = constrain(window, left);
        assert_eq!((kept.left, kept.top), (-1600, 300));
        let recovered = constrain(window, primary);
        assert_eq!(
            (
                recovered.left,
                recovered.top,
                recovered.right,
                recovered.bottom
            ),
            (0, 268, 800, 768)
        );
    }

    #[test]
    fn smaller_work_area_keeps_both_the_frame_and_taskbar_accessible() {
        let window = RECT {
            left: 2400,
            top: 1500,
            right: 4000,
            bottom: 2600,
        };
        let work = RECT {
            left: 10,
            top: -720,
            right: 1290,
            bottom: -40,
        };
        let fit = constrain(window, work);
        assert_eq!(
            (fit.left, fit.top, fit.right, fit.bottom),
            (10, -720, 1290, -40)
        );
    }
}
