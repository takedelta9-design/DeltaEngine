// GPU-accelerated custom SDF UI renderer (`wgpu` + `fontdue`).
// Manages a shelf-packed R8Unorm glyph atlas (Regular + SemiBold), 2-pass 1/4-res Kawase frosted-glass blur,
// and single-draw-call instanced SDF rendering into any swapchain or offscreen target.

use crate::pipes::Keeps;
use crate::Gpu;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

const ATLAS_SIZE: u32 = 1024;
const INIT_QUADS: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct UiQuad {
    pub rect: [f32; 4],       // x, y, w, h
    pub clip: [f32; 4],       // x0, y0, x1, y1
    pub radii: [f32; 4],      // tl, tr, br, bl
    pub col0: [f32; 4],       // top fill color (sRGB 0..1)
    pub col1: [f32; 4],       // bottom fill color (sRGB 0..1)
    pub border_col: [f32; 4], // border color (sRGB 0..1)
    pub uv: [f32; 4],         // glyph (u0, v0, u1, v1) or arc (start, sweep, thick, 0)
    pub params: [f32; 4],     // border_w, shadow_blur, glass_strength, kind (0=box, 1=glyph, 2=arc)
}

impl UiQuad {
    pub fn box_rect(rect: [f32; 4], clip: [f32; 4], radius: f32, col: [f32; 4]) -> Self {
        UiQuad {
            rect,
            clip,
            radii: [radius; 4],
            col0: col,
            col1: col,
            border_col: [0.0; 4],
            uv: [0.0; 4],
            params: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlurU {
    texel: [f32; 2],
    radius: f32,
    srgb_out: f32,
}

#[derive(Clone, Default)]
pub(crate) struct FxBuildHasher;
pub(crate) struct FxHasher(u64);
impl std::hash::BuildHasher for FxBuildHasher {
    type Hasher = FxHasher;
    fn build_hasher(&self) -> FxHasher {
        FxHasher(0)
    }
}
impl std::hash::Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0x517cc1b727220a95;
        let mut h = self.0;
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            h = (h.rotate_left(5) ^ u64::from_ne_bytes(c.try_into().unwrap())).wrapping_mul(K);
        }
        for &b in chunks.remainder() {
            h = (h.rotate_left(5) ^ b as u64).wrapping_mul(K);
        }
        self.0 = h;
    }
    fn write_u32(&mut self, i: u32) {
        self.0 = (self.0.rotate_left(5) ^ i as u64).wrapping_mul(0x517cc1b727220a95);
    }
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x517cc1b727220a95);
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct UiGlobals {
    screen: [f32; 2],
    inv_screen: [f32; 2],
    crop: [f32; 4],
}

#[derive(Clone, Copy)]
struct GlyphEntry {
    uv: [f32; 4],
    w: f32,
    h: f32,
    xmin: f32,
    ymin: f32,
    advance: f32,
}

// the first one that is there; the last ones are those of Linux
pub const FONTS: [&str; 5] = ["C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf", "C:/Windows/Fonts/consola.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"];
const BOLD: [&str; 5] = ["C:/Windows/Fonts/seguisb.ttf", "C:/Windows/Fonts/segoeuib.ttf", "C:/Windows/Fonts/arialbd.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"];

struct GlyphAtlas {
    fonts: [Option<fontdue::Font>; 2], // 0 = Regular, 1 = SemiBold
    map: HashMap<(char, u16, u8), GlyphEntry, FxBuildHasher>,
    pixels: Vec<u8>,
    tex: wgpu::Texture,
    view: wgpu::TextureView,
    pen_x: u32,
    pen_y: u32,
    row_h: u32,
    dirty_y0: u32,
    dirty_y1: u32,
}

impl GlyphAtlas {
    fn new(device: &wgpu::Device) -> Self {
        let load = |paths: &[&str]| {
            paths
                .iter()
                .find_map(|p| std::fs::read(p).ok())
                .and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok())
        };
        let regular = load(&FONTS);
        let bold = load(&BOLD);
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui glyph atlas"),
            size: wgpu::Extent3d { width: ATLAS_SIZE, height: ATLAS_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        GlyphAtlas {
            fonts: [regular, bold],
            map: HashMap::with_hasher(FxBuildHasher),
            pixels: vec![0u8; (ATLAS_SIZE * ATLAS_SIZE) as usize],
            tex,
            view,
            pen_x: 2,
            pen_y: 2,
            row_h: 0,
            dirty_y0: ATLAS_SIZE,
            dirty_y1: 0,
        }
    }

