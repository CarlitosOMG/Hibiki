#![cfg(windows)]

use std::{
    path::Path,
    process::{Child, Command},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::{
            BLACKNESS, ClientToScreen, GetDC, GetPixel, HDC, PatBlt, ReleaseDC, UpdateWindow,
            WHITENESS,
        },
        UI::Input::KeyboardAndMouse::{
            MAPVK_VK_TO_VSC, MOD_CONTROL, MOD_SHIFT, MapVirtualKeyW, RegisterHotKey,
            UnregisterHotKey, VK_ESCAPE, VK_F6, VK_F7, VK_F8, VK_F9, VK_LEFT, VK_RIGHT,
        },
        UI::WindowsAndMessaging::*,
    },
    w,
};

// The tests share one desktop and must not cover each other's test pixels.
static DESKTOP: Mutex<()> = Mutex::new(());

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

fn title(hwnd: HWND) -> String {
    let mut buffer = [0; 1024];
    // SAFETY: The buffer holds the requested number of UTF-16 code units.
    let count = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..count as usize])
}

fn find_window(pid: u32) -> Option<HWND> {
    let mut hwnd = 0;
    loop {
        // SAFETY: Null filters allow the media title to change during enumeration.
        hwnd = unsafe { FindWindowExW(0, hwnd, std::ptr::null(), std::ptr::null()) };
        if hwnd == 0 {
            return None;
        }
        let mut owner = 0;
        // SAFETY: The output pointer is writable for the duration of the call.
        let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
        // SAFETY: IsWindowVisible accepts a window handle and takes no pointers.
        if thread != 0
            && owner == pid
            && unsafe { IsWindowVisible(hwnd) } != 0
            && title(hwnd).starts_with("Hibiki — F8: click-through")
        {
            return Some(hwnd);
        }
    }
}

fn start_app() -> (TestProcess, HWND) {
    // The existing desktop checks must never move the user's saved player.
    launch(None)
}

fn launch(root: Option<&Path>) -> (TestProcess, HWND) {
    launch_with_lyrics(root, None)
}

fn launch_with_lyrics(root: Option<&Path>, path: Option<&Path>) -> (TestProcess, HWND) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hibiki"));
    if let Some(path) = path {
        command.arg("--lrc").arg(path);
    }
    command.env_remove("LOCALAPPDATA");
    if let Some(root) = root {
        command.env("LOCALAPPDATA", root);
    }
    let app = TestProcess(command.spawn().unwrap());
    wait_for("window creation", || find_window(app.0.id()).is_some());
    let hwnd = find_window(app.0.id()).unwrap();
    (app, hwnd)
}

fn bounds(hwnd: HWND) -> RECT {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: rect is writable and we read it only after a successful call.
    assert_ne!(unsafe { GetWindowRect(hwnd, &mut rect) }, 0);
    rect
}

fn dimensions(hwnd: HWND) -> (i32, i32) {
    let rect = bounds(hwnd);
    (rect.right - rect.left, rect.bottom - rect.top)
}

// Verify the native hit target and visible colors independently. Changing the
// test-owned backdrop must not require a redraw from Hibiki.
fn check_client(hwnd: HWND, pass_through: bool) {
    with_backdrop(
        hwnd,
        POINT { x: 80, y: 80 },
        pass_through,
        |paint, screen, point| {
            // SAFETY: The supplied DCs and sample point are live throughout this check.
            unsafe {
                for (brush, expected) in [(WHITENESS, 0xffffff), (BLACKNESS, 0)] {
                    assert_ne!(PatBlt(paint, 0, 0, 32, 32, brush), 0);
                    wait_for("transparent client area", || {
                        GetPixel(screen, point.x, point.y) == expected
                    });
                }
            }
        },
    );
}

