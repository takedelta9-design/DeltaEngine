// Puts finished frames on a window straight from the GPU. The parameter panel is drawn on the CPU (ui.rs) into a small texture over it.
use crate::pipes::Keeps;
use crate::{ui, Gpu};

pub struct Screen {
    surface: wgpu::Surface<'static>,
    cfg: wgpu::SurfaceConfiguration,
    pipe: wgpu::RenderPipeline,
    smp: wgpu::Sampler,
    crop: wgpu::Buffer,
    image: wgpu::TextureView,
    image_size: (u32, u32),
    panel: wgpu::Texture,
    wide: u32, // the panel, in pixels
    bg: crate::view::Bound,
}

fn panel_texture(d: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some("panel"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
fn bind(d: &wgpu::Device, pipe: &wgpu::RenderPipeline, image: &wgpu::TextureView, smp: &wgpu::Sampler, panel: &wgpu::Texture, crop: &wgpu::Buffer) -> crate::view::Bound {
    crate::landmap::bind(&d, &wgpu::BindGroupDescriptor {
        label: Some("show"),
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(image) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(smp) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&panel.create_view(&Default::default())) },
            wgpu::BindGroupEntry { binding: 3, resource: crop.as_entire_binding() },
        ],
    })
}

impl Screen {
    pub fn new(gpu: &Gpu, win: std::sync::Arc<winit::window::Window>, picture: &wgpu::Texture) -> Screen {
        let d = &gpu.device;
        let sz = win.inner_size();
        let surface = gpu.instance.create_surface(win).expect("window surface");
        let caps = surface.get_capabilities(&gpu.adapter);
        let mut cfg = surface.get_default_config(&gpu.adapter, sz.width.max(1), sz.height.max(1)).expect("the GPU cannot draw to this window");
        // plain 8 bit: the shader does the display encoding, so the panel blends the way it was drawn
        cfg.format = *caps.formats.iter().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).expect("no 8 bit window format");
        cfg.present_mode = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate].into_iter().find(|m| caps.present_modes.contains(m)).unwrap_or(wgpu::PresentMode::Fifo);
        surface.configure(d, &cfg);
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("show"), source: wgpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()) });
        let pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("show"),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_show"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_show"), compilation_options: Default::default(), targets: &[Some(cfg.format.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let crop = d.create_buffer(&wgpu::BufferDescriptor { label: Some("crop"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let image = picture.create_view(&Default::default());
        let panel = panel_texture(d, ui::PW as u32, cfg.height);
        let bg = bind(d, &pipe, &image, &smp, &panel, &crop);
        let s = Screen { surface, cfg, pipe, smp, crop, image, image_size: (picture.width(), picture.height()), panel, wide: ui::PW as u32, bg };
        s.set_crop(gpu);
        s
    }
    fn set_crop(&self, gpu: &Gpu) {
        let (w, h) = (self.cfg.width as f32, self.cfg.height as f32);
        let (window, picture) = (w / h, self.image_size.0 as f32 / self.image_size.1 as f32);
        let c = [(window / picture).min(1.0), (picture / window).min(1.0), 1.0 / w, 1.0 / h];
        gpu.queue.write_buffer(&self.crop, 0, bytemuck::cast_slice(&c));
    }
    pub fn set_image(&mut self, gpu: &Gpu, picture: &wgpu::Texture) {
        self.image = picture.create_view(&Default::default());
        self.image_size = (picture.width(), picture.height());
        self.bg = bind(&gpu.device, &self.pipe, &self.image, &self.smp, &self.panel, &self.crop);
        self.set_crop(gpu);
    }
    // true if the window's size changed (the panel has to be drawn again)
    pub fn fit(&mut self, gpu: &Gpu, w: u32, h: u32) -> bool {
        if w == 0 || h == 0 || (w == self.cfg.width && h == self.cfg.height) {
            return false;
        }
        self.cfg.width = w;
        self.cfg.height = h;
        self.surface.configure(&gpu.device, &self.cfg);
        self.panel = panel_texture(&gpu.device, self.wide, h);
        self.bg = bind(&gpu.device, &self.pipe, &self.image, &self.smp, &self.panel, &self.crop);
        self.set_crop(gpu);
        true
    }
    // the panel is this wide from now on; true if it was not
    pub fn widen(&mut self, gpu: &Gpu, wide: usize) -> bool {
        let wide = (wide as u32).max(1);
        if wide == self.wide {
            return false;
        }
        self.wide = wide;
        self.panel = panel_texture(&gpu.device, wide, self.cfg.height);
        self.bg = bind(&gpu.device, &self.pipe, &self.image, &self.smp, &self.panel, &self.crop);
        true
    }
    // the same as set_panel for something nothing shows through: drawn once
    pub fn set_solid(&self, gpu: &Gpu, draw: impl FnOnce(&mut [u32], usize, usize)) {
        let (w, h) = (self.wide as usize, self.cfg.height as usize);
        let mut b = vec![0u32; w * h];
        draw(&mut b, w, h);
        b.iter_mut().for_each(|p| *p |= 0xff00_0000);
        self.put(gpu, &b);
    }
    fn put(&self, gpu: &Gpu, b: &[u32]) {
        gpu.queue.write_texture(
            self.panel.as_image_copy(),
            bytemuck::cast_slice(b),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.wide * 4), rows_per_image: Some(self.cfg.height) },
            wgpu::Extent3d { width: self.wide, height: self.cfg.height, depth_or_array_layers: 1 },
        );
    }
    // draw gets a pixel buffer, its width and its height. It runs over black and over white: the difference gives the panel's transparency
    pub fn set_panel(&self, gpu: &Gpu, mut draw: impl FnMut(&mut [u32], usize, usize)) {
        let (w, h) = (self.wide as usize, self.cfg.height as usize);
        let mut dark = vec![0u32; w * h];
        let mut light = vec![0x00ff_ffffu32; w * h];
        draw(&mut dark, w, h);
        draw(&mut light, w, h);
        for (a, b) in dark.iter_mut().zip(&light) {
            let seen = ((*b >> 8) & 255).saturating_sub((*a >> 8) & 255);
            *a |= (255 - seen) << 24;
        }
        self.put(gpu, &dark);
    }
    pub fn format(&self) -> wgpu::TextureFormat {
        self.cfg.format
    }
    pub fn size(&self) -> (u32, u32) {
        (self.cfg.width, self.cfg.height)
    }
    pub fn image_view(&self) -> &wgpu::TextureView {
        &self.image
    }
    pub fn crop_values(&self) -> [f32; 4] {
        let (w, h) = (self.cfg.width as f32, self.cfg.height as f32);
        let (window, picture) = (w / h, self.image_size.0 as f32 / self.image_size.1 as f32);
        [(window / picture).min(1.0), (picture / window).min(1.0), 1.0 / w, 1.0 / h]
    }
    pub fn show(&self, gpu: &Gpu) {
        use wgpu::CurrentSurfaceTexture as T;
        let frame = match self.surface.get_current_texture() {
            T::Success(f) | T::Suboptimal(f) => f,
            T::Outdated | T::Lost => {
                self.surface.configure(&gpu.device, &self.cfg);
                return;
            }
            _ => return, // minimised or covered: nothing to show this time
        };
        let view = frame.texture.create_view(&Default::default());
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("show"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.pipe);
            p.set_bind_group(0, &self.bg, &[]);
            p.draw(0..3, 0..1);
        }
        gpu.queue.submit(Some(e.finish()));
        gpu.queue.present(frame);
    }
    // Present the world frame and composite the custom GPU SDF UI directly onto the swapchain in one submission.
    pub fn show_with_ui(&self, gpu: &Gpu, ui_gpu: &mut crate::ui_gpu::UiRenderer, quads: &[crate::ui_gpu::UiQuad], need_blur: bool, under: Option<&dyn crate::atlas::Under>) {
        use wgpu::CurrentSurfaceTexture as T;
        let frame = match self.surface.get_current_texture() {
            T::Success(f) | T::Suboptimal(f) => f,
            T::Outdated | T::Lost => {
                self.surface.configure(&gpu.device, &self.cfg);
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&Default::default());
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("show"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.pipe);
            p.set_bind_group(0, &self.bg, &[]);
            p.draw(0..3, 0..1);
            if let Some(m) = under {
                m.draw(gpu, &mut p, self.cfg.width as f32, self.cfg.height as f32);
            }
        }
        ui_gpu.render(gpu, &mut e, &view, self.cfg.width, self.cfg.height, self.crop_values(), quads, need_blur);
        gpu.queue.submit(Some(e.finish()));
        gpu.queue.present(frame);
    }
}
