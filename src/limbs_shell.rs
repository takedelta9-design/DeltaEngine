//! The body as something soft feels it: round a bone, how thick this body is there on every side. Flesh gives way to these
//! shapes (touch.rs); cloth will lie on them.
use glam::Vec3;

const ROUND: usize = 16; // directions round a limb
const ALONG: usize = 10; // places along it

pub(crate) struct Limb {
    pub(crate) bone: usize,
    pub(crate) off: Vec3, // of the body as it was modelled: where the limb begins, from the joint, which way it goes, and two ways across
    pub(crate) axis: Vec3,
    pub(crate) side: [Vec3; 2],
    pub(crate) span: (f32, f32), // along the axis, from its beginning
    caps: [bool; 2],  // rounded off at its beginning, at its end. Where it is not, it is open: another one goes on there
    r: [[f32; ROUND + 1]; ALONG],
    most: f32,
}
// the angle of (x, z) from z in sixteenths of a turn, 0 to 16, good to a quarter of a degree
fn sixteenths(x: f32, z: f32) -> f32 {
    let (a, b) = (x.abs(), z.abs());
    let t = a.min(b) / a.max(b).max(1e-9);
    let q = t * (2.0 + 0.6952 * (1.0 - t));
    let q = if a > b { 4.0 - q } else { q };
    let q = if z < 0.0 { 8.0 - q } else { q };
    if x < 0.0 { 16.0 - q } else { q }
}
impl Limb {
    // points: the skin of it, as modelled
    pub(crate) fn new(bone: usize, joint: Vec3, from: Vec3, to: Vec3, front: Vec3, span: Option<(f32, f32)>, caps: [bool; 2], points: &[Vec3]) -> Option<Limb> {
        let axis = (to - from).normalize_or(Vec3::NEG_Y);
        let u = front.reject_from(axis).normalize_or(axis.any_orthonormal_vector());
        let side = [axis.cross(u), u];
        let along = |p: &Vec3| (*p - from).dot(axis);
        let (lo, hi) = span.unwrap_or_else(|| points.iter().map(along).fold((f32::MAX, f32::MIN), |a, s| (a.0.min(s), a.1.max(s))));
        if points.len() < 12 || hi - lo < 0.03 {
            return None;
        }
        let mut r = [[0.0f32; ROUND + 1]; ALONG];
        for p in points {
            let q = *p - from;
            let s = (q.dot(axis) - lo) / (hi - lo) * (ALONG - 1) as f32;
            if !(-0.6..=ALONG as f32 - 0.4).contains(&s) {
                continue;
            }
            let (x, z) = (q.dot(side[0]), q.dot(side[1]));
            let k = sixteenths(x, z).round() as usize % ROUND;
            let cell = &mut r[(s.round().max(0.0) as usize).min(ALONG - 1)][k];
            *cell = cell.max((x * x + z * z).sqrt());
        }
        // where no point of the skin happened to lie: from what is round it
        for row in &mut r {
            for _ in 0..ROUND {
                let was = *row;
                for k in 0..ROUND {
                    if was[k] == 0.0 {
                        let (a, b) = (was[(k + ROUND - 1) % ROUND], was[(k + 1) % ROUND]);
                        row[k] = if a > 0.0 && b > 0.0 { (a + b) * 0.5 } else { a.max(b) };
                    }
                }
            }
        }
        for k in 1..ALONG {
            if r[k][0] == 0.0 {
                r[k] = r[k - 1];
            }
        }
        for k in (0..ALONG - 1).rev() {
            if r[k][0] == 0.0 {
                r[k] = r[k + 1];
            }
        }
        let mut most = 0.0f32;
        for row in &mut r {
            row[ROUND] = row[0];
            most = row.iter().copied().fold(most, f32::max);
        }
        Some(Limb { bone, off: from - joint, axis, side, span: (lo, hi), caps, r, most })
    }
    // how far a place is off its middle line, which way that is, and how thick it is there. In its own axes: across, along, across
    pub(crate) fn near(&self, q: Vec3, gap: f32) -> Option<(Vec3, f32)> {
        let s = q.y;
        let c = s.clamp(self.span.0, self.span.1);
        if s < c && !self.caps[0] || s > c && !self.caps[1] {
            return None;
        }
        let d = Vec3::new(q.x, s - c, q.z);
        let far = d.length_squared();
        let reach = self.most + gap;
        if far >= reach * reach {
            return None;
        }
        let a = sixteenths(q.x, q.z);
        let i = (a as usize).min(ROUND - 1);
        let f = a - i as f32;
        let l = (c - self.span.0) / (self.span.1 - self.span.0) * (ALONG - 1) as f32;
        let j = (l as usize).min(ALONG - 2);
        let g = l - j as f32;
        let (r0, r1) = (&self.r[j], &self.r[j + 1]);
        let r = (r0[i] * (1.0 - f) + r0[i + 1] * f) * (1.0 - g) + (r1[i] * (1.0 - f) + r1[i + 1] * f) * g + gap;
        if far >= r * r {
            return None;
        }
        let far = far.sqrt();
        Some((if far > 1e-5 { d / far } else { Vec3::Z }, r - far))
    }
}
