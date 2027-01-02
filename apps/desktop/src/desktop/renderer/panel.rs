use super::super::lyrics::Caption;
use super::{super::player::Card, bitmap::Bitmap};
use hibiki::player::{Hit, Player};
use winit::dpi::PhysicalSize;

pub(super) struct Panel {
    pipeline: wgpu::RenderPipeline,
    image: Option<(Card, Player, Option<Hit>, wgpu::BindGroup)>,
    lyrics: Option<(Card, Caption, wgpu::BindGroup)>,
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
            lyrics: None,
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
        let group = self.upload(device, queue, card, pixels);
        self.image = Some((card, player.clone(), hover, group));
        Ok(())
    }

    pub fn prepare_lyrics(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: PhysicalSize<u32>,
        scale: f64,
        caption: Option<Caption>,
    ) -> std::io::Result<()> {
        let Some((card, compact, model)) =
            caption.and_then(|c| layout(size, scale).map(|(r, small)| (r, small, c)))
        else {
            self.lyrics = None;
            return Ok(());
        };
        if let Some((rect, text, _)) = &mut self.lyrics
            && (rect.width, rect.height) == (card.width, card.height)
            && *text == model
        {
            *rect = card;
            return Ok(());
        }
        let mut bitmap = Bitmap::new(card)?;
        let group = self.upload(device, queue, card, bitmap.lyrics(&model, compact)?);
        self.lyrics = Some((card, model, group));
        Ok(())
    }

    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        card: Card,
        pixels: &[u8],
    ) -> wgpu::BindGroup {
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
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Player bitmap"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            }],
        })
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let player = self.image.as_ref().map(|(r, _, _, b)| (r, b));
        let lyrics = self.lyrics.as_ref().map(|(r, _, b)| (r, b));
        for (card, group) in player.into_iter().chain(lyrics) {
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

// Keep the controls usable in short windows by switching to one line.
fn layout(size: PhysicalSize<u32>, scale: f64) -> Option<(Card, bool)> {
    let player = Card::layout(size, scale)?;
    let px = |n| player.px(n) as u32;
    let space = size
        .height
        .saturating_sub(player.y + player.height + px(14));
    let compact = space < px(76);
    let height = space.min(px(if compact { 38 } else { 84 }));
    if height < 14 {
        return None;
    }
    let width = (size.width - px(32)).min(px(600));
    let gap = px(if compact { 8 } else { 24 })
        .min(size.height - player.y - player.height - px(6) - height);
    Some((
        Card {
            x: (size.width - width) / 2,
            y: size.height - gap - height,
            width,
            height,
        },
        compact,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lyrics_fit_below_the_player_without_hiding_controls() {
        for (width, height, dpi) in [
            (352, 144, 1.0),
            (800, 450, 1.0),
            (1200, 675, 1.5),
            (3840, 2160, 2.0),
        ] {
            let size = PhysicalSize::new(width, height);
            let card = Card::layout(size, dpi).unwrap();
            let (lyrics, compact) = layout(size, dpi).unwrap();
            assert!(lyrics.y >= card.y + card.height);
            assert!(lyrics.y + lyrics.height <= height);
            assert!(lyrics.x + lyrics.width <= width);
            assert_eq!(compact, height == 144);
        }
    }
}
