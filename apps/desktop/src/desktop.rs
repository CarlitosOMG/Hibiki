use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    error::OsError,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop},
    window::{Window, WindowId},
};

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.listen_device_events(DeviceEvents::Never);

    let mut app = Desktop::default();
    event_loop.run_app(&mut app)?;
    if let Some(error) = app.creation_error {
        return Err(error.into());
    }
    Ok(())
}

#[derive(Default)]
struct Desktop {
    window: Option<Window>,
    creation_error: Option<OsError>,
}

impl ApplicationHandler for Desktop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() || event_loop.exiting() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title("Hibiki")
            .with_inner_size(LogicalSize::new(800, 450))
            .with_resizable(true);
        match event_loop.create_window(attributes) {
            Ok(window) => {
                window.request_redraw();
                self.window = Some(window);
            }
            Err(error) => {
                self.creation_error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.as_ref().filter(|window| window.id() == id) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.window = None;
                event_loop.exit();
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                // Future wgpu presentation belongs here. Never queue the next frame unconditionally.
            }
            _ => {}
        }
    }
}
