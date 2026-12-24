// People in the light of the world: daylight.wgsl stands in for the studio's lamps in human.wgsl, and reads the sun, the sky, the bounce
// light volume and the shade of hills and clouds that the rest of the forest is lit by.
use glam::Vec3;

const FROM: &str = "//<lamps>";
const TO: &str = "//</lamps>";
// human.wgsl for the studio as it stands, for the world with the lamps taken out and daylight put in their place
pub fn human(world: bool) -> String {
    let t = include_str!("human.wgsl");
    if !world {
        return t.to_string();
    }
    let a = t.find(FROM).expect("human.wgsl: //<lamps> is missing");
    let b = t.find(TO).expect("human.wgsl: //</lamps> is missing") + TO.len();
    format!("{}{}{}", &t[..a], include_str!("daylight.wgsl"), &t[b..])
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Day {
    pub sun: [f32; 4],
    pub sky: [f32; 4],
    pub gnd: [f32; 4],
    pub cam: [f32; 4],
    pub marks: crate::soak::Marks,
    pub rt: [f32; 4],
}
impl Day {
    pub fn new(sun: [f32; 3], sky: [f32; 3], gnd: [f32; 3], bounce: f32, cam: Vec3, floor: f32, time: f32, frame: u32, rt_on: bool, rt_gi: f32) -> Day {
        Day {
            sun: [sun[0], sun[1], sun[2], floor],
            sky: [sky[0], sky[1], sky[2], time],
            gnd: [gnd[0], gnd[1], gnd[2], bounce],
            cam: [cam.x, cam.y, cam.z, if bounce > 0.0 { 1.0 + (frame % 32) as f32 } else { 0.0 }],
            marks: Default::default(), // Studio::daylight fills them in
            rt: [if rt_on { 1.0 } else { 0.0 }, rt_gi, 0.0, 0.0],
        }
    }
}
// what of the world the shaders look at
pub struct Views<'a> {
    pub up: &'a wgpu::TextureView,
    pub down: &'a wgpu::TextureView,
    pub samp: &'a wgpu::Sampler,
    pub land: &'a wgpu::TextureView,
}