fn with_backdrop(
    hwnd: HWND,
    mut point: POINT,
    pass_through: bool,
    verify: impl FnOnce(HDC, HDC, POINT),
) {
    // WindowFromPoint skips STATIC controls. Use a button as a real hit target.
    // SAFETY: point is writable. The built-in BUTTON class takes no creation
    // data. We own the popup and release both DCs on the creating thread.
    unsafe {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        assert_ne!(SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags), 0);
        assert_ne!(ClientToScreen(hwnd, &mut point), 0);
        let backdrop = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            w!("BUTTON"),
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
            SetWindowPos(backdrop, hwnd, 0, 0, 0, 0, SWP_SHOWWINDOW | flags),
            0
        );
        UpdateWindow(backdrop);
        let target = if pass_through { backdrop } else { hwnd };
        wait_for("mouse target", || WindowFromPoint(point) == target);
        let paint = GetDC(backdrop);
        let screen = GetDC(0);
        assert_ne!(paint, 0);
        assert_ne!(screen, 0);
        verify(paint, screen, point);
        ReleaseDC(0, screen);
        ReleaseDC(backdrop, paint);
        DestroyWindow(backdrop);
        assert_ne!(SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags), 0);
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn resize_minimize_restore_and_close() {
    let _desktop = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let (mut app, hwnd) = start_app();
    check_client(hwnd, false);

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
        check_client(hwnd, false);
        assert_ne!(ShowWindowAsync(hwnd, SW_MINIMIZE), 0);
        wait_for("minimize", || IsIconic(hwnd) != 0);
        assert_ne!(ShowWindowAsync(hwnd, SW_RESTORE), 0);
        wait_for("restore", || {
            assert!(app.0.try_wait().unwrap().is_none(), "Unexpected child exit");
            IsIconic(hwnd) == 0 && dimensions(hwnd) == resized
        });
        check_client(hwnd, false);
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
    }

    wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}

fn choose_edge(hwnd: HWND, key: char) {
    choose_popup(hwnd, VK_F7, key)
}

fn choose_popup(hwnd: HWND, shortcut: u16, key: char) {
    // SAFETY: Only query the child window's menu and post scalar keys to it.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        let opened = || {
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                ..std::mem::zeroed()
            };
            GetGUIThreadInfo(thread, &mut info) != 0 && info.hwndMenuOwner == hwnd
        };
        press(hwnd, shortcut);
        wait_for("popup menu", opened);
        assert_ne!(PostMessageW(hwnd, WM_CHAR, key as usize, 1), 0);
        wait_for("popup dismissal", || !opened());
    }
}

#[test]
#[ignore = "requires an interactive desktop without color transformations"]
fn edge_settings_change_color_and_extent_then_clear_the_client() {
    let _guard = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let (mut app, hwnd) = start_app();
    wait_for("lighting initialization", || {
        !title(hwnd).contains("Looking for media")
    });
    assert!(title(hwnd).contains("F7: edges"));
    choose_edge(hwnd, 'f');
    choose_edge(hwnd, '4');
    check_client(hwnd, false);
    with_backdrop(
        hwnd,
        POINT { x: 13, y: 92 },
        false,
        |paint, screen, point| {
            // SAFETY: Only sample the two points covered by the live test backdrop.
            unsafe {
                assert_ne!(PatBlt(paint, 0, 0, 32, 32, BLACKNESS), 0);
                let edge = || GetPixel(screen, point.x - 12, point.y);
                let inner = || GetPixel(screen, point.x, point.y);
                wait_for("wide frost glow", || {
                    let c = inner();
                    c != u32::MAX && c & 255 > 24 && (c >> 16) & 255 > 24
                });
                choose_edge(hwnd, 's');
                wait_for("sunset at the left edge", || {
                    (edge() & 255) > ((edge() >> 16) & 255) + 40
                });
                choose_edge(hwnd, '1');
                wait_for("narrow glow", || inner() == 0 && edge() & 255 > 40);
                if !title(hwnd).contains("Playing ·") {
                    wait_for("automatic preview release", || edge() == 0 && inner() == 0);
                    choose_edge(hwnd, 'p');
                    wait_for("replayed preview", || edge() & 255 > 40);
                }
                choose_edge(hwnd, 'e');
                wait_for("transparent edge after fade-out", || {
                    edge() == 0 && inner() == 0
                });
                assert_eq!(WindowFromPoint(point), hwnd);
            }
        },
    );
    // SAFETY: This is a scalar close message to the test process.
    assert_ne!(unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) }, 0);
    wait_for("clean close", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}