    fn font(&self, bold: bool) -> Option<&fontdue::Font> {
        if bold {
            self.fonts[1].as_ref().or(self.fonts[0].as_ref())
        } else {
            self.fonts[0].as_ref()
        }
    }

    fn glyph_key(&mut self, ch: char, size_key: u16, style_key: u8) -> Option<GlyphEntry> {
        let key = (ch, size_key, style_key);
        if let Some(&e) = self.map.get(&key) {
            return Some(e);
        }
        let font = self.font(style_key != 0)?;
        let (m, bm) = font.rasterize(ch, size_key as f32);
        let (gw, gh) = (m.width as u32, m.height as u32);
        let mut uv = [0.0f32; 4];
        if gw > 0 && gh > 0 {
            if self.pen_x + gw + 2 > ATLAS_SIZE {
                self.pen_x = 2;
                self.pen_y += self.row_h + 2;
                self.row_h = 0;
            }
            if self.pen_y + gh + 2 > ATLAS_SIZE {
                // Atlas full: reset shelf cleanly (rare)
                self.map.clear();
                self.pixels.fill(0);
                self.pen_x = 2;
                self.pen_y = 2;
                self.row_h = 0;
                self.dirty_y0 = 0;
                self.dirty_y1 = ATLAS_SIZE;
            }
            let (ox, oy) = (self.pen_x, self.pen_y);
            for y in 0..gh {
                let dst = ((oy + y) * ATLAS_SIZE + ox) as usize;
                let src = (y * gw) as usize;
                self.pixels[dst..dst + gw as usize].copy_from_slice(&bm[src..src + gw as usize]);
            }
            let inv = 1.0 / ATLAS_SIZE as f32;
            uv = [ox as f32 * inv, oy as f32 * inv, (ox + gw) as f32 * inv, (oy + gh) as f32 * inv];
            self.dirty_y0 = self.dirty_y0.min(oy);
            self.dirty_y1 = self.dirty_y1.max(oy + gh);
            self.pen_x += gw + 2;
            self.row_h = self.row_h.max(gh);
        }
        let entry = GlyphEntry {
            uv,
            w: gw as f32,
            h: gh as f32,
            xmin: m.xmin as f32,
            ymin: m.ymin as f32,
            advance: m.advance_width,
        };
        self.map.insert(key, entry);
        Some(entry)
    }

    fn flush(&mut self, queue: &wgpu::Queue) {
        if self.dirty_y0 >= self.dirty_y1 {
            return;
        }
        let y0 = self.dirty_y0;
        let rows = (self.dirty_y1 - y0).min(ATLAS_SIZE - y0);
        let start = (y0 * ATLAS_SIZE) as usize;
        let end = ((y0 + rows) * ATLAS_SIZE) as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &self.pixels[start..end],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ATLAS_SIZE), rows_per_image: Some(rows) },
            wgpu::Extent3d { width: ATLAS_SIZE, height: rows, depth_or_array_layers: 1 },
        );
        self.dirty_y0 = ATLAS_SIZE;
        self.dirty_y1 = 0;
    }
}

pub struct UiRenderer {
    atlas: GlyphAtlas,
    smp: wgpu::Sampler,
    blur_pipe: wgpu::RenderPipeline,
    blur_views: [wgpu::TextureView; 2],
    blur_bgs: [wgpu::BindGroup; 2],
    blur_size: (u32, u32),
    ui_pipe: wgpu::RenderPipeline,
    ui_bgl: wgpu::BindGroupLayout,
    globals_buf: wgpu::Buffer,
    last_globals: Option<UiGlobals>,
    quads_buf: wgpu::Buffer,
    quads_cap: usize,
    ui_bg: wgpu::BindGroup,
    fg_scratch: Vec<UiQuad>,
}

