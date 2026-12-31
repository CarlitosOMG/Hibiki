#![cfg(windows)]

use std::{
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::{
            BLACKNESS, ClientToScreen, GetDC, GetPixel, PatBlt, ReleaseDC, UpdateWindow, WHITENESS,
        },
        UI::WindowsAndMessaging::*,
    },
    w,
};

struct TestProcess(Child);

impl Drop for TestProcess {
    fn drop(&mut self) {
        // A failed assertion must not leave the test window running.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(description: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "Timed out waiting for {description}"
        );
        thread::sleep(Duration::from_millis(25));
    }
}

fn find_window(pid: u32) -> Option<HWND> {
    let mut hwnd = 0;
    loop {
        // SAFETY: The title is null-terminated. The OS validates the previous handle.
        hwnd =
            unsafe { FindWindowExW(0, hwnd, std::ptr::null(), w!("Hibiki — F8: click-through")) };
        if hwnd == 0 {
            return None;
        }
        let mut owner = 0;
        // SAFETY: The output pointer is writable for the duration of the call.
        let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
        // SAFETY: IsWindowVisible accepts a window handle and takes no pointers.
        if thread != 0 && owner == pid && unsafe { IsWindowVisible(hwnd) } != 0 {
            return Some(hwnd);
        }
    }
}

fn dimensions(hwnd: HWND) -> (i32, i32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: rect is writable and we read it only after a successful call.
    assert_ne!(unsafe { GetWindowRect(hwnd, &mut rect) }, 0);
    (rect.right - rect.left, rect.bottom - rect.top)
}

// Change a small test-owned backdrop without invalidating Hibiki. An opaque
// swap chain (including a black one) cannot pass both color checks.
fn check_transparency(hwnd: HWND) {
    let mut point = POINT { x: 80, y: 80 };
    // SAFETY: point is writable. The built-in STATIC class takes no creation
    // data. We own the popup and release both DCs on the creating thread.
    unsafe {
        assert_ne!(ClientToScreen(hwnd, &mut point), 0);
        let backdrop = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            std::ptr::null(),
            WS_POPUP,
            point.x - 16,
            point.y - 16,
            32,
            32,
            0,
            0,
            0,
            std::ptr::null(),
        );
        assert_ne!(backdrop, 0);
        assert_ne!(
            SetWindowPos(
                backdrop,
                hwnd,
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE
            ),
            0
        );
        UpdateWindow(backdrop);
        let paint = GetDC(backdrop);
        let screen = GetDC(0);
        assert_ne!(paint, 0);
        assert_ne!(screen, 0);
        for (brush, expected) in [(WHITENESS, 0xffffff), (BLACKNESS, 0)] {
            assert_ne!(PatBlt(paint, 0, 0, 32, 32, brush), 0);
            wait_for("transparent client area", || {
                GetPixel(screen, point.x, point.y) == expected
            });
        }
        ReleaseDC(0, screen);
        ReleaseDC(backdrop, paint);
        DestroyWindow(backdrop);
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn resize_minimize_restore_and_close() {
    let mut app = TestProcess(Command::new(env!("CARGO_BIN_EXE_hibiki")).spawn().unwrap());
    let pid = app.0.id();
    wait_for("window creation", || find_window(pid).is_some());
    let hwnd = find_window(pid).unwrap();
    check_transparency(hwnd);

    // SAFETY: The handle belongs to the test child. These calls pass only
    // scalar arguments, and Windows rejects invalidated window handles.
    unsafe {
        assert_ne!(GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME, 0);
        // Startup and DPI transitions can also change the bounds. Wait for
        // our specific resize before minimizing, not just any size change.
        let resized = if dimensions(hwnd) == (640, 360) {
            (720, 405)
        } else {
            (640, 360)
        };
        assert_ne!(
            SetWindowPos(
                hwnd,
                0,
                0,
                0,
                resized.0,
                resized.1,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS
            ),
            0
        );
        wait_for("resize", || dimensions(hwnd) == resized);
        check_transparency(hwnd);
        assert_ne!(ShowWindowAsync(hwnd, SW_MINIMIZE), 0);
        wait_for("minimize", || IsIconic(hwnd) != 0);
        assert_ne!(ShowWindowAsync(hwnd, SW_RESTORE), 0);
        wait_for("restore", || {
            assert!(app.0.try_wait().unwrap().is_none(), "Unexpected child exit");
            IsIconic(hwnd) == 0 && dimensions(hwnd) == resized
        });
        check_transparency(hwnd);
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
    }

    wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}