fn press(hwnd: HWND, key: u16) {
    // SAFETY: Post only to our child, using scalar Win32 key parameters.
    unsafe {
        let scan = MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC) as isize;
        assert_ne!(
            PostMessageW(hwnd, WM_KEYDOWN, key.into(), 1 | scan << 16),
            0
        );
        assert_ne!(
            PostMessageW(hwnd, WM_KEYUP, key.into(), 1 | scan << 16 | 3 << 30),
            0
        );
    }
}

#[test]
#[ignore = "requires an interactive desktop and a free Ctrl+Shift+F8"]
fn click_through_requires_recovery_and_releases_the_shortcut() {
    let _desktop = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let (mut app, hwnd) = start_app();

    const CHORD: u32 = MOD_CONTROL | MOD_SHIFT;
    // SAFETY: The null HWND registers on this thread. All messages target only
    // our child or its thread and carry scalar values, never borrowed pointers.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        let passive = || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
        let reserve = || RegisterHotKey(0, 42, CHORD, VK_F8.into());
        assert_ne!(reserve(), 0, "Free Ctrl+Shift+F8 before running this test");
        press(hwnd, VK_F8);
        wait_for("shortcut conflict", || {
            title(hwnd).starts_with("Hibiki — Click-through off: Ctrl+Shift+F8 unavailable")
        });
        assert!(!passive());
        assert_ne!(UnregisterHotKey(0, 42), 0);

        press(hwnd, VK_F8);
        wait_for("click-through", passive);
        assert_eq!(reserve(), 0, "The recovery shortcut must be registered");
        check_client(hwnd, true);
        press(hwnd, VK_ESCAPE);
        wait_for("local recovery", || !passive());
        check_client(hwnd, false);

        press(hwnd, VK_F8);
        wait_for("local toggle on", passive);
        press(hwnd, VK_F8);
        wait_for("local toggle off", || !passive());

        press(hwnd, VK_F8);
        wait_for("second activation", passive);
        assert_ne!(ShowWindowAsync(hwnd, SW_MINIMIZE), 0);
        wait_for("minimize", || IsIconic(hwnd) != 0);
        // Exercise the thread message path without injecting global keystrokes.
        let chord = (u32::from(VK_F8) << 16 | CHORD) as isize;
        assert_ne!(PostThreadMessageW(thread, WM_HOTKEY, 1, chord), 0);
        wait_for("background recovery", || IsIconic(hwnd) == 0 && !passive());
        assert_ne!(reserve(), 0);
        assert_ne!(UnregisterHotKey(0, 42), 0);
        check_client(hwnd, false);

        press(hwnd, VK_F8);
        wait_for("last activation", passive);
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
        wait_for("clean close", || app.0.try_wait().unwrap().is_some());
        assert!(app.0.wait().unwrap().success());
        assert_ne!(reserve(), 0);
        assert_ne!(UnregisterHotKey(0, 42), 0);
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn keyboard_opens_and_dismisses_the_media_menu() {
    let _desktop = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let (mut app, hwnd) = start_app();
    wait_for("media initialization", || {
        !title(hwnd).contains("Looking for media")
    });
    assert!(title(hwnd).contains("F6: media"));
    // SAFETY: Query only the child thread into a correctly sized local buffer.
    // All posted messages target the test window and contain scalar data.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        let menu_open = || {
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                ..std::mem::zeroed()
            };
            GetGUIThreadInfo(thread, &mut info) != 0 && info.hwndMenuOwner == hwnd
        };
        press(hwnd, VK_F6);
        wait_for("session menu", menu_open);
        assert_ne!(PostMessageW(hwnd, WM_CANCELMODE, 0, 0), 0);
        wait_for("menu dismissal", || !menu_open());

        // When Windows has published a session, exercise selection without
        // sending playback commands or relying on any specific track name.
        let caption = title(hwnd);
        if !caption.contains("No media sessions") && !caption.contains("Windows media unavailable")
        {
            assert_ne!(PostMessageW(hwnd, WM_RBUTTONDOWN, 0, 0), 0);
            assert_ne!(PostMessageW(hwnd, WM_RBUTTONUP, 0, 0), 0);
            wait_for("mouse menu", menu_open);
            assert_ne!(PostMessageW(hwnd, WM_CHAR, '1' as usize, 1), 0);
            wait_for("selection dismissal", || !menu_open());
            wait_for("pinned session", || title(hwnd).contains("| Pinned ·"));
            press(hwnd, VK_F6);
            wait_for("session menu", menu_open);
            assert_ne!(PostMessageW(hwnd, WM_CHAR, 'f' as usize, 1), 0);
            wait_for("automatic dismissal", || !menu_open());
            wait_for("automatic selection", || {
                !title(hwnd).contains("| Pinned ·")
            });
        }
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
    }
    wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}