// bindings 4 to 8 of the first group; the studio does not have them
pub fn layout() -> Vec<wgpu::BindGroupLayoutEntry> {
    let s = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let t = |d| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: d, multisampled: false };
    [
        wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        t(wgpu::TextureViewDimension::D3),
        t(wgpu::TextureViewDimension::D3),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        t(wgpu::TextureViewDimension::D2),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: 4 + i as u32, visibility: s, ty, count: None })
    .collect()
}
pub fn entries<'a>(ub: &'a wgpu::Buffer, v: &Views<'a>) -> [wgpu::BindGroupEntry<'a>; 5] {
    use wgpu::BindingResource as R;
    [(4, ub.as_entire_binding()), (5, R::TextureView(v.up)), (6, R::TextureView(v.down)), (7, R::Sampler(v.samp)), (8, R::TextureView(v.land))].map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
}
// one dark texel each, for the passes that only draw depth
pub struct Blank {
    d3: wgpu::TextureView,
    d2: wgpu::TextureView,
    samp: wgpu::Sampler,
}
impl Blank {
    pub fn new(dv: &wgpu::Device) -> Blank {
        let t = |dimension| {
            dv.create_texture(&wgpu::TextureDescriptor {
                label: Some("no daylight"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        Blank { d3: t(wgpu::TextureDimension::D3), d2: t(wgpu::TextureDimension::D2), samp: dv.create_sampler(&Default::default()) }
    }
    pub fn views(&self) -> Views<'_> {
        Views { up: &self.d3, down: &self.d3, samp: &self.samp, land: &self.d2 }
    }
}

// The six cloths side by side: tubes the size of a leg, twisted at the top and squeezed in the middle as a knee does it
fn samples(st: &crate::studio::Studio, at: Vec3, right: Vec3, floor: f32, one_colour: bool, changed: u32) {
    use crate::creator::cloth;
    const A: usize = 64;
    const H: usize = 72;
    let dye = [[0.62, 0.60, 0.56], [0.50, 0.44, 0.33], [0.42, 0.03, 0.06], [0.035, 0.065, 0.15], [0.30, 0.235, 0.16], [0.055, 0.030, 0.018]];
    let fwd = right.cross(Vec3::Y);
    let (mut v, mut ix) = (Vec::new(), Vec::new());
    for m in 0..6 {
        let from = v.len() as u32;
        let (mut rest, mut now, mut rn) = (vec![], vec![], vec![]);
        for h in 0..H {
            let t = h as f32 / (H - 1) as f32;
            // what the squeeze takes away, added up from the bottom
            let less = 0.16 * 0.12 * (1.0 + ((t - 0.40) / 0.12).clamp(-6.0, 6.0).tanh());
            let twist = 0.55 * (t - 0.70).max(0.0) / 0.30;
            for a in 0..A {
                let g = a as f32 / A as f32 * std::f32::consts::TAU;
                let r = 0.085 + 0.02 * t;
                rest.push(Vec3::new(g.sin() * r, t * 0.80, g.cos() * r));
                rn.push(Vec3::new(g.sin(), 0.0, g.cos()));
                let (s, c) = (g + twist).sin_cos();
                let bow = (t - 0.4) * (t - 0.4) * 0.25;
                now.push(at + right * ((m as f32 - 2.5) * 0.25 + s * r) + fwd * (c * r - bow) + Vec3::Y * ((t - less) * 0.80 - 0.4));
            }
        }
        let mut tri = vec![];
        for h in 0..H - 1 {
            for a in 0..A {
                let (p, q) = ((h * A + a) as u32, (h * A + (a + 1) % A) as u32);
                tri.extend([[p, q, p + A as u32], [q, q + A as u32, p + A as u32]]);
            }
        }
        let shell = cloth::Shell::new(rest.len(), tri.clone());
        let n = shell.normals(&now);
        let e = cloth::strain(&rest, &now, &tri, 1.0);
        let c: [f32; 3] = if one_colour { [0.20, 0.16, 0.13] } else { dye[m] };
        for i in 0..rest.len() {
            let (p, q, mut b, bn, edge) = (now[i], n[i], rest[i], rn[i], rest[i].y.min(0.80 - rest[i].y));
            let drop = 0.8 - b.y;
            b.y += floor; // they hang as if cut for the legs
            let side = (i % A) as f32 / A as f32 * std::f32::consts::TAU;
            v.push([
                p.x, p.y, p.z, q.x, q.y, q.z, b.x, b.y, b.z, bn.x, bn.y, bn.z, c[0], c[1], c[2], edge, 0.36, side.cos(), drop, c[0] * 0.5, c[1] * 0.5, c[2] * 0.5, m as f32, 0.0, 0.07, 0.0, 0.22, 0.6, 0.0,
                0.0, 1.0, e[i][0], e[i][1], e[i][2], e[i][3], e[i][4], e[i][5], b.x, b.y, 0.0,
            ]);
        }
        ix.extend(tri.iter().flatten().map(|i| i + from));
    }
    st.hang_samples(&v, &ix, changed);
}

// Pictures to check people by, all in one run: SHOTS="name kind yaw distance sun_height sun_direction fov wet mud;..." (wet and mud: how far up, 0 to 1) with PLAYER=1 still.
// kind: `doll` the mannequin from afar, `face` the head alone (the picture is cut to it, nothing else is written),
// `eyes` only the strip with the eyes, `cloth` the six cloths hanging by themselves, `cloth1` the same in one colour. `run` and `runoff`: she
// runs, with and without the step of trail.rs; the head is cut out, of the rest only a number for its sharpness is told.
// A branch and a stone taken out of the forest: gone where they grew, drawn where they are now, and they stay gone. The camera looks away from the player
fn lift(r: &crate::Renderer, sc: &mut crate::creator::Scene, name: &str, t: f32, max_d: f32) {
    let flat = |p: Vec3| glam::Vec2::new(p.x, p.z);
    let shot = |cam: &crate::Cam, sc: &crate::creator::Scene, what: &str| {
        *r.moved.borrow_mut() = (sc.stage.taken.clone(), sc.stage.grown_now());
        for i in 0..25 {
            r.frame_with(cam, t, true, true, max_d, i == 24, None);
        }
        let f = format!("out/shots/{name}_{what}.png");
        crate::studio::write_png(&f, &r.frame_pixels(), r.w, r.h);
        println!("wrote {f}");
    };
    let pr = r.props.as_ref().unwrap();
    for (what, kinds) in [("branch", [1, 1]), ("stone", [5, 6])] {
        let me = sc.place;
        let ok = |d: &&crate::props::Debris| kinds.contains(&d.kind) && (3.0..10.0).contains(&flat(d.pos).distance(me)) && sc.stage.as_item(d).is_some_and(|i| (0.6..9.0).contains(&i.kind.kg));
        let all = sc.stage.debris.iter().filter(ok).count();
        let Some(d) = sc.stage.debris.iter().filter(ok).min_by(|a, b| flat(a.pos).distance(me).total_cmp(&flat(b.pos).distance(me))).cloned() else { println!("no {what} near"); continue };
        let kg = sc.stage.as_item(&d).unwrap().kind.kg;
        println!("{what}: {:.1} m off, {kg:.1} kg, {:.2} x {:.2} x {:.2} m, slot {}, one of {all}", flat(d.pos).distance(me), d.half.x * 2.0, d.half.y * 2.0, d.half.z * 2.0, d.slot);
        let out = (flat(d.pos) - me).normalize();
        let eye = d.pos - Vec3::new(out.x, 0.0, out.y) * 1.5 + Vec3::Y * 1.25;
        let cam = crate::Cam { pos: eye, fwd: (d.pos + Vec3::Y * 0.15 - eye).normalize() };
        shot(&cam, sc, &format!("{what}_1_before"));
        let i = sc.stage.lift(d.slot, &[]).unwrap();
        shot(&cam, sc, &format!("{what}_2_taken_same_place"));
        let it = &mut sc.stage.items[i];
        it.shown = (d.pos + Vec3::Y * 0.45, glam::Quat::from_rotation_y(0.9) * glam::Quat::from_rotation_z(0.8) * d.rot);
        shot(&cam, sc, &format!("{what}_3_lifted"));
        sc.stage.items[i].place = crate::creator::goods::Place::Back;
        shot(&cam, sc, &format!("{what}_4_packed_away"));
        // far away and back: the cells there are planted anew
        let away = crate::Cam { pos: cam.pos + Vec3::new(700.0, 60.0, 0.0), fwd: cam.fwd };
        for _ in 0..3 {
            r.frame_with(&away, t, true, true, max_d, false, None);
        }
        shot(&cam, sc, &format!("{what}_5_still_gone"));
        let there = |sc: &crate::creator::Scene| sc.stage.debris.iter().any(|o| o.slot == d.slot && flat(o.pos).distance(flat(d.pos)) < 0.2);
        let raw = pr.near_solids(&r.gpu, me, 18.0);
        let n = raw.iter().filter(|o| o.slot == d.slot && flat(o.pos).distance(flat(d.pos)) < 0.2).count();
        sc.stage.found(raw);
        println!("{what}: found there again {n} times, in the list of the player: {}", there(sc));
    }
}
pub fn shots(r: &crate::Renderer, sc: &mut crate::creator::Scene, st: &crate::studio::Studio, list: &str, t: f32, max_d: f32) {
    std::fs::create_dir_all("out/shots").unwrap();
    for shot in list.split(';').filter(|s| !s.trim().is_empty()) {
        let w: Vec<&str> = shot.split_whitespace().collect();
        let n = |i: usize, or: f32| w.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
        let (yaw, dist, el, az, fov) = (n(2, 20.0).to_radians(), n(3, 3.6), n(4, 38.0), n(5, 38.0), n(6, 60.0));
        if w[1] == "lift" {
            lift(r, sc, w[0], t, max_d);
            continue;
        }
        let cloth = w[1].starts_with("cloth");
        st.soak.borrow_mut().set(n(7, 0.0), n(8, 0.0));
        let (face, eyes, run) = (w[1] != "doll" && !cloth, w[1] == "eyes", w[1].starts_with("run"));
        sc.stage.doll = !face;
        {
            let mut p = r.params.borrow_mut();
            for (k, v) in [("sun_elev", el), ("sun_azim", az), ("fov", fov)] {
                p.set(k, v);
            }
            r.sun.set(p.sun_dir());
        }
        let at = if eyes { sc.world_head() + Vec3::Y * 0.025 } else if face { sc.world_head() + Vec3::Y * 0.075 } else { sc.world_hips() + Vec3::Y * 0.1 };
        let mut eye = at + Vec3::new(yaw.sin(), if face { 0.0 } else { 0.18 }, yaw.cos()) * dist;
        eye.y = eye.y.max(crate::ground(eye.x, eye.z) + 0.3);
        let mut cam = crate::Cam { pos: eye, fwd: (at - eye).normalize() };
        st.samples.set(false);
        if cloth {
            samples(st, at, cam.fwd.cross(Vec3::Y).normalize(), sc.rest.floor, w[1] == "cloth1", 1_000_000 + r.taa.n.get());
        }
        if w[1] == "wade" {
            // into the nearest water up to the hips, then out of it and along the bank: what it leaves, in numbers
            let here = sc.place;
            let spots: Vec<(f32, glam::Vec2, f32)> = (0..160_000).map(|i| glam::Vec2::new((i % 400) as f32 - 200.0, (i / 400) as f32 - 200.0)).map(|o| { let (g, l) = crate::world::land(here.x + o.x, here.y + o.y); (o.length(), here + o, l - g) }).collect();
            let find = |lo: f32, hi: f32, from: glam::Vec2| spots.iter().filter(|s| s.2 > lo && s.2 < hi).min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from))).map(|s| s.1);
            let Some(wet) = find(0.75, 1.0, here) else { println!("{}: no water near", w[0]); continue };
            let dry = find(-0.9, -0.3, wet).unwrap_or(here);
            println!("{}: water {:.0} m from here, bank {:.0} m from that", w[0], wet.distance(here), dry.distance(wet));
            let mut now = t;
            for (what, spot, secs, gait) in [("standing in it", wet, 1.0f32, None), ("out, running from the bank", dry, 4.0, Some(1)), ("walking on", here, 60.0, Some(0))] {
                sc.place_world(spot, 0.0);
                for _ in 0..(secs * 60.0) as usize {
                    now += 1.0 / 60.0;
                    let go = if gait.is_some() { (dry - wet).normalize_or(glam::Vec2::Y) } else { glam::Vec2::ZERO };
                    sc.set_world_steer(go, None, gait.unwrap_or(1), (sc.world_hips() + Vec3::new(0.0, 0.8, -3.2), Vec3::Z));
                    sc.step_world(1.0 / 60.0);
                    st.soak.borrow_mut().step(sc, now, st.stood);
                }
                println!("{what} ({secs} s):\n{}", st.soak.borrow().tell());
            }
            sc.place_world(here, 0.0);
            continue;
        }
        if run {
            // the camera goes along beside her, as it does in the game
            r.taa.no_move.set(w[1] == "runoff");
            let off = eye - at;
            for i in 0..90 {
                sc.set_world_steer(glam::Vec2::new(0.0, 1.0), None, 1, (sc.world_hips() + Vec3::new(0.0, 0.8, -3.2), Vec3::Z));
                sc.step_world(1.0 / 60.0);
                let at = sc.world_head() + Vec3::Y * 0.075;
                cam = crate::Cam { pos: at + off, fwd: -off.normalize() };
                r.frame_with(&cam, t + i as f32 / 60.0, true, true, max_d, i == 89, Some((sc, st)));
            }
            r.taa.no_move.set(false);
        } else {
            for i in 0..40 {
                r.frame_with(&cam, t, true, true, max_d, i == 39, Some((sc, st)));
            }
        }
        st.samples.set(false);
        let (px, pw, ph) = (r.frame_pixels(), r.w as usize, r.h as usize);
        if run {
            // how much neighbouring pixels differ down the middle of her: a blurred picture has little of it
            let m = ph as f32 * 0.5 / (fov.to_radians() * 0.5).tan() / dist;
            let l = |x: usize, y: usize| { let p = &px[(y * pw + x) * 4..]; p[0] as f32 * 0.3 + p[1] as f32 * 0.6 + p[2] as f32 * 0.1 };
            let (mut sum, mut n) = (0.0, 0.0);
            for y in ph / 2 + (0.16 * m) as usize..(ph / 2 + (0.75 * m) as usize).min(ph - 2) {
                for x in pw / 2 - (0.08 * m) as usize..pw / 2 + (0.08 * m) as usize {
                    sum += (4.0 * l(x, y) - l(x - 1, y) - l(x + 1, y) - l(x, y - 1) - l(x, y + 1)).abs();
                    n += 1.0;
                }
            }
            println!("{}: sharpness of the clothes {:.3}", w[0], sum / n);
        }
        // half the height and width of what is kept, in pixels
        let per = ph as f32 * 0.5 / (fov.to_radians() * 0.5).tan() / dist;
        let (hw, hh) = if eyes { (((0.055 * per) as usize).min(pw / 2), ((0.025 * per) as usize).min(ph / 2)) } else if face { (((0.15 * per) as usize).min(pw / 2), ((0.17 * per) as usize).min(ph / 2)) } else { (pw / 2, ph / 2) };
        let mut out = Vec::with_capacity(hw * hh * 16);
        for y in ph / 2 - hh..ph / 2 + hh {
            out.extend_from_slice(&px[(y * pw + pw / 2 - hw) * 4..(y * pw + pw / 2 + hw) * 4]);
        }
        crate::studio::write_png(&format!("out/shots/{}.png", w[0]), &out, hw as u32 * 2, hh as u32 * 2);
        println!("out/shots/{}.png {}x{}", w[0], hw * 2, hh * 2);
    }
}

#[cfg(test)]
mod tests {
    // both versions have to read as one shader, with everything that is put behind them
    #[test]
    fn lamps_can_be_swapped() {
        let (studio, world) = (super::human(false), super::human(true));
        assert!(studio.contains("const KEY_C") && !studio.contains("var<uniform> day"));
        assert!(!world.contains("const KEY_C") && world.contains("var<uniform> day"));
        for f in ["fn key_c(", "fn soft(", "fn wet_soft(", "fn edge(", "fn behind(", "fn air_at(", "fn mirror(", "fn mirror_dim(", "fn lamp_dir(", "fn lamp_col(", "fn stage_light(", "fn tick(", "fn soaked(", "fn soaked_hair(", "fn soil("] {
            assert!(studio.contains(f) && world.contains(f), "{f} is missing in one of them");
        }
    }
}
