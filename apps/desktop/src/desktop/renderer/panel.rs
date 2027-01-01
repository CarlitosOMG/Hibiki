use super::{super::player::Card, bitmap::Bitmap};
use hibiki::player::{Hit, Player};

pub(super) struct Panel {
    pipeline: wgpu::RenderPipeline,
    image: Option<(Card, Player, Option<Hit>, wgpu::BindGroup)>,
    srgb: bool,
}

impl Panel {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("card.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Player card"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    ..format.into()
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            image: None,
            srgb: format.has_srgb_suffix(),
        }
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        card: Option<Card>,
        player: &Player,
        hover: Option<Hit>,
    ) -> std::io::Result<()> {
        let Some(card) = card else {
            self.image = None;
            return Ok(());
        };
        if let Some((rect, model, last_hover, _)) = &mut self.image
            && (rect.width, rect.height) == (card.width, card.height)
            && model == player
            && *last_hover == hover
        {
            *rect = card;
            return Ok(());
        }

        let mut bitmap = Bitmap::new(card)?;
        let pixels = bitmap.paint(player, hover)?;
        let size = wgpu::Extent3d {
            width: card.width,
            height: card.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Player card"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if self.srgb {
                wgpu::TextureFormat::Bgra8UnormSrgb
            } else {
                wgpu::TextureFormat::Bgra8Unorm
            },
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            texture.as_image_copy(),
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(card.width * 4),
                rows_per_image: None,
            },
            size,
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Player bitmap"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            }],
        });
        self.image = Some((card, player.clone(), hover, group));
        Ok(())
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((card, _, _, group)) = &self.image {
            pass.set_viewport(
                card.x as f32,
                card.y as f32,
                card.width as f32,
                card.height as f32,
                0.0,
                1.0,
            );
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
