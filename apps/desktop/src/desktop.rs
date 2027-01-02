mod edge_menu;
mod input;
mod lyrics;
mod media_menu;
mod placement;
mod player;
mod popup;
mod renderer;
mod windows_media;

use std::time::{Duration, Instant};

use hibiki::{
    lighting::Lighting,
    media::{Playback, Selection, Snapshot},
    player::{Hit, Player, Pointer},
};
use input::ClickThrough;
use renderer::{Redraw, Renderer};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, MouseButton, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop},
    keyboard::{Key, NamedKey},
    platform::windows::WindowAttributesExtWindows,
    window::{Window, WindowId},
};

type DesktopError = Box<dyn std::error::Error>;

pub fn run(path: Option<std::path::PathBuf>) -> Result<(), DesktopError> {
    let mut app = Desktop {
        placement: placement::Placement::load(),
        ..Desktop::default()
    };
    let mut builder = EventLoop::builder();
    app.click_through.install(&mut builder);
    let event_loop = builder.build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.listen_device_events(DeviceEvents::Never);
    app.monitor = windows_media::Monitor::start(event_loop.create_proxy()).ok();
    if app.monitor.is_none() {
        app.media.update(Snapshot::Unavailable);
    }

    app.player = Player::from_selection(&app.media, false);
    app.lyrics.install(event_loop.create_proxy());
    if let Some(path) = path {
        app.lyrics.load(path, &app.media);
    }
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

#[derive(Default)]
struct Desktop {
    placement: placement::Placement,
    player: Player,
    pointer: Pointer,
    monitor: Option<windows_media::Monitor>,
    media: Selection,
    lighting: Lighting,
    lyrics: lyrics::Local,
    command_failed: bool,
    click_through: ClickThrough,
    renderer: Option<Renderer>,
    error: Option<DesktopError>,
    occluded: bool,
    retried: bool,
}

fn drawable(size: PhysicalSize<u32>, occluded: bool, minimized: bool) -> bool {
    !occluded && !minimized && size.width > 0 && size.height > 0
}

// A static scene has no next frame to recover a missed acquisition. Allow
// one delayed retry, then wait for a new invalidation even on persistent errors.
fn after_redraw(result: Redraw, retried: &mut bool) -> ControlFlow {
    match result {
        Redraw::Done(next) => {
            *retried = false;
            next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
        }
        Redraw::Retry if !*retried => {
            *retried = true;
            ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(50))
        }
        Redraw::Retry => {
            *retried = false;
            ControlFlow::Wait
        }
    }
}

impl Desktop {
    fn choose_edges(&mut self) {
        let Some(renderer) = &self.renderer else {
            return;
        };
        match edge_menu::choose(&renderer.window, &self.lighting) {
            Ok(Some(change)) => {
                self.lighting.apply(change, Instant::now());
                self.retried = false;
                renderer.window.request_redraw();
            }
            Ok(None) => {}
            Err(error) => eprintln!("Could not open edge lighting menu: {error}"),
        }
    }

    fn sync_lyrics(&mut self, dirty: bool) {
        if (self.lyrics.sync(&self.media) || dirty)
            && let Some(renderer) = &self.renderer
        {
            renderer.window.set_title(&self.title());
            self.retried = false;
            renderer.window.request_redraw();
        }
    }

    fn choose_lyrics(&mut self) {
        if let Some(renderer) = &self.renderer {
            self.lyrics.choose(&renderer.window, &self.media);
            self.sync_lyrics(true);
        }
    }

    fn sync_lighting(&mut self, locked: bool) {
        let changed = if locked {
            self.lighting.suspend()
        } else {
            let playing = self
                .media
                .selected()
                .is_some_and(|s| s.playback == Playback::Playing);
            self.lighting.playback(playing, Instant::now())
        };
        if changed && let Some(renderer) = &self.renderer {
            self.retried = false;
            renderer.window.request_redraw();
        }
    }

    fn title(&self) -> String {
        format!(
            "{} | F6: media | F7: edges | F9: {} | {}{}",
            self.click_through.title(),
            self.lyrics.badge(),
            if self.command_failed {
                "Command failed · "
            } else {
                ""
            },
            self.media.caption()
        )
    }