#[test]
#[ignore = "requires an interactive Windows desktop, sends only synthetic notifications"]
fn desktop_notifications_suspend_and_refresh_the_media_catalog() {
    let _desktop = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let (mut app, hwnd) = start_app();
    let ready = || {
        let label = title(hwnd);
        !label.is_empty()
            && !label.contains("Looking for media")
            && !label.contains("Media suspended")
            && !label.contains("Windows media unavailable")
    };
    wait_for("initial media snapshot", ready);
    // SAFETY: Only the test child receives these scalar messages. Posting the
    // notification exercises its native handler without locking the machine.
    unsafe {
        for _ in 0..2 {
            assert_ne!(
                PostMessageW(hwnd, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as usize, 0),
                0
            );
            wait_for("suspended media", || {
                title(hwnd).ends_with("Media suspended")
            });
            assert_ne!(
                PostMessageW(hwnd, WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK as usize, 0),
                0
            );
            wait_for("fresh media snapshot", ready);
        }
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
    }
    wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn placement_survives_restart_and_recovers_on_display_change() {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromRect,
    };

    let _guard = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let root = std::env::temp_dir().join(format!("hibiki-placement-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let dir = root.join("Hibiki");
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("player-position.txt");
    std::fs::write(&path, "-90000 30000").unwrap();

    // SAFETY: All messages target only the test process. The monitor and
    // window queries use local writable structures of the documented size.
    unsafe {
        let work_area = |rect: RECT| {
            let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONULL);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            (monitor != 0 && GetMonitorInfoW(monitor, &mut info) != 0).then_some(info.rcWork)
        };
        let visible = |hwnd| {
            let rect = bounds(hwnd);
            work_area(rect).is_some_and(|work| {
                rect.left >= work.left
                    && rect.top >= work.top
                    && rect.right <= work.right
                    && rect.bottom <= work.bottom
            })
        };
        let (mut app, hwnd) = launch(Some(&root));
        wait_for("startup fallback", || visible(hwnd));
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        let start = bounds(hwnd);
        let work = work_area(start).unwrap();
        let (width, height) = dimensions(hwnd);
        let x = work.left + (work.right - work.left - width) / 2;
        let y = work.top + (work.bottom - work.top - height) / 2;
        assert_ne!(SetWindowPos(hwnd, 0, x, y, 0, 0, flags), 0);
        wait_for("position write", || {
            std::fs::read_to_string(&path).is_ok_and(|s| s.trim() == format!("{x} {y}"))
        });
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
        wait_for("position flush", || app.0.try_wait().unwrap().is_some());
        assert!(app.0.wait().unwrap().success());

        let (mut app, hwnd) = launch(Some(&root));
        wait_for("restored window", || {
            let pos = bounds(hwnd);
            (pos.left, pos.top) == (x, y)
        });
        assert_ne!(SetWindowPos(hwnd, 0, -25000, 25000, 0, 0, flags), 0);
        wait_for("simulated missing display", || !visible(hwnd));
        assert_ne!(PostMessageW(hwnd, WM_DISPLAYCHANGE, 32, 0), 0);
        wait_for("display change recovery", || visible(hwnd));
        let final_position = bounds(hwnd);
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
        wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
        assert!(app.0.wait().unwrap().success());
        let record = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            record.trim(),
            format!("{} {}", final_position.left, final_position.top)
        );
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn player_menu_stays_interactive_beside_the_native_drag_handle() {
    let _guard = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let (mut app, hwnd) = start_app();
    // SAFETY: All messages use the child's own HWND, scalar coordinates
    // and button state. No global pointer or keyboard events are injected.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
        let info = || {
            let mut gui: GUITHREADINFO = std::mem::zeroed();
            gui.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            assert_ne!(GetGUIThreadInfo(thread, &mut gui), 0);
            gui
        };
        let mut client: RECT = std::mem::zeroed();
        assert_ne!(GetClientRect(hwnd, &mut client), 0);
        // Default width is 800 logical pixels. The dots and grip are
        // respectively 200 pixels right and 186 pixels left of the center.
        let point = |dx| {
            let x = (400 + dx) * client.right / 800;
            let y = 66 * client.right / 800;
            ((y << 16) | x) as isize
        };
        let down = |pos| {
            assert_ne!(PostMessageW(hwnd, WM_MOUSEMOVE, 0, pos), 0);
            assert_ne!(PostMessageW(hwnd, WM_LBUTTONDOWN, 1, pos), 0);
        };
        let grip = point(-186);
        let sample = POINT {
            x: grip as i16 as i32,
            y: (grip >> 16) as i16 as i32,
        };
        with_backdrop(hwnd, sample, false, |paint, screen, spot| {
            for brush in [BLACKNESS, WHITENESS] {
                assert_ne!(PatBlt(paint, 0, 0, 32, 32, brush), 0);
                wait_for("opaque player grip", || {
                    let rgb = GetPixel(screen, spot.x, spot.y);
                    let green = (rgb >> 8) & 255;
                    green > 150 && green > (rgb & 255) + 40
                });
            }
        });
        let menu = point(200);
        down(menu);
        assert_ne!(PostMessageW(hwnd, WM_LBUTTONUP, 0, menu), 0);
        wait_for("player menu", || info().hwndMenuOwner == hwnd);
        assert_ne!(PostMessageW(hwnd, WM_CANCELMODE, 0, 0), 0);
        wait_for("dismiss player menu", || info().hwndMenuOwner == 0);
        let hit = |offset| {
            let position = point(offset);
            let mut screen = POINT {
                x: position as i16 as i32,
                y: (position >> 16) as i16 as i32,
            };
            assert_ne!(ClientToScreen(hwnd, &mut screen), 0);
            let packed = ((screen.y as u16 as u32) << 16) | screen.x as u16 as u32;
            SendMessageW(hwnd, WM_NCHITTEST, 0, packed as isize)
        };
        assert_eq!(hit(-186), HTCAPTION as isize);
        assert_eq!(hit(0), HTCAPTION as isize);
        for button in [68, 114, 160, 200] {
            assert_eq!(hit(button), HTCLIENT as isize);
        }
        assert_eq!(hit(-300), HTCLIENT as isize);
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
    }
    wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
    assert!(app.0.wait().unwrap().success());
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn local_lrc_adjustment_survives_reopening_and_leaves_source_intact() {
    let _guard = DESKTOP.lock().unwrap_or_else(|err| err.into_inner());
    let dir = std::env::temp_dir().join(format!("hibiki-lyrics-window-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("timing 日.lrc");
    let example = "[00:00.00]zero\n[00:05.12]five\n[00:15.00]fifteen";
    std::fs::write(&path, example).unwrap();

    for (initial, key, expected) in [("+0", VK_LEFT, "+50"), ("+50", VK_RIGHT, "+0")] {
        let (mut app, hwnd) = launch_with_lyrics(None, Some(&path));
        let badge = |value: &str| title(hwnd).contains(&format!("F9: {value} ms"));
        wait_for("load the local LRC", || badge(initial));
        press(hwnd, key);
        wait_for("adjust the current lyrics", || {
            badge(expected) && title(hwnd).contains("ms*")
        });
        choose_popup(hwnd, VK_F9, 's');
        wait_for("save the adjustment", || {
            badge(expected) && !title(hwnd).contains("ms*")
        });
        assert_eq!(std::fs::read_to_string(&path).unwrap(), example);
        // SAFETY: Post a scalar close message to the isolated child.
        assert_ne!(unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) }, 0);
        wait_for("clean exit", || app.0.try_wait().unwrap().is_some());
        assert!(app.0.wait().unwrap().success());
    }
    std::fs::remove_file(dir.join("timing 日.lrc.hibiki-offset")).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
