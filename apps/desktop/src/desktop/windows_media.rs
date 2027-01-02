//! All GSMTC calls and subscriptions belong to one Windows worker.

use std::{
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hibiki::media::{
    Command, Control, InstanceId, Playback, Reading, Session, SessionId, Snapshot, Timeline, Track,
};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Source,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackControls as Controls,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{HSTRING, Result},
};
use winit::event_loop::EventLoopProxy;

mod desktop_session;
mod transport;

#[cfg(test)]
mod tests;

#[derive(Default)]
struct Inbox {
    locked: bool,
    revision: u64,
    pending: Option<Command>,
}

struct Signal {
    tx: SyncSender<()>,
    refresh: AtomicBool,
    inbox: Mutex<Inbox>,
    rejected: AtomicBool,
}

impl Signal {
    fn new(tx: SyncSender<()>) -> Self {
        Self {
            tx,
            refresh: AtomicBool::new(false),
            inbox: Mutex::default(),
            rejected: AtomicBool::new(false),
        }
    }

    fn session_changed(&self, locked: bool) {
        let mut inbox = self.inbox.lock().unwrap();
        inbox.locked = locked;
        inbox.revision += 1;
        inbox.pending = None;
        self.refresh.store(true, Ordering::Release);
        let _ = self.tx.try_send(());
    }

    // Only wakeups coalesce. A pending command cannot be overwritten by
    // another click, a provider notification or a manual refresh.
    fn submit(&self, request: Command) -> bool {
        let mut inbox = self.inbox.lock().unwrap();
        if inbox.locked || inbox.pending.is_some() {
            return false;
        }
        inbox.pending = Some(request);
        !matches!(
            self.tx.try_send(()),
            Err(std::sync::mpsc::TrySendError::Disconnected(_))
        )
    }
}

type Wake = Weak<Signal>;

pub(super) struct Monitor {
    wake: Arc<Signal>,
    latest: Arc<Mutex<Option<Snapshot>>>,
}

impl Monitor {
    pub fn start(proxy: EventLoopProxy<()>) -> std::io::Result<Self> {
        let (tx, rx) = sync_channel(1);
        let wake = Arc::new(Signal::new(tx));
        let sender = Arc::downgrade(&wake);
        let latest = Arc::new(Mutex::new(None));
        let output = latest.clone();
        thread::Builder::new()
            .name("windows-media".into())
            .spawn(move || {
                let publish = |snapshot| {
                    let notify = output.lock().unwrap().replace(snapshot).is_none();
                    if notify {
                        let _ = proxy.send_event(());
                    }
                };
                observe(sender, rx, publish);
            })?;
        Ok(Self { wake, latest })
    }

    pub fn submit(&self, request: Command) -> bool {
        self.wake.submit(request)
    }

    pub fn take_rejection(&self) -> bool {
        self.wake.rejected.swap(false, Ordering::AcqRel)
    }

    pub fn refresh(&self) {
        self.wake.refresh.store(true, Ordering::Release);
        let _ = self.wake.tx.try_send(());
    }

    pub fn take(&self) -> Option<Snapshot> {
        self.latest.lock().unwrap().take()
    }
}

// Event handlers hold only a weak sender. Dropping the UI's last strong
// reference disconnects the worker even when every session is idle.
fn notify(wake: &Wake) {
    if let Some(signal) = wake.upgrade() {
        let _ = signal.tx.try_send(());
    }
}

#[derive(Default)]
struct Subscriptions(Vec<Box<dyn FnOnce()>>);

impl Drop for Subscriptions {
    fn drop(&mut self) {
        for revoke in self.0.drain(..) {
            revoke();
        }
    }
}

fn observe(wake: Wake, rx: Receiver<()>, publish: impl Fn(Snapshot)) {
    let mut next_id = 0;
    loop {
        // SAFETY: This dedicated thread owns the apartment. Release the manager
        // and all subscriptions before balancing successful initialization.
        let result = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.and_then(|()| {
            let result = watch_sessions(&wake, &rx, &publish, &mut next_id);
            // SAFETY: watch_sessions has released all thread-owned WinRT handles.
            unsafe { RoUninitialize() };
            result
        });
        if result.is_ok() {
            break;
        }
        // Never replay an old request after manager recovery.
        if let Some(signal) = wake.upgrade() {
            signal.inbox.lock().unwrap().pending = None;
        }
        publish(Snapshot::Unavailable);
        if rx.recv().is_err() {
            break;
        }
    }
}

