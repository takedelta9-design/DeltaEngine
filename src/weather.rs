// The weather of a place: how often it rains follows from the rain the world simulation worked out for it (landmap: mm a year). Clouds
// close before the rain and open after it, the ground soaks in a minute and dries in some more.
use crate::pipes::Keeps;
use super::*;

#[derive(Clone, Copy, Default, Debug)]
pub struct Weather {
    pub on: bool,
    pub rain: f32,  // 0..1 now
    pub cloud: f32, // 0..1 how closed the sky is over its usual state
    pub wet: f32,   // the ground
    pub river: f32, // 0..1 how far rivers and lakes have risen
}
fn noise(x: f32, seed: f32) -> f32 {
    let h = |i: f32| ((i * 127.1 + seed * 311.7).sin() * 43758.547).rem_euclid(1.0);
    let (i, f) = (x.floor(), x.rem_euclid(1.0));
    let u = f * f * (3.0 - 2.0 * f);
    h(i) + (h(i + 1.0) - h(i)) * u
}
impl Weather {
    // hours: the time of the world; mm: rain in a year at the place; cold: rain falls as snow there
    pub fn step(&mut self, dt: f32, hours: f32, mm: f32, cold: bool) {
        self.on = true;
        // fronts pass every day or two; in a rainy country more of them bring something
        let front = 0.65 * noise(hours / 17.0, 3.0) + 0.35 * noise(hours / 5.3, 7.0);
        let share = (mm / 5200.0).clamp(0.01, 0.42);
        let edge = 0.80 - share * 0.85;
        let sky = ((front - edge + 0.16) / 0.16).clamp(0.0, 1.0);
        let fall = ((front - edge) / 0.14).clamp(0.0, 1.0) * (0.55 + 0.45 * noise(hours / 0.35, 11.0));
        self.ease(dt, if cold { 0.0 } else { fall }, sky);
    }
    pub fn ease(&mut self, dt: f32, rain: f32, cloud: f32) {
        self.on = true;
        self.cloud += (cloud - self.cloud) * (1.0 - (-dt / 8.0).exp());
        self.rain += (rain * ((self.cloud - 0.6) / 0.3).clamp(0.0, 1.0) - self.rain) * (1.0 - (-dt / 5.0).exp());
        let to = (self.rain * 1.6).min(1.0);
        self.wet += (to - self.wet) * (1.0 - (-dt / if to > self.wet { 14.0 } else { 90.0 }).exp());
        // the rain of a whole valley comes down its river: later than the rain, and it takes long to run off
        let to = (self.rain * 1.4).min(1.0) * self.wet;
        self.river += (to - self.river) * (1.0 - (-dt / if to > self.river { 28.0 } else { 150.0 }).exp());
        world::set_rise(self.river);
    }
    // what it does to the settings a picture is made with
    pub fn onto(&self, p: &mut Params) {
        if !self.on {
            return;
        }
        let c = self.cloud;
        let ex = p.get("exposure") + 1.15;
        let sun = p.get("sun_power") * p_sun(c);
        let mut to = |k: &str, v: f32, s: f32| { let a = p.get(k); if let Some(i) = params::index(k) { p.v[i] = a + (v - a) * s } };
        to("cloud_cover", 1.35, c);
        to("cloud_vol", 1.7, c * 0.8);
        to("cloud_shadow", 1.0, c);
        // under a closed sky there is no sun, only a soft light from everywhere
        to("sun_power", sun, 1.0);
        to("haze", 3.6, self.rain);
        to("wetness", 1.0, self.wet);
        // the eye opens under a dark sky
        to("exposure", ex, c);
        to("sky_power", 1.35, c);
        to("saturation", 0.86, c * 0.8);
    }
}
fn p_sun(c: f32) -> f32 {
    1.0 - 0.72 * c
}

