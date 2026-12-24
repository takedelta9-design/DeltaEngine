//! The two test pieces of the creator: a square sheet let fall over the person (J) and a skirt cut as a ring sector, held at the waist (K).
//! L changes the stuff. `--cloth sheet|skirt|both --fabric silk|cotton|denim` for stills and videos.
use super::*;
use crate::creator::Scene;

// a grid of nx by ny points; round: the last column is sewn to the first. flat: where each lies on the pattern
pub fn grid(nx: usize, ny: usize, round: bool, flat: impl Fn(usize, usize) -> Vec2, place: impl Fn(usize, usize) -> Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<[Vec2; 3]>) {
    let pos = (0..ny).flat_map(|j| (0..nx).map(move |i| (i, j))).map(|(i, j)| place(i, j)).collect();
    let (mut tris, mut uv) = (vec![], vec![]);
    let cols = if round { nx } else { nx - 1 };
    for j in 0..ny - 1 {
        for i in 0..cols {
            let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            // (the diagonals the other way every other time, so it folds no easier one way than the other)
            let halves = if (i + j) % 2 == 0 { [[0, 1, 2], [0, 2, 3]] } else { [[0, 1, 3], [1, 2, 3]] };
            for h in halves {
                tris.push(h.map(|k| (q[k].1 * nx + q[k].0 % nx) as u32));
                uv.push(h.map(|k| flat(q[k].0, q[k].1)));
            }
        }
    }
    (pos, tris, uv)
}

const SKIN: f32 = 0.006; // how far cloth lies off the skin (cloth.wgsl)

// a point that stays on the skin
#[derive(Clone, Copy)]
struct Grip {
    tri: u32,
    share: Vec3,
    off: f32,
}
struct Piece {
    sim: gpu::Sim,
    grips: Vec<Grip>, // as the pins of the cloth
    held: Vec<Vec3>,  // where they are
    stuff: usize,
}

#[derive(Default)]
pub struct Rack {
    pub sheet: bool, // wanted: it is made at the next step
    pub skirt: bool,
    pub stuff: usize,
    on: [Option<Box<Piece>>; 2],
    tris: Vec<[u32; 3]>, // of the body
    was: Vec<Vec3>,
    hips: Vec3,
    pub card: Option<(wgpu::Device, wgpu::Queue)>, // the creator's: the cloth is worked out there
}

impl Rack {
    pub fn new() -> Rack {
        Rack { stuff: 1, ..Default::default() }
    }
    pub fn any(&self) -> bool {
        self.sheet || self.skirt
    }
    // for stills and videos
    pub fn ask(&mut self, what: &str, stuff: Option<&str>) {
        self.sheet = matches!(what, "sheet" | "both");
        self.skirt = matches!(what, "skirt" | "both");
        if let Some(i) = stuff.and_then(fabric) {
            self.stuff = i;
        }
    }
    pub fn said(&self) -> String {
        let on = [(self.sheet, "sheet"), (self.skirt, "skirt")].iter().filter(|p| p.0).map(|p| p.1).collect::<Vec<_>>().join(" + ");
        format!("cloth: {} in {}   J sheet  K skirt  L stuff", if on.is_empty() { "nothing" } else { &on }, FABRICS[self.stuff].name)
    }
    // the pieces as the card drew them: points, triangles, places a picture ago, how many indices
    pub fn drawn(&self) -> [Option<(&wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, u32)>; 2] {
        self.on.each_ref().map(|p| p.as_ref().map(|p| (&p.sim.verts, &p.sim.index, &p.sim.old, p.sim.indices)))
    }
}