    fn update_player(&mut self) {
        let next = Player::from_selection(&self.media, self.command_failed);
        if self.player != next {
            self.player = next;
            if let Some(renderer) = &self.renderer {
                renderer.window.request_redraw();
            }
        }
    }

    fn update_title(&self) {
        if let Some(renderer) = &self.renderer {
            renderer.window.set_title(&self.title());
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: DesktopError) {
        self.error = Some(error);
        self.renderer = None;
        event_loop.exit();
    }
}

impl ApplicationHandler for Desktop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() || event_loop.exiting() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title(self.title())
            .with_inner_size(LogicalSize::new(800, 450))
            .with_min_inner_size(LogicalSize::new(352, 144))
            .with_visible(false)
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_resizable(true);
        let result = event_loop
            .create_window(attributes)
            .map_err(DesktopError::from)
            .and_then(|window| pollster::block_on(Renderer::new(window)));
        match result {
            Ok(renderer) => {
                if let Some(monitor) = &self.monitor
                    && let Err(error) = monitor.watch_desktop(&renderer.window)
                {
                    eprintln!("Desktop session notifications unavailable: {error}");
                }
                if let Err(error) = self.placement.restore(&renderer.window) {
                    eprintln!("Window placement unavailable: {error}");
                }
                renderer.window.set_visible(true);
                renderer.window.request_redraw();
                self.renderer = Some(renderer);
            }
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        let finished = self.lyrics.receive();
        if let Some(monitor) = &self.monitor
            && let Some(snapshot) = monitor.take()
        {
            let before = self.title();
            let locked = matches!(snapshot, Snapshot::Locked);
            self.media.update(snapshot);
            self.command_failed |= monitor.take_rejection();
            self.sync_lighting(locked);
            self.update_player();
            if before != self.title() {
                self.update_title();
            }
        }
        self.sync_lyrics(finished);
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(renderer) = &self.renderer {
            let before = self.click_through.title();
            self.click_through.restore_if_requested(&renderer.window);
            if before != self.click_through.title() {
                self.update_title();
            }
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            event_loop.set_control_flow(ControlFlow::Wait);
            if let Some(renderer) = &self.renderer {
                renderer.window.request_redraw();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(renderer) = self.renderer.as_mut().filter(|r| r.window.id() == id) else {
            return;
        };
        let window = &renderer.window;

        let action = if self.click_through.interactive() {
            player::input(&mut self.pointer, window, &self.player, &event)
        } else {
            None
        };
        let at_cursor = action == Some(Hit::Menu)
            || matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Right,
                    ..
                }
            );
        let shortcut = match &event {
            WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } if key.state == ElementState::Pressed && !key.repeat => Some(&key.logical_key),
            _ => None,
        };
        if self.click_through.interactive() {
            match shortcut {
                Some(Key::Named(NamedKey::F9)) => {
                    self.choose_lyrics();
                    return;
                }
                Some(Key::Named(key @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)))
                    if self.lyrics.active() =>
                {
                    let delta = if *key == NamedKey::ArrowLeft { 50 } else { -50 };
                    self.lyrics.apply(lyrics::Action::Shift(delta));
                    self.sync_lyrics(true);
                    return;
                }
                _ => {}
            }
        }
        if shortcut == Some(&Key::Named(NamedKey::F7)) && self.click_through.interactive() {
            self.choose_edges();
            return;
        }
        let open_menu = shortcut == Some(&Key::Named(NamedKey::F6)) || at_cursor;
        let command = action.and_then(|hit| self.player.command(hit));
        if (open_menu || command.is_some()) && self.click_through.interactive() {
            self.command_failed = false;
            let choice = match command {
                Some(request) => Ok(Some(media_menu::Choice::Send(request))),
                None => media_menu::choose(window, &self.media, at_cursor),
            };
            match choice {
                Ok(Some(media_menu::Choice::Send(request))) => {
                    self.command_failed = !self.monitor.as_ref().is_some_and(|m| m.submit(request));
                }
                Ok(Some(media_menu::Choice::Lyrics)) => self.choose_lyrics(),
                Ok(Some(media_menu::Choice::Lighting)) => self.choose_edges(),
                Ok(Some(media_menu::Choice::Follow)) => self.media.pin(None),
                Ok(Some(media_menu::Choice::Pin(id))) => self.media.pin(Some(id)),
                Ok(Some(media_menu::Choice::Refresh)) => {
                    if let Some(monitor) = &self.monitor {
                        monitor.refresh();
                    }
                }
                Ok(None) => {}
                Err(error) => eprintln!("Could not open media menu: {error}"),
            }
            self.sync_lighting(false);
            self.sync_lyrics(false);
            self.update_title();
            self.update_player();
            return;
        }

        match event {
            WindowEvent::DroppedFile(path) if self.click_through.interactive() => {
                self.lyrics.load(path, &self.media);
                self.sync_lyrics(true);
            }
            WindowEvent::ModifiersChanged(_) | WindowEvent::KeyboardInput { .. } => {
                let before = self.click_through.title();
                self.click_through.handle_event(window, &event);
                if !self.click_through.interactive() {
                    self.pointer.cancel();
                    player::motion(&mut self.pointer, window, None);
                }
                if before != self.click_through.title() {
                    self.update_title();
                }
            }
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                if matches!(event, WindowEvent::CloseRequested) {
                    self.placement.remember(window);
                }
                self.renderer = None;
                event_loop.exit();
            }
            WindowEvent::Moved(_) => self.placement.remember(window),
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                event_loop.set_control_flow(ControlFlow::Wait);
                self.retried = false;
                if !hidden {
                    window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.retried = false;
                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                self.placement.resized(window);
                event_loop.set_control_flow(ControlFlow::Wait);
                self.retried = false;
                if drawable(size, self.occluded, window.is_minimized() == Some(true)) {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                event_loop.set_control_flow(ControlFlow::Wait);
                // Read the latest physical size once for all coalesced resize events.
                let size = window.inner_size();
                if !drawable(size, self.occluded, window.is_minimized() == Some(true)) {
                    return;
                }
                match renderer.redraw(
                    size,
                    &self.lighting,
                    &self.player,
                    self.pointer.hover,
                    &self.lyrics,
                ) {
                    Ok(result) => {
                        event_loop.set_control_flow(after_redraw(result, &mut self.retried))
                    }
                    Err(error) => self.fail(event_loop, error),
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_successful_frame_or_a_second_failure_returns_to_idle() {
        let mut retried = false;
        assert_eq!(
            after_redraw(Redraw::Done(None), &mut retried),
            ControlFlow::Wait
        );
        assert!(matches!(
            after_redraw(Redraw::Retry, &mut retried),
            ControlFlow::WaitUntil(_)
        ));
        assert_eq!(after_redraw(Redraw::Retry, &mut retried), ControlFlow::Wait);
        assert!(matches!(
            after_redraw(Redraw::Retry, &mut retried),
            ControlFlow::WaitUntil(_)
        ));
        assert_eq!(
            after_redraw(Redraw::Done(None), &mut retried),
            ControlFlow::Wait
        );
    }

    #[test]
    fn only_transitions_schedule_another_frame() {
        let deadline = Instant::now() + Duration::from_millis(16);
        let mut retried = true;
        assert_eq!(
            after_redraw(Redraw::Done(Some(deadline)), &mut retried),
            ControlFlow::WaitUntil(deadline)
        );
        assert!(!retried);
        assert_eq!(
            after_redraw(Redraw::Done(None), &mut retried),
            ControlFlow::Wait
        );
    }

    #[test]
    fn only_visible_nonzero_windows_can_draw() {
        let size = PhysicalSize::new(800, 450);
        assert!(drawable(size, false, false));
        assert!(!drawable(PhysicalSize::new(0, 450), false, false));
        assert!(!drawable(PhysicalSize::new(800, 0), false, false));
        assert!(!drawable(size, true, false));
        assert!(!drawable(size, false, true));
    }
}