fn watch_sessions(
    wake: &Wake,
    rx: &Receiver<()>,
    publish: &impl Fn(Snapshot),
    next_id: &mut u64,
) -> Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let mut events = Subscriptions::default();
    let tx = wake.clone();
    let token = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        notify(&tx);
        Ok(())
    }))?;
    let owner = manager.clone();
    events.0.push(Box::new(move || {
        let _ = owner.RemoveSessionsChanged(token);
    }));
    let tx = wake.clone();
    let token = manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        notify(&tx);
        Ok(())
    }))?;
    let owner = manager.clone();
    events.0.push(Box::new(move || {
        let _ = owner.RemoveCurrentSessionChanged(token);
    }));

    let mut tracked = Vec::<Watch>::new();
    loop {
        let Some(signal) = wake.upgrade() else {
            break;
        };
        let (locked, revision, request) = {
            let mut inbox = signal.inbox.lock().unwrap();
            (inbox.locked, inbox.revision, inbox.pending.take())
        };
        if locked {
            drop(signal);
            publish(Snapshot::Locked);
            if rx.recv().is_err() {
                break;
            }
            continue;
        }
        let refresh = signal.refresh.swap(false, Ordering::AcqRel);
        drop(signal);
        let list = manager.GetSessions()?;
        let mut next = Vec::new();
        let first_new_id = *next_id;
        for index in 0..list.Size()? {
            let source = list.GetAt(index)?;
            if let Some(old) = tracked.iter().position(|s| s.source == source) {
                next.push(tracked.swap_remove(old));
            } else {
                *next_id += 1;
                let Ok(watch) = Watch::new(source, SessionId(*next_id), wake) else {
                    continue;
                };
                next.push(watch);
            }
        }
        let mut sessions: Vec<_> = next.iter_mut().map(|w| w.read(refresh)).collect();

        for index in 0..next.len() {
            let session = &sessions[index];
            if session.id.0 > first_new_id
                && let Some(old) =
                    unique_match(session, &sessions, tracked.iter().map(|w| &w.state))
                        .and_then(|id| tracked.iter().find(|w| w.state.id == id))
            {
                next[index].continue_display(old);
                sessions[index].id = next[index].state.id;
                sessions[index].instance = next[index].state.instance;
            }
        }
        let Some(signal) = wake.upgrade() else {
            break;
        };
        // A complete lock/unlock can coalesce into one wakeup while WinRT
        // reads metadata. Discard both the stale read and its unsent command.
        if signal.inbox.lock().unwrap().revision != revision {
            // The watches were moved out of tracked during reconciliation.
            // Keep their identities for the forced read on the next pass.
            tracked = next;
            signal.refresh.store(true, Ordering::Release);
            continue;
        }
        if let Some(request) = request
            && !transport::dispatch(request, &next)
        {
            signal.rejected.store(true, Ordering::Release);
        }
        drop(signal);
        tracked = next;
        let current = manager.GetCurrentSession().ok().and_then(|source| {
            tracked
                .iter()
                .find(|w| w.source == source)
                .map(|w| w.state.id)
        });
        publish(Snapshot::Ready { sessions, current });
        if rx.recv().is_err() {
            break;
        }
    }
    Ok(())
}

// Windows can recreate all wrappers on a catalog change. Only transfer a
// missing handle's selection when the app and nonempty metadata identify it.
fn unique_match<'a>(
    session: &Session,
    new: &[Session],
    old: impl Iterator<Item = &'a Session>,
) -> Option<SessionId> {
    if session.source.is_empty() || session.track.title.is_empty() {
        return None;
    }
    if new
        .iter()
        .any(|s| s.id != session.id && s.source == session.source && s.track == session.track)
    {
        return None;
    }
    let mut matches = old.filter(|s| s.source == session.source && s.track == session.track);
    let id = matches.next()?.id;
    matches.next().is_none().then_some(id)
}

struct Watch {
    state: Session,
    // The catalog wrapper can be replaced independently of a live endpoint.
    source: Source,
    endpoint: Source,
    dirty: Arc<AtomicBool>,
    _events: Subscriptions,
}