pub fn step(s: &mut Scene, dt: f32) {
    let mut r = std::mem::take(&mut s.atelier);
    if !r.any() || r.card.is_none() {
        r.on = Default::default();
        r.was.clear();
    } else if dt > 0.0 {
        let (dv, q) = r.card.clone().unwrap();
        if r.tris.is_empty() {
            r.tris = s.d.face.iter().flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).collect();
        }
        // put somewhere else at once, or another body: everything is put on afresh
        let hips = s.pose.t[s.d.bone("root")];
        if r.was.len() != s.body.len() || (hips - r.hips).length() > 0.4 {
            r.was = s.body.clone();
            r.on = Default::default();
        }
        r.hips = hips;
        let out = normals(&s.body, &r.tris);
        // (s.floor is not a height: it says whether the floor with the lines is drawn)
        let floor = s.stage.ground(s.place, s.act.ground(), 0.3);
        let around = Around {
            floor,
            block: s.touches().block.map(|b| Block { at: b.at + Vec3::Y * (floor - s.floor), way: b.way, span: b.span, half: b.half }),
        };
        for k in 0..2 {
            if ![r.sheet, r.skirt][k] || r.on[k].as_ref().is_some_and(|p| p.stuff != r.stuff) {
                r.on[k] = None;
            }
            if ![r.sheet, r.skirt][k] {
                continue;
            }
            if r.on[k].is_none() {
                let (cloth, grips) = if k == 0 { (sheet(s), vec![]) } else { skirt(s, &r.tris, &out) };
                let sim = gpu::Sim::new(&dv, &cloth, &FABRICS[r.stuff], s.body.len());
                let held = cloth.pins.iter().map(|p| p.1).collect();
                r.on[k] = Some(Box::new(Piece { sim, grips, held, stuff: r.stuff }));
            }
            let p = r.on[k].as_mut().unwrap();
            for (held, g) in p.held.iter_mut().zip(&p.grips) {
                let v = r.tris[g.tri as usize].map(|v| v as usize);
                let at = s.body[v[0]] * g.share.x + s.body[v[1]] * g.share.y + s.body[v[2]] * g.share.z;
                let n = out[v[0]] * g.share.x + out[v[1]] * g.share.y + out[v[2]] * g.share.z;
                *held = at + n.normalize_or(Vec3::Y) * g.off;
            }
            let body = Body { was: &r.was, now: &s.body, tris: &r.tris };
            p.sim.step(&dv, &q, dt, &FABRICS[p.stuff], &body, &around, &p.held);
        }
        r.was.clone_from(&s.body);
    }
    s.atelier = r;
}

fn sheet(s: &Scene) -> Cloth {
    let (size, n) = (1.3f32, 61usize);
    let head = s.pose.t[s.d.bone("head")];
    let top = s.body.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let turn = glam::Quat::from_rotation_y(0.5);
    let (pos, tris, uv) = grid(n, n, false, |i, j| Vec2::new(i as f32, j as f32) * (size / (n - 1) as f32), |i, j| {
        let q = Vec3::new(i as f32 / (n - 1) as f32 - 0.5, 0.0, j as f32 / (n - 1) as f32 - 0.5) * size;
        Vec3::new(head.x, top + 0.07, head.z) + turn * q
    });
    Cloth::new(pos, tris, uv)
}