impl UiRenderer {
    pub fn new(gpu: &Gpu, target_format: wgpu::TextureFormat, world_view: &wgpu::TextureView, world_size: (u32, u32)) -> Self {
        let d = &gpu.device;
        let atlas = GlyphAtlas::new(d);
        let smp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui_sdf"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ui_sdf.wgsl").into()),
        });

        // 1/4-res Kawase frosted glass backdrop blur textures
        let bw = (world_size.0 / 4).max(64);
        let bh = (world_size.1 / 4).max(64);
        let mk_blur_tex = |label: &str| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let blur_views = [mk_blur_tex("ui blur a"), mk_blur_tex("ui blur b")];
        let blur_pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("ui blur"),
            layout: None,
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_blur"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let blur_bgl = blur_pipe.get_bind_group_layout(0);
        let mk_blur_bg = |src: &wgpu::TextureView, texel: [f32; 2], radius: f32, srgb_out: f32| {
            let ub = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ui blur u"),
                contents: bytemuck::bytes_of(&BlurU { texel, radius, srgb_out }),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ui blur bg"),
                layout: &blur_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&smp) },
                    wgpu::BindGroupEntry { binding: 2, resource: ub.as_entire_binding() },
                ],
            })
        };
        let blur_bgs = [
            mk_blur_bg(world_view, [1.0 / world_size.0.max(1) as f32, 1.0 / world_size.1.max(1) as f32], 3.2, 1.0),
            mk_blur_bg(&blur_views[0], [1.0 / bw as f32, 1.0 / bh as f32], 2.2, 0.0),
        ];

        // Main instanced SDF UI pipeline
        let ui_pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("ui sdf"),
            layout: None,
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_ui"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ui"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let ui_bgl = ui_pipe.get_bind_group_layout(0);
        let globals_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui globals"),
            size: std::mem::size_of::<UiGlobals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let quads_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui quads"),
            size: (INIT_QUADS * std::mem::size_of::<UiQuad>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_bg = Self::make_ui_bg(d, &ui_bgl, &globals_buf, &quads_buf, &atlas.view, &blur_views[1], &smp);
        UiRenderer {
            atlas,
            smp,
            blur_pipe,
            blur_views,
            blur_bgs,
            blur_size: (bw, bh),
            ui_pipe,
            ui_bgl,
            globals_buf,
            last_globals: None,
            quads_buf,
            quads_cap: INIT_QUADS,
            ui_bg,
            fg_scratch: Vec::new(),
        }
    }

    fn make_ui_bg(
        d: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        globals: &wgpu::Buffer,
        quads: &wgpu::Buffer,
        atlas: &wgpu::TextureView,
        backdrop: &wgpu::TextureView,
        smp: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui sdf bg"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: quads.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(atlas) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(backdrop) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(smp) },
            ],
        })
    }

    pub fn measure_text(&mut self, text: &str, px: f32, bold: bool) -> (f32, f32) {
        let mut w = 0.0f32;
        let size_key = (px.round().clamp(8.0, 64.0)) as u16;
        let style_key = u8::from(bold);
        for ch in text.chars() {
            if let Some(g) = self.atlas.glyph_key(ch, size_key, style_key) {
                w += g.advance;
            }
        }
        (w, px * 1.15)
    }

    /// Push glyph quads with top-left baseline at `(x, y)` (visually vertically centered on `px`). Returns advance width.
    pub fn push_text(&mut self, quads: &mut Vec<UiQuad>, x: f32, y: f32, px: f32, bold: bool, text: &str, col: [f32; 4], clip: [f32; 4]) -> f32 {
        let mut pen = x;
        let baseline = y + px * 0.84;
        let size_key = (px.round().clamp(8.0, 64.0)) as u16;
        let style_key = u8::from(bold);
        for ch in text.chars() {
            let Some(g) = self.atlas.glyph_key(ch, size_key, style_key) else { continue };
            if g.w > 0.0 && g.h > 0.0 {
                let gx = (pen + g.xmin).round();
                let gy = (baseline - g.ymin - g.h).round();
                quads.push(UiQuad {
                    rect: [gx, gy, g.w, g.h],
                    clip,
                    radii: [0.0; 4],
                    col0: col,
                    col1: col,
                    border_col: [0.0; 4],
                    uv: g.uv,
                    params: [0.0, 0.0, 0.0, 1.0],
                });
            }
            pen += g.advance;
        }
        pen - x
    }

    /// Push shadowed text with a single glyph-atlas lookup per char, keeping all shadow quads beneath foreground quads.
    #[allow(clippy::too_many_arguments)]
    pub fn push_text_shadow(&mut self, quads: &mut Vec<UiQuad>, x: f32, y: f32, px: f32, bold: bool, text: &str, col: [f32; 4], sh: [f32; 4], clip: [f32; 4]) -> f32 {
        let mut pen = x;
        let baseline = y + px * 0.84;
        let size_key = (px.round().clamp(8.0, 64.0)) as u16;
        let style_key = u8::from(bold);
        self.fg_scratch.clear();
        for ch in text.chars() {
            let Some(g) = self.atlas.glyph_key(ch, size_key, style_key) else { continue };
            if g.w > 0.0 && g.h > 0.0 {
                let gx = (pen + g.xmin).round();
                let gy = (baseline - g.ymin - g.h).round();
                quads.push(UiQuad {
                    rect: [gx + 1.0, gy + 1.0, g.w, g.h],
                    clip,
                    radii: [0.0; 4],
                    col0: sh,
                    col1: sh,
                    border_col: [0.0; 4],
                    uv: g.uv,
                    params: [0.0, 0.0, 0.0, 1.0],
                });
                self.fg_scratch.push(UiQuad {
                    rect: [gx, gy, g.w, g.h],
                    clip,
                    radii: [0.0; 4],
                    col0: col,
                    col1: col,
                    border_col: [0.0; 4],
                    uv: g.uv,
                    params: [0.0, 0.0, 0.0, 1.0],
                });
            }
            pen += g.advance;
        }
        quads.extend_from_slice(&self.fg_scratch);
        pen - x
    }

    pub fn render(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        screen_w: u32,
        screen_h: u32,
        crop: [f32; 4],
        quads: &[UiQuad],
        need_blur: bool,
    ) {
        if quads.is_empty() {
            return;
        }
        self.atlas.flush(&gpu.queue);
        if quads.len() > self.quads_cap {
            self.quads_cap = quads.len().next_power_of_two().max(INIT_QUADS);
            self.quads_buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ui quads"),
                size: (self.quads_cap * std::mem::size_of::<UiQuad>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.ui_bg = Self::make_ui_bg(&gpu.device, &self.ui_bgl, &self.globals_buf, &self.quads_buf, &self.atlas.view, &self.blur_views[1], &self.smp);
        }
        let g = UiGlobals {
            screen: [screen_w as f32, screen_h as f32],
            inv_screen: [1.0 / screen_w.max(1) as f32, 1.0 / screen_h.max(1) as f32],
            crop,
        };
        if self.last_globals != Some(g) {
            gpu.queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&g));
            self.last_globals = Some(g);
        }
        gpu.queue.write_buffer(&self.quads_buf, 0, bytemuck::cast_slice(quads));

        if need_blur {
            let (inv_w, inv_h) = (g.inv_screen[0], g.inv_screen[1]);
            let (mut gu0, mut gv0, mut gu1, mut gv1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for q in quads {
                if q.params[2] <= 0.001 {
                    continue;
                }
                let rx0 = q.rect[0].max(q.clip[0]);
                let ry0 = q.rect[1].max(q.clip[1]);
                let rx1 = (q.rect[0] + q.rect[2]).min(q.clip[2]);
                let ry1 = (q.rect[1] + q.rect[3]).min(q.clip[3]);
                if rx1 <= rx0 || ry1 <= ry0 {
                    continue;
                }
                let u0 = ((rx0 * inv_w - 0.5) * crop[0] + 0.5).clamp(0.0, 1.0);
                let v0 = ((ry0 * inv_h - 0.5) * crop[1] + 0.5).clamp(0.0, 1.0);
                let u1 = ((rx1 * inv_w - 0.5) * crop[0] + 0.5).clamp(0.0, 1.0);
                let v1 = ((ry1 * inv_h - 0.5) * crop[1] + 0.5).clamp(0.0, 1.0);
                gu0 = gu0.min(u0.min(u1));
                gv0 = gv0.min(v0.min(v1));
                gu1 = gu1.max(u0.max(u1));
                gv1 = gv1.max(v0.max(v1));
            }
            if gu0 < gu1 && gv0 < gv1 {
                let (bw_f, bh_f) = (self.blur_size.0 as f32, self.blur_size.1 as f32);
                for i in 0..2 {
                    let m = if i == 0 { 8.0 } else { 2.0 };
                    let sx0 = (gu0 * bw_f - m).floor().clamp(0.0, bw_f) as u32;
                    let sy0 = (gv0 * bh_f - m).floor().clamp(0.0, bh_f) as u32;
                    let sx1 = (gu1 * bw_f + m).ceil().clamp(0.0, bw_f) as u32;
                    let sy1 = (gv1 * bh_f + m).ceil().clamp(0.0, bh_f) as u32;
                    if sx1 <= sx0 || sy1 <= sy0 {
                        continue;
                    }
                    let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("ui blur"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &self.blur_views[i],
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    p.set_scissor_rect(sx0, sy0, sx1 - sx0, sy1 - sy0);
                    p.set_pipeline(&self.blur_pipe);
                    p.set_bind_group(0, &self.blur_bgs[i], &[]);
                    p.draw(0..3, 0..1);
                }
            }
        }

        let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui sdf"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.ui_pipe);
        p.set_bind_group(0, &self.ui_bg, &[]);
        p.draw(0..6, 0..quads.len() as u32);
    }
}
