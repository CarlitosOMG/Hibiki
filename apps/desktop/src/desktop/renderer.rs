mod bitmap;
mod edges;
mod panel;

use std::{sync::Arc, time::Instant};

use edges::Edges;
use hibiki::{
    lighting::Lighting,
    player::{Hit, Player},
};

use wgpu::{CompositeAlphaMode, CurrentSurfaceTexture as Frame};
use winit::{dpi::PhysicalSize, window::Window};

use super::{DesktopError, lyrics::Local, player::Card};
use panel::Panel;

pub(super) struct Renderer {
    surface: wgpu::Surface<'static>,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    edges: Option<Edges>,
    panel: Option<Panel>,
    configured: Option<PhysicalSize<u32>>,
    pub(super) window: Arc<Window>,
}

pub(super) enum Redraw {
    Done(Option<Instant>),
    Retry,
}

impl Renderer {
    pub(super) async fn new(window: Window) -> Result<Self, DesktopError> {
        let window = Arc::new(window);
        // An HWND swap chain is always opaque. Let wgpu own the DirectComposition visual.
        let mut options = wgpu::InstanceDescriptor::new_without_display_handle();
        options.backends = wgpu::Backends::DX12;
        options.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(options);
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::LowPower,
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter.request_device(&Default::default()).await?;
        Ok(Self {
            surface,
            instance,
            adapter,
            device,
            queue,
            edges: None,
            panel: None,
            configured: None,
            window,
        })
    }

    fn configure(&mut self, size: PhysicalSize<u32>) -> Result<(), DesktopError> {
        let caps = self.surface.get_capabilities(&self.adapter);
        let config = transparent_config(&caps, size)?;
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.surface.configure(&self.device, &config);
        if self
            .edges
            .as_ref()
            .is_none_or(|edges| edges.format != config.format)
        {
            self.edges = Some(Edges::new(&self.device, config.format));
            self.panel = Some(Panel::new(&self.device, config.format));
        }
        if let Some(error) = pollster::block_on(scope.pop()) {
            return Err(error.into());
        }
        self.configured = Some(size);
        Ok(())
    }

    pub(super) fn redraw(
        &mut self,
        size: PhysicalSize<u32>,
        lighting: &Lighting,
        player: &Player,
        hover: Option<Hit>,
        lyrics: &Local,
    ) -> Result<Redraw, DesktopError> {
        if self.configured != Some(size) {
            self.configure(size)?;
        }

        let frame = match self.surface.get_current_texture() {
            Frame::Success(frame) => frame,
            Frame::Suboptimal(frame) => {
                self.configured = None;
                frame
            }
            Frame::Outdated => {
                self.configured = None;
                return Ok(Redraw::Retry);
            }
            Frame::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.configured = None;
                return Ok(Redraw::Retry);
            }
            Frame::Timeout => return Ok(Redraw::Retry),
            Frame::Occluded => return Ok(Redraw::Done(None)),
            Frame::Validation => return Err("Failed to acquire a valid surface texture".into()),
        };
        let (caption, change) = lyrics.view(Instant::now());
        if let Some(panel) = &mut self.panel {
            panel.prepare(
                &self.device,
                &self.queue,
                Card::layout(size, self.window.scale_factor()),
                player,
                hover,
            )?;
            panel.prepare_lyrics(
                &self.device,
                &self.queue,
                size,
                self.window.scale_factor(),
                caption,
            )?;
        }
        let (level, next) = lighting.sample(Instant::now());
        self.present(frame, size, lighting, level);
        Ok(Redraw::Done(next.into_iter().chain(change).min()))
    }

    fn present(
        &self,
        frame: wgpu::SurfaceTexture,
        size: PhysicalSize<u32>,
        lighting: &Lighting,
        level: f32,
    ) {
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if level > 0.0
            && let Some(edges) = &self.edges
        {
            edges.draw(
                &self.queue,
                &mut pass,
                size,
                self.window.scale_factor(),
                lighting,
                level,
            );
        }
        if let Some(panel) = &self.panel {
            panel.draw(&mut pass);
        }
        drop(pass);
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
    }
}

fn transparent_config(
    caps: &wgpu::SurfaceCapabilities,
    size: PhysicalSize<u32>,
) -> Result<wgpu::SurfaceConfiguration, DesktopError> {
    if !caps
        .alpha_modes
        .contains(&CompositeAlphaMode::PreMultiplied)
    {
        return Err("DirectComposition requires premultiplied alpha support".into());
    }
    Ok(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: *caps
            .formats
            .first()
            .ok_or("No compatible DX12 surface format")?,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.width,
        height: size.height,
        desired_maximum_frame_latency: 2,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode: CompositeAlphaMode::PreMultiplied,
        view_formats: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_opaque_swap_chain_instead_of_showing_black() {
        let mut caps = wgpu::SurfaceCapabilities::default();
        caps.formats.push(wgpu::TextureFormat::Bgra8UnormSrgb);
        let size = PhysicalSize::new(640, 360);
        assert!(transparent_config(&caps, size).is_err());

        caps.alpha_modes.push(CompositeAlphaMode::PreMultiplied);
        let config = transparent_config(&caps, size).unwrap();
        assert_eq!(config.alpha_mode, CompositeAlphaMode::PreMultiplied);
        assert_eq!((config.width, config.height), (640, 360));
    }
}
