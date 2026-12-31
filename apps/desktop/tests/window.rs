#![cfg(windows)]

use std::{
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, RECT},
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
        hwnd = unsafe { FindWindowExW(0, hwnd, std::ptr::null(), w!("Hibiki")) };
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

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn resize_minimize_restore_and_close() {
    let mut app = TestProcess(Command::new(env!("CARGO_BIN_EXE_hibiki")).spawn().unwrap());
    let pid = app.0.id();
    wait_for("window creation", || find_window(pid).is_some());
    let hwnd = find_window(pid).unwrap();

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
        assert_ne!(ShowWindowAsync(hwnd, SW_MINIMIZE), 0);
        wait_for("minimize", || IsIconic(hwnd) != 0);
        assert_ne!(ShowWindowAsync(hwnd, SW_RESTORE), 0);
        wait_for("restore", || {
            assert!(app.0.try_wait().unwrap().is_none(), "Unexpected child exit");
            IsIconic(hwnd) == 0 && dimensions(hwnd) == resized
        });
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
    }

    wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}
