// What a hand does between a thing and where it is kept (a part of hands.rs): into a cupboard, into a bag on the ground, in the other hand or on
// the back, and out of there again; from one hand into the other; out of the hand on the move. The inventory says what and how long, here is how
// it looks. A thing changes places in the picture in which the hand is there, never in between.
use super::*;

// a hand feeling for something small
const SHUT: Hand = Hand { c: [[0.10, 0.45, 0.40], [0.45, 0.90, 0.50], [0.50, 0.95, 0.55], [0.55, 1.0, 0.55], [0.60, 1.0, 0.60]], thumb: 0.8 };
pub(super) const HANDOVER: f32 = 0.40; // when the other hand has it
const PASSED: f32 = 0.86;
pub(super) const TOSS: f32 = 0.15;

// a hand on its way into something and back
pub(in super::super) struct Dig {
    b: usize,         // what it goes into
    item: usize,
    with: Vec<usize>,
    into: bool,
    t: f32,
    long: f32,        // the hand comes out again, with it or without
    away: f32,
    was: Bend,
    body: Option<Take>, // for what stands or lies somewhere: they go down to it like for anything else
    planned: bool,
    pub(in super::super) stand: Option<(Vec2, f32)>, // first there, and face it
    left: f32,
    last: [Option<At>; 2],
}
impl Dig {
    // the legs are needed for it
    pub(in super::super) fn stays(&self) -> bool {
        self.stand.is_some() || self.body.is_some() && self.t < self.long + self.away * 0.45
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Mouth {
    Back,
    At(Vec3),
}
// from hand to hand
pub(in super::super) struct Pass {
    t: f32,
    done: bool,
    next: [Option<Held>; 2], // how each hand has it afterwards
}
impl Pass {
    pub(super) fn items(&self) -> impl Iterator<Item = usize> + '_ {
        self.next.iter().flatten().map(|h| h.item)
    }
}
impl Dig {
    pub(super) fn items(&self) -> [usize; 2] {
        [self.item, self.b]
    }
}
fn curve(a: Vec3, b: Vec3, c: Vec3, k: f32) -> Vec3 {
    a.lerp(b, k).lerp(b.lerp(c, k), k)
}
fn chest(l: &Limbs) -> At {
    At::new((l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5, Quat::from_rotation_y(heading(l.turn("spine01"))))
}

impl Act {
    pub(super) fn dig(&mut self, s: &Scene, item: usize, b: usize, with: Vec<usize>, into: bool, long: f32) -> f32 {
        let me = s.place;
        let c = &s.stage.items[b];
        let free = matches!(c.place, Place::Back | Place::Hand);
        let long = long.max(if free { 0.50 } else { 0.75 });
        let stand = if free { None } else {
            let p = v2(if c.place == Place::Stands { super::super::super::stores::front(c, me, self.high + 0.9).1 } else { c.at });
            let d = p - me;
            let way = if d.length() > 0.12 { yaw_of(v3(d, 0.0)) } else { s.mover.as_ref().map_or(0.0, |m| m.facing()) };
            Some((if d.length() > 0.72 { p - d.normalize() * 0.55 } else { me }, way))
        };
        self.hands.dig = Some(Box::new(Dig { b, item, with, into, t: 0.0, long, away: if c.place == Place::Back { 0.60 } else if free { 0.48 } else { 0.62 }, was: [0.0; 8], body: None, planned: free, stand, left: 1.6, last: [None; 2] }));
        long
    }
    fn mouth(&self, s: &Scene, b: usize) -> Mouth {
        let it = &s.stage.items[b];
        match it.place {
            Place::Back => Mouth::Back,
            Place::Stands => {
                let p = super::super::super::stores::into(it, s.place, self.high);
                Mouth::At(p + v3((v2(p) - s.place).normalize_or_zero() * 0.10, 0.0))
            }
            _ => Mouth::At(it.shown.0 + Vec3::Y * (it.shape.half() * 0.55).min(0.14)),
        }
    }
    // the wrist in there
    fn inside(&self, l: &Limbs, m: Mouth, k: usize, two: bool, t: f32) -> At {
        let (sgn, c) = ([1.0f32, -1.0][k], chest(l));
        let sho = l.joint("upperarm01", k);
        // it feels about for it
        let feel = Vec3::new((t * 9.0).sin() * 0.018, (t * 12.5).cos() * 0.012, (t * 7.0).cos() * 0.014);
        match m {
            Mouth::Back => {
                let q = l.hand(k, c.q * Vec3::new(-sgn * 0.12, -0.72, -0.68), c.q * Vec3::new(-sgn * 0.10, -0.62, 0.78));
                At::new(sho + c.q * (Vec3::new(-sgn * 0.045, 0.165, -0.115) + feel * 0.7), q)
            }
            Mouth::At(p) => {
                let p = p + c.q * (Vec3::X * if two { sgn * 0.16 } else { sgn * 0.02 });
                let f = (p - sho).normalize_or(-Vec3::Y);
                // the fingers hang more than the arm does
                let q = l.hand(k, f - Vec3::Y * 0.25, c.q * Vec3::new(-sgn, 0.0, -0.10));
                At::new(p - q * l.in_hand(k, 0.95, 0.0) + c.q * feel, q)
            }
        }
    }
    // Everything a stowing hand asks of the body. Given back: trunk and legs as recorded
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn digging(&mut self, s: &Scene, l: &Limbs, feet: &mut [takes::Foot; 2], me: Vec2, way: f32, fast: f32, hand: &mut [(At, f32, Hand, f32); 2], poles: &mut [Option<Vec3>; 2], bend: &mut Bend, see: &mut Option<Vec3>, dt: f32) -> Option<Pose> {
        let Some(mut d) = self.hands.dig.take() else { return None };
        if d.stand.is_some() {
            // on their way to it
            d.left -= dt;
            let (to, face) = d.stand.unwrap();
            if (me.distance(to) < 0.20 && wrap(face - way).abs() < 0.30 && fast < 0.8) || d.left < 0.0 {
                d.stand = None;
            }
            *see = Some(s.stage.items[d.b].at);
            self.hands.dig = Some(d);
            return None;
        }
        let m = self.mouth(s, d.b);
        d.t += dt;
        // (the inventory's clock says when it is out; until then the hand looks for it)
        let waits = self.hands.chore.is_some();
        if waits { d.t = d.t.min(d.long) } else { d.t = d.t.max(d.long) }
        let come = (d.long * 0.52).clamp(0.30, 0.62);
        let show = s.bank.as_ref().map(|b| takes::Show { rig: &s.rig, d: &s.d, r: &s.rest, b, clock: s.clock, wide: s.wide });
        let mut l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&l.pose), way);
        let mut posed = false;
        if let (false, Some(w), Mouth::At(p)) = (d.planned, &show, m) {
            d.planned = true;
            let to: Vec<(usize, Vec3)> = d.with.iter().map(|k| (*k, self.inside(&l, m, *k, d.with.len() == 2, 0.0).p)).collect();
            let case = takes::Case { high: p.y - self.high + 0.10, heavy: 0.2, kg: 0.5, handle: false, dice: d.item as u32 * 2 };
            d.body = Take::plan(w, &s.stage, &l, self.high, &to, &case);
        }
        let go = smooth(d.t / come) * (1.0 - smooth((d.t - d.long) / d.away));
        if let (Some(b), Some(w)) = (&mut d.body, &show) {
            let (p, f) = b.pose(w, &l, *feet, d.t, come, d.long, d.away);
            *feet = f;
            l = Limbs::new(&s.rig, &s.d, &s.rest, p, way);
            posed = true;
        }
        let two = d.with.len() == 2;
        // the rest of the way the back bends
        let want = if m == Mouth::Back {
            let sgn = [1.0f32, -1.0][d.with[0]];
            [0.0, 0.0, 0.0, 0.0, -0.10, 0.24 * sgn, -0.08 * sgn, 0.0]
        } else {
            let to: Vec<(usize, Vec3)> = d.with.iter().map(|k| (*k, self.inside(&l, m, *k, two, 0.0).p)).collect();
            l.reach(&to, [0, 1].map(|k| feet[k].0), &self.size, Some(&d.was))
        };
        for i in 0..8 {
            d.was[i] += (want[i] - d.was[i]) * (1.0 - (-dt * 14.0).exp());
            bend[i] += d.was[i] * go;
        }
        // the hand is worked out against the trunk as it will be
        let mut t = Limbs::new(&s.rig, &s.d, &s.rest, twin(&l.pose), l.way);
        t.lean(bend);
        let c = chest(&t);
        if let Mouth::At(p) = m {
            if d.t < d.long + 0.1 { *see = Some(p) }
        }
        // what it holds, and where that would be carried
        let held = self.hands.held.iter().flatten().find(|h| h.item == d.item).cloned();
        let rest = held.as_ref().map(|h| self.rest(&t, &s.stage.items[d.item], h).1);
        for &k in &d.with {
            let sgn = [1.0f32, -1.0][k];
            let there = self.inside(&t, m, k, two, if waits { d.t } else { d.long });
            let out = !waits;
            // there: 0 .. 1, and back; around the shoulder, not through it
            let u = if out { 1.0 - smooth((d.t - d.long) / d.away) } else { smooth(d.t / come) };
            let from = rest.map_or_else(|| At::new(t.joint("wrist", k), t.held("wrist", k)), |w| w[k]);
            let via = match m {
                Mouth::Back => t.joint("upperarm01", k) + c.q * Vec3::new(sgn * 0.16, 0.10, 0.27),
                Mouth::At(p) => (from.p + p) * 0.5 + Vec3::Y * 0.10,
            };
            let at = At::new(curve(from.p, via, there.p, u), from.q.slerp(there.q, u));
            let full = held.is_some();
            let had = self.hands.carry[k].clamp(0.0, 1.0);
            let w = if full { if out { 1.0 } else { had + (1.0 - had) * smooth(d.t / 0.18) } } else { smooth(u * 5.0) }; // (from where the arm is by itself: the path does it, not this)
            let shape = match &held {
                Some(h) => h.shape[k],
                None => OPEN.mix(&SHUT, if d.into { 0.10 } else { 0.25 + 0.15 * (d.t * 8.0).sin() * u }),
            };
            hand[k] = (at, w, shape, w);
            if m == Mouth::Back {
                poles[k] = Some(c.q * Vec3::new(sgn * 0.62, 0.30 + 0.45 * u, 0.55));
            }
            d.last[k] = Some(there);
        }
        if d.t < d.long + d.away || waits {
            self.hands.dig = Some(d);
        } else if held.is_some() {
            d.with.iter().for_each(|k| self.hands.carry[*k] = 1.0);
        }
        posed.then_some(l.pose)
    }
    // it is out: the hand that is in there has it, as it lies in it
    pub(super) fn is_dug(&self, item: usize) -> bool {
        self.hands.dig.as_ref().is_some_and(|d| d.item == item && !d.into)
    }

