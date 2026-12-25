// Sitting on something and lying on it. Nobody was recorded doing that, so it is worked out: from how they stand at that moment (they go on
// breathing and looking round) the hips go to the seat, the legs find the floor before it, the hands the thighs. In between, the body is
// mixed bone by bone from the one to the other, and the feet step over.
use super::Scene;
use crate::human::motion::{arc, twist};
use crate::human::{Data, Pose, Rest};
use glam::{DVec2, Mat3, Quat, Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Settle {
    pub at: DVec2, // the middle of the hips, from the middle of the world
    pub high: f32, // what they sit or lie on, over the floor they stand on
    pub way: f32,  // sitting: where they look; lying: where their feet point
    pub lie: bool,
    pub edge: (DVec2, f32), // lying: where they sit down first, and where they look then
    pub k: f32,    // 0 standing .. 1 there
}
impl Settle {
    // seconds until they are there
    pub fn takes(&self) -> f32 {
        if self.lie { 3.0 } else { 1.25 }
    }
}
impl Scene {
    // how they hold themselves from now on (motion.rs, Carriage)
    // pushed along by a little: unlike world_shove_mover a foot that stands stays where it is
    pub fn world_press(&mut self, by: Vec2) {
        if let Some(m) = self.mover.as_mut() {
            m.glide(by, 0.0);
            self.place += by;
        }
    }
    pub fn world_carry(&mut self, c: crate::human::motion::Carriage) {
        if let Some(m) = self.mover.as_mut() {
            m.carriage = c;
        }
    }
}
// The player sits. In that time they are not held up by physics and their hands have nothing to do
impl Scene {
    pub fn sit_down(&mut self, on: Settle) {
        self.floor = self.act.ground();
        self.sits = true;
        self.settle = Some(Settle { k: 0.0, ..on });
    }
    // up again: at once when they want to walk, and with the key that sat them down
    pub fn get_up(&mut self) {
        self.sits = false;
    }
    // On something that drives (roads.rs): the hips there, over a floor that high, turned that way; on: how far they have sat down. Told anew in every
    // step, before the people are stepped
    pub fn rides(&mut self, at: Vec3, floor: f32, high: f32, way: f32, on: f32) {
        let to = Vec2::new(at.x, at.z);
        let by = to - self.place;
        if let Some(m) = self.mover.as_mut() {
            m.glide(by, 0.0);
        }
        self.place = to;
        self.floor = floor;
        self.act.reset_at(floor, to);
        self.sits = true;
        let at = crate::world::to_abs2(to);
        self.settle = Some(Settle { at, high, way, lie: false, edge: (at, way), k: on.max(0.01) });
    }
    // and down from it, there
    pub fn gets_off(&mut self, at: Vec3) {
        let way = self.settle.map_or(self.world_facing(), |s| s.way);
        (self.sits, self.settle) = (false, None);
        self.place_world_high(Vec2::new(at.x, at.z), way, at.y);
    }
    // instead of what a player's step works out for somebody who stands and walks
    pub fn step_seated(&mut self, dt: f32) {
        if self.steer.is_some_and(|w| w.go != Vec2::ZERO) {
            self.get_up();
        }
        let Some(mut s) = self.settle.filter(|s| s.k > 0.0 || self.sits) else {
            // up on their feet: from here on they step as ever
            self.settle = None;
            return self.step_pre_phys(dt);
        };
        self.clock += dt;
        s.k = (s.k + if self.sits { dt } else { -dt } / s.takes()).clamp(0.0, 1.0);
        self.settle = Some(s);
        if let (Some(b), Some(m)) = (&self.bank, &mut self.mover) {
            m.step_crowd(b, &crate::human::motion::Want { go: Vec2::ZERO, face: Some(s.way), gait: 0, exact: false }, dt);
        }
        self.going = Vec3::ZERO;
        self.pose_for_impostor();
        super::bags::hang(self, dt);
    }
}
struct Bones {
    root: usize,
    back: usize, // the lowest of the spine
    legs: [[usize; 3]; 2], // thigh, shin, foot; left first
    arms: [[usize; 4]; 2], // upper arm, forearm, its lower half, hand
}
fn bones(d: &Data) -> Bones {
    let b = |n: &str| d.bone(n);
    let two = |n: &str, s: &str| d.bone(&format!("{n}.{s}"));
    Bones {
        root: b("root"),
        back: b("spine05"),
        legs: ["L", "R"].map(|s| [two("upperleg01", s), two("lowerleg01", s), two("foot", s)]),
        arms: ["L", "R"].map(|s| [two("upperarm01", s), two("lowerarm01", s), two("lowerarm02", s), two("wrist", s)]),
    }
}
struct Tree {
    kids: Vec<Vec<usize>>, // everything that hangs on a bone, itself too
}
impl Tree {
    fn of(d: &Data) -> Tree {
        let mut kids: Vec<Vec<usize>> = (0..d.bones.len()).map(|i| vec![i]).collect();
        for i in 0..d.bones.len() {
            let mut p = d.bones[i].parent;
            while p != usize::MAX {
                kids[p].push(i);
                p = d.bones[p].parent;
            }
        }
        Tree { kids }
    }
    fn turn(&self, p: &mut Pose, b: usize, q: Quat) {
        let c = p.t[b];
        for i in &self.kids[b] {
            p.r[*i] = (q * p.r[*i]).normalize();
            p.t[*i] = c + q * (p.t[*i] - c);
        }
    }
    // two bones reach for a place; the joint between them goes towards `pole`
    fn reach(&self, p: &mut Pose, [a, b, c]: [usize; 3], to: Vec3, pole: Vec3) {
        let (l1, l2) = (p.t[a].distance(p.t[b]), p.t[b].distance(p.t[c]));
        let d = to - p.t[a];
        let l = d.length().clamp((l1 - l2).abs() + 0.02, l1 + l2 - 0.002);
        let dir = d.normalize_or(Vec3::NEG_Y);
        let x = (l1 * l1 - l2 * l2 + l * l) / (2.0 * l);
        let side = pole.reject_from(dir).normalize_or(Vec3::Z);
        let mid = p.t[a] + dir * x + side * (l1 * l1 - x * x).max(0.0).sqrt();
        let end = p.t[a] + dir * l;
        let (bone, want) = (p.t[b] - p.t[a], mid - p.t[a]);
        self.turn(p, a, arc(bone, want));
        let (bone, want) = (p.t[c] - p.t[b], end - p.t[b]);
        self.turn(p, b, arc(bone, want));
    }
}
fn flat(way: f32) -> Vec3 {
    Vec3::new(way.sin(), 0.0, way.cos())
}
// how high the ankles are over the floor
fn ankle(r: &Rest, b: &Bones) -> f32 {
    ((r.j[b.legs[0][2]].y + r.j[b.legs[1][2]].y) * 0.5 - r.floor).clamp(0.03, 0.14)
}
fn hips(p: &Pose, b: &Bones) -> Vec3 {
    (p.t[b.legs[0][0]] + p.t[b.legs[1][0]]) * 0.5
}
// somebody who stands there and looks to `from`, sitting
fn sit(t: &Tree, b: &Bones, r: &Rest, p: &Pose, from: f32, at: Vec2, high: f32, way: f32) -> Pose {
    let mut o = Pose { r: p.r.clone(), t: p.t.clone(), blink: p.blink };
    let h = hips(p, b);
    let q = Quat::from_rotation_y(way - from);
    // the joint of the hip lies in the middle of the thigh
    let to = Vec3::new(at.x, high + 0.095, at.y);
    for i in 0..o.t.len() {
        o.r[i] = (q * o.r[i]).normalize();
        o.t[i] = to + q * (o.t[i] - h);
    }
    let (f, side) = (flat(way), Vec3::Y.cross(flat(way)));
    t.turn(&mut o, b.back, Quat::from_axis_angle(side, -0.06));
    let low = ankle(r, b);
    for k in 0..2 {
        let [a, c, e] = b.legs[k];
        let foot = o.r[e];
        let out = (o.t[a] - to).dot(side);
        let thigh = o.t[a].distance(o.t[c]);
        let place = Vec3::new(o.t[a].x, low, o.t[a].z) + f * (thigh * 0.99) + side * (out.signum() * 0.035);
        t.reach(&mut o, [a, c, e], place, f + Vec3::Y * 0.8);
        // the sole stays on the floor
        let back = foot * o.r[e].inverse();
        t.turn(&mut o, e, back);
    }
    for k in 0..2 {
        let [a, c, half, e] = b.arms[k];
        let (hip, knee) = (o.t[b.legs[k][0]], o.t[b.legs[k][1]]);
        let out = (o.t[a] - to).dot(side).signum();
        // (on this person's thighs: the wrist lies as high over the cloth as a hand is thick)
        let on = hip.lerp(knee, 0.60) + Vec3::Y * (r.lap + 0.028).clamp(0.08, 0.19) - side * (out * 0.012);
        t.reach(&mut o, [a, c, e], on, side * (out * 0.7) - f * 0.6 - Vec3::Y * 0.35);
        // the palm goes down: half the turn in the forearm, half at the wrist
        let bone = (o.t[e] - o.t[c]).normalize();
        let (thumb, want) = (o.r[e] * Vec3::Z, -side * out);
        let full = {
            let (x, y) = (thumb.reject_from(bone).normalize_or(Vec3::Y), want.reject_from(bone).normalize_or(Vec3::X));
            twist(arc(x, y), bone)
        };
        let part = Quat::IDENTITY.slerp(full, 0.45);
        t.turn(&mut o, half, part);
        t.turn(&mut o, e, part);
    }
    o
}
// on their back, the feet pointing to `way`
fn lie(b: &Bones, p: &Pose, from: f32, at: Vec2, high: f32, way: f32) -> Pose {
    let mut o = Pose { r: p.r.clone(), t: p.t.clone(), blink: 1.0 };
    let h = hips(p, b);
    let (f, up) = (flat(from), -flat(way));
    let m0 = Mat3::from_cols(Vec3::Y.cross(f), Vec3::Y, f);
    let m1 = Mat3::from_cols(up.cross(Vec3::Y), up, Vec3::Y);
    let q = Quat::from_mat3(&(m1 * m0.transpose())).normalize();
    let to = Vec3::new(at.x, high + 0.10, at.y);
    for i in 0..o.t.len() {
        o.r[i] = (q * o.r[i]).normalize();
        o.t[i] = to + q * (o.t[i] - h);
    }
    o
}
// between two of them, bone by bone from the hips outwards, so that nothing gets longer or shorter
fn mix(d: &Data, a: &Pose, c: &Pose, k: f32) -> Pose {
    let n = d.bones.len();
    let mut o = Pose { r: vec![Quat::IDENTITY; n], t: vec![Vec3::ZERO; n], blink: a.blink + (c.blink - a.blink) * k };
    for i in 0..n {
        let p = d.bones[i].parent;
        if p == usize::MAX {
            (o.r[i], o.t[i]) = (a.r[i].slerp(c.r[i], k), a.t[i].lerp(c.t[i], k));
            continue;
        }
        let (qa, qc) = (a.r[p].inverse(), c.r[p].inverse());
        o.r[i] = (o.r[p] * (qa * a.r[i]).slerp(qc * c.r[i], k)).normalize();
        o.t[i] = o.t[p] + o.r[p] * (qa * (a.t[i] - a.t[p])).lerp(qc * (c.t[i] - c.t[p]), k);
    }
    o
}
// on the way from standing to sitting: the back bends forward, the feet go to their new place one after the other
fn down(d: &Data, t: &Tree, b: &Bones, a: &Pose, c: &Pose, way: f32, k: f32) -> Pose {
    let e = k * k * (3.0 - 2.0 * k);
    let mut o = mix(d, a, c, e);
    t.turn(&mut o, b.back, Quat::from_axis_angle(Vec3::Y.cross(flat(way)), 0.55 * (std::f32::consts::PI * e).sin()));
    for s in 0..2 {
        let [x, y, z] = b.legs[s];
        let (p, q) = (a.t[z], c.t[z]);
        let m = ((k * 2.0 - s as f32 * 0.85) / 1.1).clamp(0.0, 1.0);
        let m = m * m * (3.0 - 2.0 * m);
        let foot = o.r[z];
        let far = Vec2::new(q.x - p.x, q.z - p.z).length();
        let to = p.lerp(q, m) + Vec3::Y * ((std::f32::consts::PI * m).sin() * (far * 0.3).min(0.11));
        t.reach(&mut o, [x, y, z], to, flat(way) + Vec3::Y * 0.3);
        let back = foot * o.r[z].inverse();
        t.turn(&mut o, z, back);
    }
    o
}
impl Scene {
    // the pose as it is with `settle`. The floor they stand on is at 0
    pub(super) fn settled(&self, p: Pose) -> Pose {
        let Some(s) = self.settle.filter(|s| s.k > 0.0) else { return p };
        let from = self.mover.as_ref().map_or(0.0, |m| m.facing());
        let (b, t) = (bones(&self.d), Tree::of(&self.d));
        let at = crate::world::to_local2(s.at);
        if !s.lie {
            let c = sit(&t, &b, &self.rest, &p, from, at, s.high, s.way);
            return if s.k >= 1.0 { c } else { down(&self.d, &t, &b, &p, &c, s.way, s.k) };
        }
        if s.k >= 1.0 {
            return lie(&b, &p, from, at, s.high, s.way);
        }
        let c = sit(&t, &b, &self.rest, &p, from, crate::world::to_local2(s.edge.0), s.high - 0.03, s.edge.1);
        if s.k < 0.45 {
            return down(&self.d, &t, &b, &p, &c, s.edge.1, s.k / 0.45);
        }
        let k = (s.k - 0.45) / 0.55;
        mix(&self.d, &c, &lie(&b, &p, from, at, s.high, s.way), k * k * (3.0 - 2.0 * k))
    }
    // where the head and the hips of somebody who sits or lies are, without the whole body: over their floor
    pub(super) fn settled_at(&self) -> Option<(Vec3, Vec3)> {
        let s = self.settle.filter(|s| s.k > 0.0)?;
        let (h, r) = (self.d.bone("head"), self.d.bone("upperleg01.L"));
        let tall = self.rest.j[h].y - self.rest.j[r].y;
        let at = crate::world::to_local2(s.at);
        let hip = Vec3::new(at.x, s.high + 0.095, at.y);
        let stand = Vec3::new(self.place.x, self.rest.j[r].y - self.rest.floor, self.place.y);
        let top = if s.lie { hip - flat(s.way) * tall } else { hip + Vec3::Y * tall };
        let e = s.k * s.k * (3.0 - 2.0 * s.k);
        Some((stand.lerp(hip, e), (stand + Vec3::Y * tall).lerp(top, e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys_test::Try;
    // Somebody is walked or stood for a while, and watched: how fast they go, how far a foot that stands slides (cm), how far the hips and the
    // head are from the middle between the feet, and how far the hands swing
    struct Seen {
        pace: f32,
        slid: f32,
        hips: (f32, f32), // the hips to the left of that middle, least and most
        head: f32,        // the head ahead of the hips, on average
        swing: f32,       // a hand ahead and behind of the hips, most minus least
    }
    fn watch(t: &mut Try, secs: f32, mut each: impl FnMut(&mut Scene, f32)) -> Seen {
        let dt = 1.0 / 30.0;
        let (ball, hand) = (["toe3-1.L", "toe3-1.R"].map(|n| t.sc.d.bone(n)), t.sc.d.bone("wrist.L"));
        let (head, legs) = (t.sc.d.bone("head"), ["upperleg01.L", "upperleg01.R"].map(|n| t.sc.d.bone(n)));
        let mut held: [Option<glam::Vec2>; 2] = [None; 2];
        let mut o = Seen { pace: 0.0, slid: 0.0, hips: (f32::MAX, f32::MIN), head: 0.0, swing: 0.0 };
        let (mut reach, mut from, mut n) = ((f32::MAX, f32::MIN), None, 0.0);
        let warm = 2.0;
        for k in 0..((warm + secs) / dt) as i32 {
            let now = k as f32 * dt;
            each(&mut t.sc, now);
            t.sc.step_world(dt);
            if now < warm {
                continue;
            }
            let p = &t.sc.pose.t;
            let flat = |i: usize| glam::Vec2::new(p[i].x, p[i].z);
            let way = t.sc.world_facing();
            let (ahead, left) = (glam::Vec2::new(way.sin(), way.cos()), glam::Vec2::new(way.cos(), -way.sin()));
            let hips = (flat(legs[0]) + flat(legs[1])) * 0.5;
            for s in 0..2 {
                let on = t.sc.mover.as_ref().unwrap().foot_held(s);
                match (on, held[s]) {
                    (true, Some(at)) => o.slid = o.slid.max(at.distance(flat(ball[s])) * 100.0),
                    (true, None) => held[s] = Some(flat(ball[s])),
                    _ => held[s] = None,
                }
            }
            let mid = (flat(ball[0]) + flat(ball[1])) * 0.5;
            let side = (hips - mid).dot(left) * 100.0;
            o.hips = (o.hips.0.min(side), o.hips.1.max(side));
            o.head += (flat(head) - hips).dot(ahead) * 100.0;
            let h = (flat(hand) - hips).dot(ahead) * 100.0;
            reach = (reach.0.min(h), reach.1.max(h));
            from.get_or_insert((t.sc.place, now));
            n += 1.0;
        }
        let (at, when) = from.unwrap();
        o.pace = at.distance(t.sc.place) / (warm + secs - dt - when).max(dt);
        (o.head, o.swing) = (o.head / n, reach.1 - reach.0);
        o
    }
    // another walk for another person, and none of them slides
    #[test]
    fn carriage_walks_and_stands() {
        needs!(Assets);
        use crate::folk::{manner, Do};
        let mut t = Try::new();
        let go = |sc: &mut Scene, way: glam::Vec2| sc.set_world_steer(way, None, 0, (sc.world_head() - Vec3::Z * 3.0, Vec3::Z));
        let start = t.sc.place;
        let walkers = [
            ("as recorded", crate::folk::Manner::default()),
            ("of 30", manner(11, 0, 12.0, 30, None, Do::Stroll, 0.0, 12.0)),
            ("of 80", manner(11, 0, 12.0, 80, None, Do::Stroll, 0.0, 12.0)),
            ("of 30 in rain", manner(11, 0, 12.0, 30, None, Do::Buy, 1.0, 12.0)),
        ];
        let mut seen = vec![];
        for (name, m) in walkers {
            let start = t.sc.place;
            t.sc.world_carry(m.carry);
            let o = watch(&mut t, 8.0, |sc, _| go(sc, glam::Vec2::new(0.0, m.pace)));
            println!("RESULT walks {name}: {:.2} m/s, a standing foot slides {:.1} cm, head {:.1} cm ahead of the hips, hand swings {:.0} cm", o.pace, o.slid, o.head, o.swing);
            seen.push(o);
            t.sc.place_world(start, 0.0);
        }
        for o in &seen[1..] {
            assert!(o.slid < seen[0].slid + 1.5, "{} cm", o.slid);
        }
        assert!(seen[2].pace < seen[1].pace * 0.85 && seen[2].head > seen[1].head + 3.0);
        // standing, the weight goes from leg to leg
        t.sc.world_carry(Default::default());
        let still = watch(&mut t, 16.0, |sc, _| go(sc, glam::Vec2::ZERO));
        let shifts = watch(&mut t, 16.0, |sc, now| {
            sc.world_carry(crate::human::motion::Carriage { shift: if (now / 4.0) as i32 % 2 == 0 { 0.055 } else { -0.055 }, ..Default::default() });
            go(sc, glam::Vec2::ZERO);
        });
        for (name, o) in [("as recorded", &still), ("shifting", &shifts)] {
            println!("RESULT stands {name}: hips from {:.1} to {:.1} cm beside the middle, a foot slides {:.1} cm", o.hips.0, o.hips.1, o.slid);
        }
        assert!(shifts.hips.1 - shifts.hips.0 > still.hips.1 - still.hips.0 + 6.0 && shifts.slid < still.slid + 1.0);
        // walking against a wall: pushed back with the feet (as it was) against pushed back with the standing foot kept
        let mut slid = [0.0f32; 2];
        for (k, keep) in [false, true].into_iter().enumerate() {
            t.sc.place_world(start, 0.0);
            t.sc.world_carry(Default::default());
            slid[k] = watch(&mut t, 8.0, |sc, _| {
                let over = sc.place.y - (start.y + 1.0);
                if over > 0.0 {
                    let back = glam::Vec2::new(0.0, -over);
                    if keep { sc.world_press(back) } else { sc.world_shove_mover(back) }
                }
                go(sc, glam::Vec2::Y);
            }).slid;
        }
        println!("RESULT against a wall: a standing foot slides {:.1} cm carried along, {:.1} cm kept", slid[0], slid[1]);
        assert!(slid[1] < slid[0] * 0.5);
        // the eyes go to what is looked at
        let eye = t.sc.d.bone("eye.L");
        let mut turned = [0.0f32; 2];
        for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
            let way = t.sc.world_facing();
            let to = glam::Vec3::new((way + side * 0.4).sin(), 0.0, (way + side * 0.4).cos());
            // (as folk.rs says where somebody looks: the way from the head)
            for _ in 0..90 {
                let head = t.sc.world_head();
                t.sc.set_world_steer(glam::Vec2::ZERO, None, 0, (head - to * 2.5, to));
                t.sc.step_world(1.0 / 60.0);
            }
            let ahead = t.sc.pose.r[eye] * glam::Vec3::Z;
            turned[k] = ahead.x.atan2(ahead.z) - t.sc.world_facing();
            turned[k] = turned[k].sin().atan2(turned[k].cos());
        }
        println!("RESULT eyes on something 23 degrees to the left and right: turned {:.0} and {:.0} degrees", turned[0].to_degrees(), turned[1].to_degrees());
        assert!((turned[0] - 0.4).abs() < 0.2 && (turned[1] + 0.4).abs() < 0.2);
    }
    // by numbers alone: bones keep their length, seat, feet and hands are where they belong, and nothing jumps on the way there
    #[test]
    fn people_sit_and_lie() {
        needs!(Assets);
        let mut t = Try::new();
        let stock = t.sc.stock();
        let at = t.sc.place;
        let mut worst = [0.0f32; 7];
        for seed in 1..25u32 {
            let mut s = Scene::from_stock(&stock, seed * 7919, None);
            s.place_world_crowd(at, seed as f32);
            for _ in 0..30 {
                s.step_crowd_light(1.0 / 30.0);
            }
            assert!((0..s.d.bones.len()).all(|i| s.d.bones[i].parent == usize::MAX || s.d.bones[i].parent < i));
            let b = bones(&s.d);
            let stand = { let (bk, m) = (s.bank.clone().unwrap(), s.mover.as_mut().unwrap()); s.rig.dress_current(&s.d, &s.rest, &bk, m, s.clock, s.wide) };
            let len = |p: &Pose, a: usize, c: usize| p.t[a].distance(p.t[c]);
            for lie in [false, true] {
                let (way, high) = (seed as f32 * 0.7, if lie { 0.545 } else { 0.455 });
                let to = crate::world::to_abs2(at) + DVec2::new(way.sin() as f64, way.cos() as f64) * -0.35;
                let edge = (to + DVec2::new((way + 1.57).sin() as f64, (way + 1.57).cos() as f64) * 0.3, way + 1.57);
                let mut before: Option<Pose> = None;
                let takes = Settle { at: to, high, way, lie, edge, k: 0.0 }.takes();
                let n = (takes * 60.0) as i32;
                for f in 0..=n {
                    s.settle = Some(Settle { at: to, high, way, lie, edge, k: f as f32 / n as f32 });
                    let p = s.settled(Pose { r: stand.r.clone(), t: stand.t.clone(), blink: 0.0 });
                    for l in b.legs {
                        worst[0] = worst[0].max((len(&p, l[0], l[1]) - len(&stand, l[0], l[1])).abs()).max((len(&p, l[1], l[2]) - len(&stand, l[1], l[2])).abs());
                    }
                    if let Some(q) = &before {
                        // the fastest a hand, a foot or the head goes, metres a second
                        for i in [b.legs[0][2], b.legs[1][2], b.arms[0][3], b.arms[1][3], s.d.bone("head")] {
                            worst[1] = worst[1].max(p.t[i].distance(q.t[i]) * 60.0);
                        }
                    }
                    if f == n {
                        let h = hips(&p, &b);
                        let head = p.t[s.d.bone("head")];
                        if lie {
                            worst[2] = worst[2].max((head.y - h.y).abs());
                            worst[3] = worst[3].max(b.legs.iter().map(|l| (p.t[l[2]].y - h.y).abs()).fold(0.0, f32::max));
                            assert!((head - h).normalize().dot(-flat(way)) > 0.95, "the head at the pillow");
                        } else {
                            let low = ankle(&s.rest, &b);
                            for k in 0..2 {
                                worst[4] = worst[4].max((p.t[b.legs[k][2]].y - low).abs());
                                let knee = p.t[b.legs[k][1]];
                                assert!((knee - h).dot(flat(way)) > 0.25 && knee.y > high - 0.06 && knee.y < high + 0.32, "knee {:?}", knee - h);
                                let thigh = p.t[b.legs[k][0]].lerp(knee, 0.6);
                                worst[5] = worst[5].max((p.t[b.arms[k][3]] - thigh - Vec3::Y * (s.rest.lap + 0.028).clamp(0.08, 0.19)).length());
                                // the thumbs point to each other: then the palms lie on the thighs
                                let thumb = p.r[b.arms[k][3]] * Vec3::Z;
                                let out = (p.t[b.arms[k][0]] - h).dot(Vec3::Y.cross(flat(way))).signum();
                                worst[6] = worst[6].max(1.0 - thumb.dot(-Vec3::Y.cross(flat(way)) * out));
                            }
                            assert!(head.y - h.y > 0.45, "upright");
                        }
                    }
                    before = Some(p);
                }
            }
        }
        println!("RESULT sitting and lying: bones off by {:.4} m, fastest {:.1} m/s, lying: head {:.2} m and feet {:.2} m from the height of the hips, sitting: feet off by {:.3} m, hands {:.3} m, thumbs {:.2}", worst[0], worst[1], worst[2], worst[3], worst[4], worst[5], worst[6]);
        assert!(worst[0] < 0.002 && worst[1] < 6.0 && worst[2] < 0.25 && worst[3] < 0.25 && worst[4] < 0.03 && worst[5] < 0.09);
    }
    // flesh gives way to the chair and to the hands on it, as far as there is any, and fills again once they stand up
    #[test]
    fn flesh_gives_way_and_comes_back() {
        needs!(Assets);
        let mut t = Try::new();
        let stock = t.sc.stock();
        let at = t.sc.place;
        for seed in 1..7u32 {
            let mut s = Scene::from_stock(&stock, seed * 7919, None);
            s.place_world_crowd(at, seed as f32);
            for _ in 0..30 {
                s.step_crowd_light(1.0 / 30.0);
            }
            let stand = { let (bk, m) = (s.bank.clone().unwrap(), s.mover.as_mut().unwrap()); s.rig.dress_current(&s.d, &s.rest, &bk, m, s.clock, s.wide) };
            let copy = |p: &Pose| Pose { r: p.r.clone(), t: p.t.clone(), blink: 0.0 };
            let mut soft = crate::human::Soft::new(&s.d, &s.rest, &s.c);
            let way = seed as f32 * 0.7;
            let to = crate::world::to_abs2(at) + DVec2::new(way.sin() as f64, way.cos() as f64) * -0.35;
            let mut dents = [[0.0f32; 6]; 3];
            // stands, sits, stands
            for (k, sits) in [false, true, false].into_iter().enumerate() {
                s.settle = sits.then_some(Settle { at: to, high: 0.455, way, lie: false, edge: (to, way), k: 1.0 });
                s.pose = s.settled(copy(&stand));
                let floor = s.floor; // (as `pose_for_impostor` does)
                s.pose.t.iter_mut().for_each(|t| t.y += floor);
                let round = s.touches();
                assert_eq!(round.block.is_some(), sits);
                for _ in 0..90 {
                    s.d.skin(&s.rest, &s.pose, &mut s.body);
                    soft.step(&s.d, &s.rest, &s.pose, &round, &mut s.body, 1.0 / 60.0);
                    assert!(s.body.iter().all(|p| p.is_finite()));
                }
                let p = soft.pressed(&s.pose, &round);
                dents[k] = p.map(|q| q.1);
                if sits {
                    println!("RESULT {seed}: the chair is {:.0} mm in their seat, it gives way by {:.0}, {:.0} are left", p[1].0 * 1000.0, p[1].1 * 1000.0, p[1].2 * 1000.0);
                    assert!(p[1].3 > 5 && p[1].1 > 0.010 && p[1].1 < 0.12, "the seat");
                    assert!(p[1].2 < p[1].0 * 0.6, "still in the chair");
                }
            }
            println!("RESULT {seed}: dents standing {:.0?}, sitting {:.0?}, standing again {:.0?} mm", dents[0].map(|x| x * 1000.0), dents[1].map(|x| x * 1000.0), dents[2].map(|x| x * 1000.0));
            assert!((0..6).all(|k| (dents[2][k] - dents[0][k]).abs() < 0.002), "the dents stay");
        }
    }
}