impl Watch {
    fn new(source: Source, id: SessionId, wake: &Wake) -> Result<Self> {
        let mut events = Subscriptions::default();
        let dirty = Arc::new(AtomicBool::new(true));
        let changed = dirty.clone();
        let tx = wake.clone();
        let token = source.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            changed.store(true, Ordering::Release);
            notify(&tx);
            Ok(())
        }))?;
        let owner = source.clone();
        events.0.push(Box::new(move || {
            let _ = owner.RemoveMediaPropertiesChanged(token);
        }));
        let tx = wake.clone();
        let token = source.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            notify(&tx);
            Ok(())
        }))?;
        let owner = source.clone();
        events.0.push(Box::new(move || {
            let _ = owner.RemovePlaybackInfoChanged(token);
        }));
        // Some providers cannot expose timing. Keep their metadata and commands.
        let tx = wake.clone();
        if let Ok(token) = source.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
            notify(&tx);
            Ok(())
        })) {
            let owner = source.clone();
            events.0.push(Box::new(move || {
                let _ = owner.RemoveTimelinePropertiesChanged(token);
            }));
        }

        Ok(Self {
            state: Session {
                id,
                instance: InstanceId(id.0),
                source: text(source.SourceAppUserModelId()),
                track: Track::default(),
                playback: Playback::Unknown,
                timeline: None,
                controls: None,
            },
            endpoint: source.clone(),
            source,
            dirty,
            _events: events,
        })
    }

    fn continue_display(&mut self, prior: &Watch) {
        self.state.id = prior.state.id;
        // A unique display match can locate a candidate but cannot redirect
        // any command to it. Retain the original WinRT object itself only
        // while it is still open and belongs to the same untruncated app ID.
        if let Ok(app) = prior.endpoint.SourceAppUserModelId()
            && !app.is_empty()
            && self.source.SourceAppUserModelId().is_ok_and(|id| id == app)
            && prior
                .endpoint
                .GetPlaybackInfo()
                .and_then(|p| p.PlaybackStatus())
                .is_ok_and(|s| s != Status::Closed)
        {
            self.endpoint = prior.endpoint.clone();
            self.state.instance = prior.state.instance;
        }
    }

    fn read(&mut self, refresh: bool) -> Session {
        if self.dirty.swap(false, Ordering::AcqRel) || refresh {
            let track = self
                .source
                .TryGetMediaPropertiesAsync()
                .and_then(|op| op.join())
                .map(|p| Track {
                    title: text(p.Title()),
                    artist: text(p.Artist()),
                })
                .unwrap_or_default();
            if track != self.state.track {
                self.state.timeline = None;
                self.state.track = track;
            }
        }
        let info = self.source.GetPlaybackInfo();
        self.state.controls = info
            .as_ref()
            .ok()
            .and_then(|p| p.Controls().ok())
            .and_then(|controls| enabled_controls(&controls).ok());
        let rate = info
            .as_ref()
            .ok()
            .and_then(|i| i.PlaybackRate().ok()?.Value().ok())
            .unwrap_or(1.0);
        self.state.playback = match info.and_then(|p| p.PlaybackStatus()) {
            Ok(Status::Playing) => Playback::Playing,
            Ok(Status::Paused) => Playback::Paused,
            Ok(Status::Stopped) => Playback::Stopped,
            Ok(Status::Changing) => Playback::Changing,
            Ok(Status::Opened) => Playback::Opened,
            _ => Playback::Unknown,
        };
        self.state.timeline = self.timeline(rate);
        self.state.clone()
    }

    fn timeline(&self, rate: f64) -> Option<Timeline> {
        let speed = match self.state.playback {
            Playback::Playing => rate,
            Playback::Paused => 0.0,
            _ => return None,
        };
        let value = self.source.GetTimelineProperties().ok()?;
        let start = value.StartTime().ok()?.Duration;
        let position = value.Position().ok()?.Duration.checked_sub(start)?;
        let end = value.EndTime().ok()?.Duration.checked_sub(start)?;
        let revision = value.LastUpdatedTime().ok()?.UniversalTime;
        if position < 0 || (end <= 0 && position == 0) {
            return None;
        }
        // Both TimeSpan and DateTime count 100 ns ticks. DateTime uses the
        // 1601 epoch. Convert wall time only at receipt, then use Instant.
        let now = Instant::now();
        let age = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .saturating_add(Duration::from_secs(11_644_473_600))
            .saturating_sub(Duration::from_nanos((revision as u64).saturating_mul(100)));
        let age = if revision <= 0 || speed == 0.0 {
            Duration::ZERO
        } else {
            age
        };
        let reading = Reading {
            position: position / 10_000,
            end: (end > 0).then_some(end / 10_000),
            revision,
        };
        Timeline::sample(self.state.timeline, reading, now, age, speed)
    }
}

fn enabled_controls(controls: &Controls) -> Result<Vec<Control>> {
    let mut enabled = Vec::new();
    for (control, flag) in [
        (Control::Play, controls.IsPlayEnabled()),
        (Control::Pause, controls.IsPauseEnabled()),
        (
            Control::PlayPauseToggle,
            controls.IsPlayPauseToggleEnabled(),
        ),
        (Control::Stop, controls.IsStopEnabled()),
        (Control::Previous, controls.IsPreviousEnabled()),
        (Control::Next, controls.IsNextEnabled()),
        (
            Control::PlaybackPosition,
            controls.IsPlaybackPositionEnabled(),
        ),
        (Control::Rewind, controls.IsRewindEnabled()),
        (Control::FastForward, controls.IsFastForwardEnabled()),
        (Control::PlaybackRate, controls.IsPlaybackRateEnabled()),
        (Control::Shuffle, controls.IsShuffleEnabled()),
        (Control::Repeat, controls.IsRepeatEnabled()),
        (Control::Record, controls.IsRecordEnabled()),
        (Control::ChannelUp, controls.IsChannelUpEnabled()),
        (Control::ChannelDown, controls.IsChannelDownEnabled()),
    ] {
        // A disconnected session can fail partway through a read. Avoid
        // presenting an incomplete capability list as an empty one.
        if flag? {
            enabled.push(control);
        }
    }
    Ok(enabled)
}

fn text(field: Result<HSTRING>) -> String {
    // Media providers can supply arbitrary strings, including embedded NULs.
    field
        .unwrap_or_default()
        .to_string_lossy()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(char::is_control, "")
        .chars()
        .take(128)
        .collect()
}