// The houses no drop falls into, as rain.wgsl reads them: first how many, then two rows for each (the eye as the house counts places, and
// the way of its long side; its half size, eave and ridge)
const HOUSES: usize = 32;
const HOUSES_WITHIN: f32 = 35.0; // the far drops reach 23 m each way
fn roof_rows(near: &[towns::Solid], eye: glam::DVec2) -> Vec<[f32; 4]> {
    let mut rows = vec![[0.0f32; 4]];
    for s in near.iter().filter(|s| s.inner.is_some()).take(HOUSES) {
        let q = s.mine(eye);
        rows.push([q.x, q.y, s.along.x, s.along.y]);
        rows.push([s.half.x, s.half.y, s.eave, s.ridge]);
    }
    rows[0][0] = (rows.len() / 2) as f32;
    rows
}
#[cfg(test)]
mod roof_tests {
    use super::*;
    use glam::{DVec2, Vec2};
    // what rain.wgsl works out from the rows is the place in the house that the house itself names
    #[test]
    fn roofs_as_the_shader_reads_them() {
        let along = Vec2::new(0.6, 0.8);
        let inner = crate::houses::Inside { half: Vec2::new(5.0, 3.0), storeys: 1, high: 2.6, deep: 0.3, key: 0, trade: crate::houses::HOME, seed: 1, facts: Default::default() };
        let house = towns::Solid { at: DVec2::new(1000.0, -2000.0), along, half: Vec2::new(5.0, 3.0), foot: 10.0, eave: 13.0, ridge: 15.0, hip: 0.0, rise: 0.0, deck: false, paint: [0.0; 3], cover: [0.0; 3], k: 0, inner: Some(inner), shop: towns::NO_SHOP };
        let shed = towns::Solid { inner: None, ..house };
        let eye = DVec2::new(1004.0, -1991.0);
        let rows = roof_rows(&[shed, house], eye);
        assert_eq!((rows.len(), rows[0][0]), (3, 1.0));
        let (a, b) = (rows[1], rows[2]);
        let dw = Vec2::new(-3.0, -7.0); // a drop, from the eye
        let q = Vec2::new(a[0] + dw.x * a[2] + dw.y * a[3], a[1] - dw.x * a[3] + dw.y * a[2]);
        assert!(q.distance(house.mine(eye + dw.as_dvec2())) < 1.0e-4, "{q}");
        assert_eq!(b, [5.0, 3.0, 13.0, 15.0]);
    }
}
pub struct Rain {
    roofs: wgpu::Buffer,
    drops: (wgpu::RenderPipeline, crate::view::Bound),
    hits: (wgpu::RenderPipeline, crate::view::Bound),
}
impl Rain {
    pub fn new(gpu: &Gpu, fmt: wgpu::TextureFormat, depth: &wgpu::TextureView, shared: &[wgpu::BindGroupEntry]) -> Rain {
        let d = &gpu.device;
        let module = shader(gpu, "rain", include_str!("rain.wgsl"));
        let roofs = d.create_buffer(&wgpu::BufferDescriptor { label: Some("rain roofs"), size: 16 * (1 + 2 * HOUSES as u64), usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let pipe = |vs: &str| {
            let p = d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some("rain"),
                layout: None,
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_rain"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            });
            let b = landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("rain"), layout: &p.get_bind_group_layout(0), entries: &[shared, &[wgpu::BindGroupEntry { binding: 112, resource: wgpu::BindingResource::TextureView(depth) }, wgpu::BindGroupEntry { binding: 113, resource: roofs.as_entire_binding() }]].concat() });
            (p, b)
        };
        let (drops, hits) = (pipe("vs_rain"), pipe("vs_splash"));
        Rain { roofs, drops, hits }
    }
    // the houses around the eye (a place as the simulation counts it), for the frame that is drawn next
    pub fn keep_out(&self, q: &wgpu::Queue, eye: glam::DVec2) {
        q.write_buffer(&self.roofs, 0, bytemuck::cast_slice(&roof_rows(&towns::near(eye, HOUSES_WITHIN), eye)));
    }
    // over the finished picture: smoothing over time would wipe drops away
    pub fn draw(&self, e: &mut wgpu::CommandEncoder, to: &wgpu::TextureView, rain: f32) {
        if rain < 0.01 {
            return;
        }
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.hits.0);
        p.set_bind_group(0, &self.hits.1, &[]);
        p.draw(0..12, 0..3600);
        p.set_pipeline(&self.drops.0);
        p.set_bind_group(0, &self.drops.1, &[]);
        p.draw(0..6, 0..16000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the setting is the sun of a clear day: clouds take a share of it, they do not put their own in its place
    #[test]
    fn clouds_dim_the_sun_that_is_set() {
        for set in [0.0, 1.0, 2.5] {
            for (cloud, share) in [(0.0, 1.0), (0.5, 0.64), (1.0, 0.28)] {
                let mut p = Params::default();
                p.set("sun_power", set);
                Weather { on: true, cloud, ..Default::default() }.onto(&mut p);
                assert!((p.get("sun_power") - set * share).abs() < 1.0e-5, "set {set}, cloud {cloud}: {}", p.get("sun_power"));
            }
        }
    }
}