    // ---- from one hand into the other
    pub(super) fn hand_over(&mut self, s: &Scene) {
        let l = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), s.mover.as_ref().map_or(0.0, |m| m.facing()));
        let mut next = [None, None];
        for (k, h) in self.hands.held.iter().enumerate() {
            let Some(h) = h else { continue };
            let it = &s.stage.items[h.item];
            let m = self.between(&l, it, h, k).1;
            let sho = [0, 1].map(|k| l.joint("upperarm01", k));
            let mut n = Act::grip(&l, it, h.item, &m, &[1 - k], sho);
            // on a shaft there is room for two hands beside each other
            if let Some((_, axis, _)) = it.kind.grip {
                let room = (it.shape.size().dot(axis.abs()) - 0.07).clamp(0.0, 0.09);
                let a = m.q * axis;
                let by = axis * room * if a.y.abs() > 0.4 { -a.y.signum() } else { -a.dot(sho[k] - sho[1 - k]).signum() };
                n.hands[0].1.p += by;
            }
            for (j, rel) in &n.hands {
                let w = m.of(rel);
                n.shape[*j] = l.close(*j, w.p, w.q, &|p| far(it, &m, p));
            }
            n.lie = h.lie;
            next[1 - k] = Some(n);
        }
        self.hands.pass = Some(Pass { t: 0.0, done: false, next });
    }
    // before the belly, where the other hand can have it: the wrist, and the thing
    fn between(&self, l: &Limbs, it: &Item, h: &Held, k: usize) -> (At, At) {
        let (sgn, c) = ([1.0f32, -1.0][k], chest(l));
        let both = self.hands.held.iter().flatten().count() == 2;
        let (x, rel) = (if both { 0.13 } else { 0.07 }, h.hands[0].1);
        let w = match h.how {
            Hold::Hang => {
                let q = l.hand(k, c.q * Vec3::new(-sgn * 0.10, -1.0, 0.12), c.q * Vec3::new(-sgn, 0.0, 0.10));
                At::new(c.p + c.q * Vec3::new(sgn * x, -0.47, 0.27), q)
            }
            Hold::Side => {
                let q = l.hand(k, c.q * Vec3::new(-sgn * 0.62, 0.05, 0.78), c.q * Vec3::new(-sgn * 0.78, 0.0, -0.62));
                At::new(c.p + c.q * Vec3::new(sgn * x, -0.35, 0.28), q)
            }
            _ => {
                let q = c.q * (Quat::from_rotation_y(-heading(l.turn("spine01"))) * self.rest(l, it, h).1[k].q);
                At::new(c.p + c.q * Vec3::new(sgn * x, -0.35, 0.28), q)
            }
        };
        (w, if h.how == Hold::Hang { Act::hung(it, h, &w, c.q) } else { w.of(&rel.back()) })
    }
    pub(super) fn passing(&mut self, s: &Scene, l: &Limbs, hand: &mut [(At, f32, Hand, f32); 2], dt: f32) {
        let Some(mut p) = self.hands.pass.take() else { return };
        p.t += dt;
        if !p.done && p.t >= HANDOVER {
            p.done = true;
            for k in 0..2 {
                if let Some(h) = &p.next[k] {
                    self.log.push(format!("the {} goes into the {}", s.stage.items[h.item].kind.name.to_lowercase(), HAND[k]));
                }
            }
            // (kept: until the hands have parted the one that gave it stays where it was)
            let old = std::mem::replace(&mut self.hands.held, std::mem::take(&mut p.next));
            let me = At::new(v3(s.place, self.high), Quat::from_rotation_y(l.way));
            if old.iter().flatten().count() == 2 {
                for h in self.hands.held.iter_mut().flatten() {
                    let it = &s.stage.items[h.item];
                    h.ease = Some((me.back().of(&At::new(it.at, it.rot)), 0.0));
                }
            }
            p.next = old;
        }
        let near = if p.done { 1.0 - smooth((p.t - HANDOVER - 0.06) / (PASSED - HANDOVER - 0.06)) } else { smooth(p.t / (HANDOVER - 0.08)) };
        let (give, take) = if p.done { (&p.next, &self.hands.held) } else { (&self.hands.held, &p.next) };
        let mut out = [None; 2];
        for k in 0..2 {
            // the thing in the middle, as the one that gives it holds it there
            let Some(g) = &give[k] else { continue };
            let it = &s.stage.items[g.item];
            let (w, m) = self.between(l, it, g, k);
            let Some(n) = &take[1 - k] else { continue };
            let had = self.hands.carry[k].clamp(0.0, 1.0);
            if !p.done {
                let r = self.rest(l, it, g).1[k];
                out[k] = Some((At::new(curve(r.p, (r.p + w.p) * 0.5 + l.face() * Vec3::Z * 0.06, w.p, near), r.q.slerp(w.q, near)), had + (1.0 - had) * smooth(p.t / 0.16), g.shape[k], 1.0));
            } else if out[k].is_none() && take[k].is_none() {
                out[k] = Some((w, near, OPEN.mix(&g.shape[k], 1.0 - smooth((p.t - HANDOVER) / 0.10)), near));
            }
            let j = 1 - k;
            let t = m.of(&n.hands[0].1);
            if p.done {
                let r = self.rest(l, it, n).1[j];
                out[j] = Some((At::new(curve(r.p, (r.p + t.p) * 0.5 + l.face() * Vec3::Z * 0.06, t.p, near), r.q.slerp(t.q, near)), 1.0, n.shape[j], 1.0));
            } else if give[j].is_none() {
                // it comes from a little farther out and closes on it
                let off = l.face() * Vec3::new([1.0f32, -1.0][j] * 0.07, 0.0, 0.0) * (1.0 - smooth((p.t - HANDOVER + 0.16) / 0.12));
                out[j] = Some((At::new(t.p + off, t.q), near, OPEN.mix(&n.shape[j], smooth((p.t - HANDOVER + 0.12) / 0.12)), near));
            }
        }
        // both had something: each hand opens and goes over to what the other one held
        if p.done && give.iter().flatten().count() == 2 {
            let u = smooth((p.t - HANDOVER) / 0.20);
            for k in 0..2 {
                if let (Some(o), Some(g)) = (&mut out[k], &give[k]) {
                    let w = self.between(l, &s.stage.items[g.item], g, k).0;
                    o.0 = w.mix(&o.0, u);
                    o.2 = OPEN.mix(&o.2, (2.0 * u - 1.0).abs());
                }
            }
        }
        for k in 0..2 {
            if let (Some(o), true) = (out[k], hand[k].1 <= 0.0) {
                hand[k] = o;
            }
        }
        if p.t < PASSED {
            self.hands.pass = Some(p);
        } else {
            for k in 0..2 {
                self.hands.carry[k] = self.hands.item(k).is_some() as i32 as f32;
            }
        }
    }

    // ---- away with it, on the move: the arm goes out and opens
    pub(super) fn toss(&mut self, s: &mut Scene, k: usize) {
        if self.hands.toss.is_none() {
            self.hands.toss = Some((k, 0.0));
        } else {
            self.let_go(s, k, None);
        }
    }
    pub(super) fn tossing(&mut self, s: &mut Scene, dt: f32) {
        let Some((k, t)) = self.hands.toss else { return };
        if t + dt >= TOSS || self.air {
            self.hands.toss = None;
            if self.hands.held[k].is_some() {
                let f = Quat::from_rotation_y(s.mover.as_ref().map_or(0.0, |m| m.facing()));
                let side = if self.hands.both() { 0.0 } else { [1.0f32, -1.0][k] * 0.7 };
                let push = s.going + f * Vec3::new(side, 0.1, 0.5);
                self.let_go(s, k, Some(push));
            }
        } else {
            self.hands.toss = Some((k, t + dt));
        }
    }
    pub(super) fn tossed(&self, k: usize, f: Quat) -> Vec3 {
        let Some((j, t)) = self.hands.toss else { return Vec3::ZERO };
        let two = self.hands.both();
        if j != k && !two {
            return Vec3::ZERO;
        }
        f * Vec3::new(if two { 0.0 } else { [1.0f32, -1.0][k] * 0.13 }, -0.03, if two { 0.14 } else { 0.12 }) * smooth(t / TOSS)
    }
}