// A skirt from one piece: part of a ring, its inner edge as long as the waist is round, sewn down one side
fn skirt(s: &Scene, tris: &[[u32; 3]], out: &[Vec3]) -> (Cloth, Vec<Grip>) {
    const ROUND: usize = 84;
    const DOWN: usize = 33;
    let (long, flare) = (0.60f32, 1.5f32); // how long, and how much wider the hem is than the waist
    // the waist on the body as modelled: how far out the skin is at that height, all round
    let root = s.d.bone("root");
    let high = s.rest.j[s.d.bone("spine04")].y + 0.025;
    let mid = Vec2::new(0.0, s.rest.j[s.d.bone("spine04")].z);
    // (not the arms, which hang beside it)
    let trunk: Vec<bool> = (0..s.d.nb).map(|v| { let n = &s.d.bones[s.d.bone_of(v)].name; !["shoulder", "upperarm", "lowerarm", "wrist", "finger", "metacarpal"].iter().any(|p| n.starts_with(p)) }).collect();
    let rest = &s.rest.p;
    // where the trunk's triangles cross that height
    let mut cut: Vec<Vec3> = vec![];
    for t in tris.iter().filter(|t| t.iter().all(|v| trunk[*v as usize])) {
        for k in 0..3 {
            let (a, b) = (rest[t[k] as usize], rest[t[(k + 1) % 3] as usize]);
            if (a.y - high) * (b.y - high) < 0.0 {
                cut.push(a.lerp(b, (high - a.y) / (b.y - a.y)));
            }
        }
    }
    let angle = |i: usize| std::f32::consts::TAU * i as f32 / ROUND as f32;
    let dir = |i: usize| Vec2::new(angle(i).sin(), angle(i).cos());
    let mut radius: Vec<f32> = (0..ROUND).map(|i| cut.iter().filter_map(|p| { let q = Vec2::new(p.x, p.z) - mid; (q.normalize_or_zero().dot(dir(i)) > 0.995).then(|| q.length()) }).fold(0.0, f32::max)).collect();
    for _ in 0..3 {
        let was = radius.clone();
        for i in 0..ROUND {
            let (a, b) = (was[(i + ROUND - 1) % ROUND], was[(i + 1) % ROUND]);
            radius[i] = if was[i] > 0.0 { (was[i] + 0.25 * (a + b - 2.0 * was[i]).max(0.0)).max(was[i]) } else { (a + b) * 0.5 };
        }
    }
    let ring: Vec<Vec3> = (0..ROUND).map(|i| { let q = mid + dir(i) * (radius[i] + 0.007); Vec3::new(q.x, high, q.y) }).collect();
    let mut along = vec![0.0f32];
    for i in 0..ROUND {
        along.push(along[i] + ring[i].distance(ring[(i + 1) % ROUND]));
    }
    let waist = along[ROUND];
    let spread = waist * flare / long; // the angle of the sector
    let inner = waist / spread;
    let drop = |j: usize| long * j as f32 / (DOWN - 1) as f32;
    let flat = |i: usize, j: usize| {
        let a = spread * along[i] / waist;
        Vec2::new(a.sin(), a.cos()) * (inner + drop(j))
    };
    // every point of the waist is held where the skin nearest it goes
    let grips: Vec<Grip> = ring
        .iter()
        .map(|p| {
            let (mut best, mut grip) = (f32::MAX, Grip { tri: 0, share: Vec3::X, off: 0.0 });
            for (k, t) in tris.iter().enumerate().filter(|(_, t)| t.iter().all(|v| trunk[*v as usize])) {
                let [a, b, c] = t.map(|v| rest[v as usize]);
                let (q, share) = closest(*p, a, b, c);
                let d = q.distance(*p);
                if d < best {
                    best = d;
                    grip = Grip { tri: k as u32, share, off: d.max(SKIN + 0.001) };
                }
            }
            grip
        })
        .collect();
    let held: Vec<Vec3> = grips
        .iter()
        .map(|g| {
            let v = tris[g.tri as usize].map(|v| v as usize);
            let at = s.body[v[0]] * g.share.x + s.body[v[1]] * g.share.y + s.body[v[2]] * g.share.z;
            at + (out[v[0]] * g.share.x + out[v[1]] * g.share.y + out[v[2]] * g.share.z).normalize_or(Vec3::Y) * g.off
        })
        .collect();
    // begun as a cone round the legs, turned as the hips are
    let slope = (spread / std::f32::consts::TAU).min(0.9);
    let turn = s.pose.r[root];
    let (pos, t, uv) = grid(ROUND, DOWN, true, flat, |i, j| {
        let i_ = i % ROUND;
        let d = drop(j);
        // (with the start of folds in it: a perfectly even cone has no way to know where to fold first)
        let out = d * slope * (1.0 + 0.14 * (angle(i_) * 9.0 + 2.0 * (angle(i_) * 2.0).sin()).sin());
        let q = Vec3::new(dir(i_).x * out, -d * (1.0 - slope * slope).sqrt(), dir(i_).y * out);
        held[i_] + turn * q
    });
    let mut cloth = Cloth::new(pos, t, uv);
    for (i, p) in held.iter().enumerate() {
        cloth.pin(i as u32, *p);
    }
    for j in 1..DOWN {
        for i in 0..ROUND {
            cloth.leash.push(((j * ROUND + i) as u32, i as u32, drop(j) * 1.02));
        }
    }
    (cloth, grips)
}
