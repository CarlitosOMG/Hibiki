use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use super::*;
use hibiki::media::Selection;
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
    assert_eq!(owner.pending.lock().unwrap().take(), Some(request));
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
    let mut selection = Selection::default();
    let mut wait = |expected: &str, ready: &dyn Fn(&mut Selection) -> bool| {
        let until = Instant::now() + Duration::from_secs(12);
        loop {
            let snapshot = output
                .recv_timeout(until.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("Timed out waiting for {expected}"));
            assert!(
                !matches!(snapshot, Snapshot::Unavailable),
                "GSMTC access unavailable"
            );
            selection.update(snapshot);
            if ready(&mut selection) {
                break;
            }
        }
    };
    wait("initial catalog", &|_| true);
    let window = Publisher::open()?;
    let player = window.controls()?;
    player.SetIsEnabled(true)?;
    player.SetIsPlayEnabled(true)?;
    player.SetIsPauseEnabled(true)?;
    change(&player, "Hibiki track A", MediaPlaybackStatus::Playing)?;
    wait("track A", &|state| {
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
        wait("next capability change on the pinned player", &|state| {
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
    wait("pause", &|state| {
        state.pinned().is_some()
            && state
                .selected()
                .is_some_and(|s| s.playback == Playback::Paused)
    });
    let other_window = Publisher::open()?;
    let other = other_window.controls()?;
    other.SetIsEnabled(true)?;
    other.SetIsPlayEnabled(true)?;
    other.SetIsPauseEnabled(true)?;
    other.SetIsNextEnabled(true)?;
    change(&other, "Hibiki other player", MediaPlaybackStatus::Playing)?;
    wait("second session", &|state| {
        state.sessions().iter().any(|s| {
            s.track.title == "Hibiki other player"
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
    change(&player, "Hibiki track B", MediaPlaybackStatus::Playing)?;
    wait("new track", &|state| {
        state.pinned().is_some()
            && state.selected().is_some_and(|s| {
                s.track.title == "Hibiki track B" && s.playback == Playback::Playing
            })
    });
    change(&player, "Hibiki track C", MediaPlaybackStatus::Playing)?;
    wait("metadata without a playback transition", &|state| {
        state.pinned().is_some() && state.caption().contains("Hibiki track C")
    });
    player.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
    player.SetIsEnabled(false)?;
    drop(player);
    drop(window);
    wait("session removal", &|state| state.pinned().is_none());
    other.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
    other.SetIsEnabled(false)?;
    drop(owner);
    worker.join().unwrap();
    Ok(())
}
