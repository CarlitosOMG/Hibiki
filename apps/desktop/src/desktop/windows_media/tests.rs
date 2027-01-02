use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use super::*;
use hibiki::media::Selection;
use windows::Media::{
    SystemMediaTransportControlsButton as Button,
    SystemMediaTransportControlsButtonPressedEventArgs as Pressed,
};
use windows::{
    Media::{MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls as Controls},
    Win32::{
        Foundation::HWND,
        System::WinRT::ISystemMediaTransportControlsInterop,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
    },
    core::{factory, w},
};

#[test]
fn normalizes_provider_strings_for_native_window_text() {
    assert_eq!(text(Ok(HSTRING::from("  曲\0\tA\nB  "))), "曲 A B");
    assert_eq!(text(Ok(HSTRING::from("x".repeat(200)))).len(), 128);
}

#[test]
fn duplicated_metadata_never_shares_a_session_id() {
    let session = |id| Session {
        id: SessionId(id),
        instance: InstanceId(id),
        source: "Browser".into(),
        track: Track {
            title: "Track".into(),
            artist: String::new(),
        },
        playback: Playback::Paused,
        timeline: None,
        controls: None,
    };
    let first = session(1);
    let old = &first;
    assert_eq!(
        unique_match(&session(2), &[session(2)], [old].into_iter()),
        Some(first.id)
    );
    assert_eq!(
        unique_match(&session(2), &[session(2), session(3)], [old].into_iter()),
        None
    );
    assert_eq!(
        unique_match(&session(2), &[session(2)], [old, old].into_iter()),
        None
    );
}

#[test]
fn media_wakes_coalesce_without_dropping_or_replacing_a_pending_command() {
    let (tx, rx) = sync_channel(1);
    let owner = Arc::new(Signal::new(tx));
    notify(&Arc::downgrade(&owner));
    let request = Command {
        target: InstanceId(7),
        control: Control::Next,
    };
    assert!(owner.submit(request));
    assert!(!owner.submit(Command {
        target: InstanceId(8),
        ..request
    }));
    rx.try_recv().unwrap();
    assert_eq!(owner.inbox.lock().unwrap().pending.take(), Some(request));
    assert!(rx.try_recv().is_err());
}

#[test]
fn unlock_forces_a_full_read_even_when_both_notifications_coalesce() {
    let (tx, rx) = sync_channel(1);
    let signal = Signal::new(tx);
    let command = Command {
        target: InstanceId(9),
        control: Control::Pause,
    };
    assert!(signal.submit(command));
    signal.session_changed(true);
    assert!(!signal.submit(command));
    signal.session_changed(false);
    assert!(signal.refresh.load(Ordering::Acquire));
    assert!(signal.inbox.lock().unwrap().pending.is_none());
    assert_eq!(signal.inbox.lock().unwrap().revision, 2);
    rx.try_recv().unwrap();
    assert!(rx.try_recv().is_err());
}

struct Publisher(HWND);

impl Drop for Publisher {
    fn drop(&mut self) {
        // SAFETY: This private test window is destroyed on its creating thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

impl Publisher {
    fn open() -> Result<Self> {
        // SAFETY: STATIC is a built-in window class with no creation data.
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Hibiki session fixture"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
            .map(Self)
        }
    }

    fn controls(&self) -> Result<Controls> {
        let interop = factory::<Controls, ISystemMediaTransportControlsInterop>()?;
        // SAFETY: This thread owns a live top-level HWND for the fixture lifetime.
        unsafe { interop.GetForWindow(self.0) }
    }
}

fn change(controls: &Controls, title: &str, status: MediaPlaybackStatus) -> Result<()> {
    let display = controls.DisplayUpdater()?;
    display.SetType(MediaPlaybackType::Music)?;
    let music = display.MusicProperties()?;
    music.SetTitle(&title.into())?;
    music.SetArtist(&"Hibiki fixture".into())?;
    display.Update()?;
    controls.SetPlaybackStatus(status)
}

#[test]
#[ignore = "publishes temporary Windows media metadata on an interactive desktop"]
fn observe_desktop_session_changes() -> Result<()> {
    // SAFETY: This test owns the worker apartment and balances it on return.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let result = exercise();
    // SAFETY: All local WinRT objects were dropped by exercise.
    unsafe { RoUninitialize() };
    result
}

struct TestCatalog {
    selection: Selection,
    output: mpsc::Receiver<Snapshot>,
}

impl TestCatalog {
    fn wait(&mut self, expected: &str, ready: &dyn Fn(&mut Selection) -> bool) {
        let until = Instant::now() + Duration::from_secs(12);
        loop {
            let snapshot = self
                .output
                .recv_timeout(until.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("Timed out waiting for {expected}"));
            assert!(
                !matches!(snapshot, Snapshot::Unavailable),
                "GSMTC access unavailable"
            );
            self.selection.update(snapshot);
            if ready(&mut self.selection) {
                break;
            }
        }
    }

