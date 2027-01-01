use hibiki::lighting::Lighting;
use winit::dpi::PhysicalSize;

pub(super) struct Edges {
    pub format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Edges {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("edges.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Edge lighting"),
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
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Edge parameters"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Edge lighting"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            format,
            pipeline,
            buffer,
            group,
        }
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        size: PhysicalSize<u32>,
        scale: f64,
        light: &Lighting,
        level: f32,
    ) {
        let width = (f64::from(light.thickness.logical_pixels()) * scale).round() as f32;
        let band = width.clamp(1.0, (size.width.min(size.height) as f32 * 0.25).max(1.0));
        let [[r, g, b], [x, y, z]] = light
            .palette
            .colors()
            .map(|rgb| rgb.map(|c| f32::from(c) / 255.0));
        let data = [
            size.width as f32,
            size.height as f32,
            band,
            level,
            r,
            g,
            b,
            f32::from(self.format.has_srgb_suffix()),
            x,
            y,
            z,
            0.0,
        ];
        queue.write_buffer(&self.buffer, 0, data.map(f32::to_ne_bytes).as_flattened());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..6, 0..4);
    }
}