    fn fixture(&self, title: &str) -> &Session {
        let mut matches = self
            .selection
            .sessions()
            .iter()
            .filter(|s| s.track.title == title && s.track.artist == "Hibiki fixture");
        let own = matches.next().expect("fixture must still exist");
        assert!(matches.next().is_none(), "ambiguous fixture identity");
        own
    }
}

fn exercise() -> Result<()> {
    let (tx, rx) = sync_channel(1);
    let owner = Arc::new(Signal::new(tx));
    let weak = Arc::downgrade(&owner);
    let (updates, output) = mpsc::channel();
    let worker = thread::spawn(move || {
        observe(weak, rx, |snapshot| {
            let _ = updates.send(snapshot);
        })
    });
    let mut catalog = TestCatalog {
        output,
        selection: Selection::default(),
    };
    catalog.wait("initial catalog", &|_| true);
    let window = Publisher::open()?;
    let player = window.controls()?;
    player.SetIsEnabled(true)?;
    player.SetIsPlayEnabled(true)?;
    player.SetIsPauseEnabled(true)?;
    change(&player, "Hibiki track A", MediaPlaybackStatus::Playing)?;
    catalog.wait("track A", &|state| {
        let Some(id) = state
            .sessions()
            .iter()
            .find(|s| s.track.title == "Hibiki track A" && s.playback == Playback::Playing)
            .map(|s| s.id)
        else {
            return false;
        };
        state.pin(Some(id));
        true
    });
    for enabled in [true, false] {
        player.SetIsNextEnabled(enabled)?;
        catalog.wait("next capability change on the pinned player", &|state| {
            state.pinned().is_some()
                && state.selected().is_some_and(|s| {
                    s.track.title == "Hibiki track A"
                        && s.controls
                            .as_ref()
                            .is_some_and(|c| c.contains(&Control::Next) == enabled)
                })
        });
    }
    player.SetPlaybackStatus(MediaPlaybackStatus::Paused)?;
    catalog.wait("pause", &|state| {
        state.pinned().is_some()
            && state
                .selected()
                .is_some_and(|s| s.playback == Playback::Paused)
    });
    // Publish only position changes. No incidental metadata or playback event
    // should be needed to move the selected lyrics in either direction.
    let timing = windows::Media::SystemMediaTransportControlsTimelineProperties::new()?;
    let seconds = |n| windows::Foundation::TimeSpan {
        Duration: n * 10_000_000_i64,
    };
    timing.SetStartTime(seconds(0))?;
    timing.SetMinSeekTime(seconds(0))?;
    timing.SetEndTime(seconds(90))?;
    timing.SetMaxSeekTime(seconds(90))?;
    let sheet = hibiki::lyrics::Lyrics::parse("[00:00]a\n[00:05]b\n[00:30]c").unwrap();
    for (position, expected) in [(2_i64, "a"), (42, "c"), (6, "b")] {
        timing.SetPosition(seconds(position))?;
        player.UpdateTimelineProperties(&timing)?;
        catalog.wait("paused timeline seek", &|state| {
            state.selected().is_some_and(|s| {
                s.track.title == "Hibiki track A"
                    && s.timeline
                        .is_some_and(|clock| clock.position_ms(Instant::now()) == position * 1000)
            })
        });
        let clock = catalog.selection.selected().unwrap().timeline.unwrap();
        assert_eq!(
            sheet.at(clock.position_ms(Instant::now()), 0).current,
            expected
        );
    }

    let other_window = Publisher::open()?;
    let other = other_window.controls()?;
    other.SetIsEnabled(true)?;
    other.SetIsPlayEnabled(true)?;
    other.SetIsPauseEnabled(true)?;
    other.SetIsNextEnabled(true)?;
    other.SetIsPreviousEnabled(true)?;
    other.SetIsStopEnabled(true)?;
    other.SetIsFastForwardEnabled(true)?;
    other.SetIsRewindEnabled(true)?;
    other.SetIsChannelUpEnabled(true)?;
    other.SetIsChannelDownEnabled(true)?;
    let (buttons, events) = mpsc::channel();
    let token = other.ButtonPressed(&TypedEventHandler::<Controls, Pressed>::new(
        move |_, args| {
            if let Some(event) = args.as_ref() {
                let _ = buttons.send(event.Button()?);
            }
            Ok(())
        },
    ))?;
    let fixture = format!("Hibiki fixture {}", std::process::id());
    change(&other, &fixture, MediaPlaybackStatus::Playing)?;
    catalog.wait("second session", &|state| {
        state.sessions().iter().any(|s| {
            s.track.title == fixture
                && s.playback == Playback::Playing
                && s.controls
                    .as_ref()
                    .is_some_and(|c| c.contains(&Control::Next))
        }) && state.pinned().is_some()
            && state.selected().is_some_and(|s| {
                s.track.title == "Hibiki track A"
                    && s.controls
                        .as_ref()
                        .is_some_and(|c| !c.contains(&Control::Next))
            })
    });
    // The test can only target the synthetic session from this invocation.
    let instance = catalog.fixture(&fixture).instance;
    let assert_button = |control, button| {
        assert!(owner.submit(Command {
            target: instance,
            control
        }));
        assert_eq!(
            events
                .recv_timeout(Duration::from_secs(4))
                .unwrap_or_else(|_| panic!("Missing {control:?}")),
            button
        );
    };
    let live = catalog.fixture(&fixture).controls.as_ref().unwrap();
    for (control, button) in [
        (Control::PlayPauseToggle, Button::Pause),
        (Control::Pause, Button::Pause),
        (Control::Previous, Button::Previous),
        (Control::Next, Button::Next),
        (Control::Rewind, Button::Rewind),
        (Control::FastForward, Button::FastForward),
        (Control::ChannelUp, Button::ChannelUp),
        (Control::ChannelDown, Button::ChannelDown),
        (Control::Stop, Button::Stop),
    ] {
        assert!(
            live.contains(&control),
            "Fixture did not advertise {control:?}"
        );
        assert_button(control, button);
    }

    other.SetPlaybackStatus(MediaPlaybackStatus::Paused)?;
    catalog.wait("play on paused provider", &|state| {
        state.sessions().iter().any(|s| {
            s.instance == instance
                && s.controls
                    .as_ref()
                    .is_some_and(|c| c.contains(&Control::Play))
        })
    });
    assert_button(Control::Play, Button::Play);
    change(&player, "Hibiki track B", MediaPlaybackStatus::Playing)?;
    catalog.wait("new track", &|state| {
        state.pinned().is_some()
            && state.selected().is_some_and(|s| {
                s.track.title == "Hibiki track B" && s.playback == Playback::Playing
            })
    });
    change(&player, "Hibiki track C", MediaPlaybackStatus::Playing)?;
    catalog.wait("metadata without a playback transition", &|state| {
        state.pinned().is_some() && state.caption().contains("Hibiki track C")
    });
    player.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
    player.SetIsEnabled(false)?;
    drop(player);
    drop(window);
    catalog.wait("session removal", &|state| state.pinned().is_none());
    // Simulate a menu that stayed open while the other publisher exited.
    // The second provider is still alive even if the catalog wrapper changed.
    assert_eq!(catalog.fixture(&fixture).instance, instance);
    assert_button(Control::Play, Button::Play);
    other.RemoveButtonPressed(token)?;
    other.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
    other.SetIsEnabled(false)?;
    drop(owner);
    worker.join().unwrap();
    Ok(())
}
