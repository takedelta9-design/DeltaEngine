// A player at the game: where they look from, what they press, and what their part of the screen shows. There is a place for two; the second
// one comes and goes while the world goes on. What each of them does in every picture is here, and it is the same for both: only one of the two
// is ever `me`, and to do something for the other one the two change places for that long (turn). The person goes along (NpcManager::turn).
use super::*;
use creator::act::{self, hands};
use creator::Scene;
use gamepad::{Pad, BTN_A, BTN_B, BTN_DPAD_DOWN, BTN_DPAD_UP, BTN_L3, BTN_LB, BTN_R3, BTN_X, BTN_Y};
use glam::{Quat, Vec2};
use npc::NpcManager;

// how near the camera over the shoulder comes and how far it goes: the wheel, and what a saved game may hold
pub const ORBIT: (f32, f32) = (1.2, 14.0);
pub const RED: [f32; 4] = [190.0 / 255.0, 96.0 / 255.0, 78.0 / 255.0, 1.0];

pub struct Seat {
    pub who: usize, // 0 the first player, 1 the second
    // the camera
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub focus: Vec3,
    pub orbit_dist: f32,
    pub arm: f32, // how far back the camera over the shoulder is at this moment
    pub trail: above::Follow,
    pub above: above::Above,
    // how they go
    pub walking: bool, // else they fly
    pub slow: bool,
    pub strafe: bool,
    pub rmb_down: bool,
    pub runs: bool,  // a click on the left stick lasts until they stand
    pub x_held: f32, // the take button of the controller: for so long it has been down; below 0 it has done its work
    pub rt_was: f32,
    pub emote_i: usize,
    pub death_i: usize,
    pub talk: ui_talk::Talk,
    pub talks_to: Option<u32>, // chosen from the list of a thing: whoever stands behind it (Npc::id)
    pub watched: bool, // somebody could see what their hands do
    pub seat: Option<folk::Seat>, // they sit there
    pub ride: Option<ride::Ride>, // what they steer in place of their legs, or sit in
    // what lies and stands round them
    pub trunks_at: Vec2,
    pub trunks_asked: Option<(Asked, Option<Asked>)>, // what stands and what lies about
    pub astray: bool, // the place the simulation counts from moved while the camera was far from the player
    pub arrived: u32, // pictures since they were put down somewhere else (visit)
    pub world_key: [f32; params::WORLD_KEY_LEN], // the land that was known then
    pub lifted: usize, // so many things of the forest were taken, the last time the others were told
    pub trample: motes::Trample,
    pub prev_ragdoll: &'static str,
    // what the screen says
    pub last_key: Option<(String, String, f32)>, // which, what came of it, when
    pub said: (String, f32),
    pub dead: f32, // seconds since they died
    pub fade: f32, // 1: nothing is seen yet, 0: everything
}
// What a player asks for in this picture, whichever way they ask for it
#[derive(Clone, Copy, Default)]
pub struct Wish {
    pub ahead: f32,
    pub side: f32,
    pub up: f32, // in flight
    pub wheel: f32, // and at a wheel (ride.rs): right of the middle, and the pedals: forwards 1, the brake and backwards -1
    pub gas: f32,
    pub hand: bool, // the brake one pulls: Space or X, as long as it is held
    pub fast: bool,
    pub slowly: bool, // the stick is only pushed a little
    pub guard: bool,  // the fighting stance: facing ahead, never faster than a jog
    pub strafe: bool,
    pub menu: bool, // something is open that takes the keys away
    pub bag: bool,
    pub pointer: (Vec2, f32), // the mouse on their part of the window, 0..1 from the left and the top, and how many times as wide as high that is
}
// What keys, the pad and the menu can make the character do: all through press, so that all do the same
#[derive(Clone, Copy)]
pub enum Press {
    Jump,
    Hop,
    Crouch,
    Emote,
    Fall,
    Pace,
    Ragdoll,
    Shove(f32), // the character is shoved: to try how they keep their balance
    Search, // look through a bag
    Use,
    Down,
    Swap,
    Push, // they shove what stands before them
}
// what a step of the world did, for those who show it, let it be felt and keep the time
#[derive(Default)]
pub struct Came {
    pub ticked: bool, // the people went on
    pub says: Vec<(usize, String)>, // to whom, of their own day (daily.rs)
    pub hours: f32, // that a player has worked for somebody
    pub dead: Vec<(usize, String)>, // whom which player has just killed
    pub rumble: Vec<(usize, f32, f32, f32)>,
}
impl Seat {
    pub fn new(who: usize, above: above::Above) -> Seat {
        Seat {
            who, pos: Vec3::ZERO, yaw: std::f32::consts::FRAC_PI_2, pitch: -0.18, focus: Vec3::ZERO, orbit_dist: 3.6, arm: 3.6, trail: Default::default(), above,
            walking: true, slow: false, strafe: false, rmb_down: false, runs: false, x_held: 0.0, rt_was: 0.0, emote_i: 0, death_i: 0, talk: Default::default(), talks_to: None, watched: false, seat: None, ride: None,
            trunks_at: Vec2::ZERO, trunks_asked: None, astray: false, arrived: 99, lifted: 0, trample: Default::default(), prev_ragdoll: "anim",
            last_key: None, said: (String::new(), 0.0), dead: 0.0, world_key: [0.0; params::WORLD_KEY_LEN], fade: 0.0,
        }
    }
    // behind their person, from the next picture on
    pub fn behind(&mut self, sc: &Scene) {
        self.focus = sc.world_hips() + Vec3::Y * 0.42;
        self.pos = self.focus + Vec3::new(0.0, 0.85, -3.5);
        (self.walking, self.ride, self.trunks_at) = (true, None, sc.place);
    }
    // seen from above, on foot
    pub fn over(&self) -> bool {
        self.above.on && self.walking
    }
    // which way they look, and what is to the right of that
    pub fn ways(&self) -> (Vec3, Vec3) {
        let fwd = Vec3::new(self.yaw.cos() * self.pitch.cos(), self.pitch.sin(), self.yaw.sin() * self.pitch.cos());
        (fwd, fwd.cross(Vec3::Y).normalize_or(Vec3::X))
    }
    pub fn tilt(&self) -> (f32, f32) {
        if self.walking { (-1.15, 0.85) } else { (-1.55, 1.55) }
    }
    pub fn fov(&self, set: f32) -> f32 {
        if self.over() { above::FOV } else { self.ride.as_ref().map_or(set, |r| r.fov(set)) }
    }
    // the right stick: they look round. From above it says where they look and aim; with LB held that view comes closer and goes away
    pub fn look(&mut self, pad: &Pad, dt: f32) {
        let speed = 2.6;
        self.yaw += pad.rx * speed * dt;
        let (lo, hi) = self.tilt();
        self.pitch = (self.pitch + pad.ry * speed * 0.78 * dt).clamp(lo, hi);
        self.above.pad |= pad.lx.hypot(pad.ly).max(pad.rx.hypot(pad.ry)) > 0.3;
        let zoom = pad.down(BTN_LB);
        if zoom {
            self.above.zoom(pad.ry * 9.0 * dt);
        }
        let (s, c) = above::YAW.sin_cos();
        self.above.stick = if zoom || pad.rx.hypot(pad.ry) < 0.3 { Vec2::ZERO } else { Vec2::new(c, s) * pad.ry + Vec2::new(-s, c) * pad.rx };
    }
    // the buttons, while nothing is open that wants them for itself: what they are to do
    pub fn buttons(&mut self, pad: &Pad, dt: f32) -> Vec<(&'static str, Press)> {
        let mut o = vec![];
        if self.talk.open() {
            for (b, by) in [(BTN_DPAD_UP, -1), (BTN_DPAD_DOWN, 1)] {
                if pad.just_pressed(b) {
                    self.talk.step(by);
                }
            }
            if pad.just_pressed(BTN_A) || pad.just_pressed(BTN_X) {
                self.talk.choose();
            } else if pad.just_pressed(BTN_B) {
                self.talk.back();
            }
            self.x_held = 0.0;
            return o;
        }
        for (b, name, p) in [(BTN_A, "A", Press::Jump), (BTN_B, "B", Press::Crouch), (BTN_Y, "Y", Press::Swap), (BTN_R3, "R3", Press::Pace), (BTN_DPAD_UP, "Cross up", Press::Emote), (BTN_DPAD_DOWN, "Cross down", Press::Search)] {
            if pad.just_pressed(b) {
                o.push((name, p));
            }
        }
        if pad.rt > 0.5 && self.rt_was <= 0.5 {
            o.push(("RT", Press::Push));
        }
        // take it with a tap, put down what is held with a longer press
        if pad.just_pressed(BTN_X) {
            self.x_held = 1e-4;
        } else if self.x_held > 0.0 {
            self.x_held += dt;
            if pad.just_released(BTN_X) {
                o.push(("X", Press::Use));
                self.x_held = 0.0;
            } else if self.x_held > 0.35 {
                // (at a wheel it is the brake that is held)
                if self.ride.is_none() {
                    o.push(("X, held", Press::Down));
                }
                self.x_held = 0.0;
            }
        }
        o
    }
    // what the controller asks for. menu: something is open that takes it away
    pub fn wish(&self, pad: &Pad, menu: bool) -> Wish {
        if menu {
            return Wish { menu, ..Default::default() };
        }
        let push = pad.lx.hypot(pad.ly);
        Wish {
            ahead: pad.ly,
            side: pad.lx,
            up: pad.rt - pad.lt,
            wheel: pad.lx,
            gas: pad.rt - pad.lt,
            hand: pad.down(BTN_X),
            fast: self.runs || (!self.walking && pad.down(BTN_L3)),
            slowly: pad.connected && push > 0.05 && push < 0.52,
            guard: self.rmb_down || pad.connected && pad.lt > 0.35,
            strafe: self.strafe || pad.down(BTN_LB) && !self.over(),
            ..Default::default()
        }
    }
    // Their person is told where to go and what to look at; a camera without one flies. How near they look at the people from there
    fn walk(&mut self, w: &Wish, sc: &mut Scene, still: bool, dt: f32) -> Vec3 {
        if self.over() {
            (self.yaw, self.pitch) = (above::YAW, self.above.pitch());
        }
        let (fwd, right) = self.ways();
        let (ahead, side) = (w.ahead.clamp(-1.0, 1.0), w.side.clamp(-1.0, 1.0));
        if !self.walking {
            self.fly(w, dt);
            return self.pos;
        }
        if let Some(r) = &mut self.ride {
            // (their person sits)
            r.asks = *w;
            let near = r.seated().unwrap_or(self.focus - fwd * r.back(self.orbit_dist));
            if !still {
                sc.set_world_steer(Vec2::ZERO, None, 1, (near, fwd));
            }
            return if self.over() { self.above.as_near(self.focus) } else { near };
        }
        let over = self.over();
        let fwd_xz = Vec2::new(fwd.x, fwd.z).normalize_or(Vec2::Y);
        let raw = fwd_xz * ahead + Vec2::new(right.x, right.z).normalize_or(Vec2::X) * side;
        let mag = raw.length();
        let go = if mag > 0.05 { raw / mag } else { Vec2::ZERO };
        let gait = if w.fast && !w.guard {
            2
        } else if self.slow || w.slowly {
            0
        } else {
            1
        };
        let strafe = !w.menu && (w.strafe || w.guard);
        let mut face = strafe.then(|| fwd_xz.x.atan2(fwd_xz.y));
        let mut near = self.focus - fwd * self.orbit_dist;
        let mut sight = (near, fwd);
        if over {
            let hips = sc.world_hips();
            let a = &mut self.above;
            a.aim = if w.bag || w.menu {
                None
            } else if a.pad {
                (a.stick.length() > 0.3).then(|| hips + Vec3::new(a.stick.x, -0.12, a.stick.y).normalize() * 4.0)
            } else {
                a.pointed(self.focus, w.pointer.0, w.pointer.1)
            };
            sight = a.sight(sc.world_head(), sc.world_facing());
            face = (strafe || a.turn > 0.0 && !w.menu || a.pad && a.stick.length() > 0.3).then(|| a.face(Vec2::new(hips.x, hips.z)).unwrap_or(sc.world_facing()));
            near = a.as_near(self.focus);
            a.step(self.focus, w.guard, dt);
        }
        if !still {
            sc.world_guard(w.guard);
            sc.set_world_steer(go, face, gait, sight);
        }
        near
    }
    // the middle of their picture goes with what they drive
    pub fn follow(&mut self, dt: f32) {
        let over = self.over();
        let Some(r) = &mut self.ride else { return };
        let yaw = r.step(self.yaw, dt);
        self.focus = r.middle(over, self.above.far);
        if over {
            self.above.fast = r.fast();
            self.above.step(self.focus, false, dt);
        } else {
            self.yaw = yaw;
        }
    }
    pub fn fly(&mut self, w: &Wish, dt: f32) {
        let (fwd, right) = self.ways();
        let alt = (self.pos.y - world::land(self.pos.x, self.pos.z).0).max(1.0);
        let speed = (12.0 + alt * 0.9) * if w.fast { 6.0 } else { 1.0 };
        self.pos += (fwd * w.ahead.clamp(-1.0, 1.0) + right * w.side.clamp(-1.0, 1.0) + Vec3::Y * w.up) * speed * dt;
        // down through the surface of the sea, a lake or a river, but not into the bed
        self.pos.y = self.pos.y.max(downtown::ground(self.pos.x, self.pos.z) + 0.35);
    }
    // The camera of this picture, once the step has been made
    pub fn see(&mut self, sc: Option<&Scene>, dt: f32) -> Cam {
        let (fwd, _) = self.ways();
        if !self.walking || sc.is_none() && self.ride.is_none() {
            return Cam { pos: self.pos, fwd };
        }
        let over = self.over();
        if let Some(eye) = self.ride.as_ref().and_then(|r| r.seated()).filter(|_| !over) {
            self.pos = eye;
            return Cam { pos: eye, fwd };
        }
        let back = self.ride.as_ref().map_or(self.orbit_dist, |r| r.back(self.orbit_dist));
        let mut eye = if over { self.above.eye(self.focus) } else { self.focus - fwd * back };
        if !over {
            let room = sc.and_then(|sc| sc.stage.ray(self.focus, -fwd, back + 0.15)).map_or(back, |hit| (hit.distance(self.focus) - 0.15).max(0.55));
            self.arm = above::arm(self.arm, room, dt);
            eye = self.focus - fwd * self.arm;
        }
        // over the land, and over the water too while they are above it: a look upwards does not take the camera under
        let (bed, water) = (downtown::ground(eye.x, eye.z), world::land(eye.x, eye.z).1);
        eye.y = eye.y.max(if self.focus.y > water { (bed + 0.25).max(water + 0.2) } else { bed + 0.25 });
        self.pos = eye;
        Cam { pos: eye, fwd: if over { self.above.fwd() } else { (self.focus - eye).normalize_or(fwd) } }
    }
}
// The two players change places, and once more to get back. False: there is only one
pub fn turn(me: &mut Seat, other: &mut Option<Box<Seat>>, sc: &mut Scene, npcs: &mut NpcManager) -> bool {
    let Some(o) = other.as_mut().filter(|_| npcs.guest.is_some()) else { return false };
    std::mem::swap(me, o);
    npcs.turn(sc);
    true
}
// Whoever plays, and the people round them
pub struct Table<'a> {
    pub me: &'a mut Seat,
    pub other: &'a mut Option<Box<Seat>>,
    pub sc: &'a mut Scene,
    pub st: &'a studio::Studio,
    pub npcs: &'a mut NpcManager,
    pub folk: &'a mut folk::Folk,
}
impl Table<'_> {
    pub fn turn(&mut self) -> bool {
        turn(self.me, self.other, self.sc, self.npcs)
    }
    // the same for the second player, if there is one
    pub fn second<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> Option<T> {
        self.turn().then(|| {
            let x = f(self);
            self.turn();
            x
        })
    }
    // A key does something. What the screen is to say of it, and how hard the controller shakes
    pub fn press(&mut self, key: &str, p: Press, now: f32) -> (Option<(String, [f32; 4])>, Option<(f32, f32, f32)>) {
        let (me, sc) = (&mut *self.me, &mut *self.sc);
        let mine = ui_kit::PLAYER_COLORS[me.who];
        if sc.hunger.dead() {
            return (None, None);
        }
        if let Some(r) = &mut me.ride {
            if let (Press::Crouch | Press::Pace, true) = (p, r.eye.is_some()) {
                r.inside ^= true;
                return (None, None);
            }
            // (Space is the handbrake; the controller has X for that, and A is free)
            let p = if matches!(p, Press::Jump) && key == "A" { Press::Hop } else { p };
            if let Some(did) = roads::pressed(me, p) {
                me.last_key = Some((key.to_string(), did.into(), now));
            }
            return (None, None);
        }
        if let (Press::Use | Press::Jump | Press::Hop | Press::Crouch, true) = (p, sc.settle.is_some()) {
            sc.get_up();
            me.last_key = Some((key.to_string(), "Gets up".into(), now));
            return (None, None);
        }
        if sc.settle.is_some() && !matches!(p, Press::Pace) {
            return (None, None); // (their hands rest)
        }
        // in a lift: a storey up or down
        if let (Some(by), true) = (match p { Press::Use => Some(1), Press::Down => Some(-1), _ => None }, sc.on_their_feet()) {
            if let Some(st) = inside::send(sc.place, sc.act_ground(), by) {
                me.last_key = Some((key.to_string(), format!("Floor {st}"), now));
                return (None, None);
            }
        }
        if let (Press::Use, true) = (p, sc.act.hands.idle() && sc.on_their_feet()) {
            // somebody stands before them: they are spoken to. Or, where there is something to be done as well, that is one thing in the list
            let what = if fits(sc) { daily::spot(me.who, sc, self.folk) } else { None };
            if let Some(k) = folk::before(self.npcs, sc) {
                if let Some(mut s) = what {
                    let n = &self.npcs.npcs[k];
                    s.offers.insert(0, daily::Offer::talk(&called(n, self.folk), n.id));
                    me.talk.at(s);
                    me.last_key = Some((key.to_string(), "Looks what can be done".into(), now));
                    return (None, None);
                }
                me.talk.begin(self.folk, self.npcs, k);
                me.last_key = Some((key.to_string(), "Talk".into(), now));
                return (None, None);
            }
            // or something that is good for something
            if let Some(s) = what {
                me.talk.at(s);
                me.last_key = Some((key.to_string(), "Looks what can be done".into(), now));
                return (None, None);
            }
            if sc.act.near.is_none() && sc.act.hands.open() == [true; 2] && roads::gets_on(me, sc) {
                me.last_key = Some((key.to_string(), "Gets on".into(), now));
                return (None, None);
            }
            if let Some(s) = seat(self.folk, sc) {
                self.folk.sit(me.who, s.0);
                sc.sit_down(s.1);
                me.seat = Some(s);
                me.last_key = Some((key.to_string(), "Sits down".into(), now));
                return (None, None);
            }
        }
        let mut shakes = None;
        // what came of it, and whether to show it on the screen
        let (did, show) = match p {
            Press::Jump => (sc.world_jump(), None),
            Press::Hop => (sc.world_hop(), None),
            Press::Crouch => (sc.world_crouch(), None),
            Press::Emote => {
                let i = me.emote_i % 8;
                match sc.world_emote(i) {
                    Ok(()) => {
                        me.emote_i += 1;
                        (if i < 4 { format!("Fidget {}", i + 1) } else { format!("Conversation {}", i - 3) }, Some(mine))
                    }
                    Err(why) => (format!("No emote: {why}"), Some(mine)),
                }
            }
            Press::Fall => {
                let d = me.death_i % 4;
                match sc.world_death(d) {
                    Ok(true) => {
                        me.death_i += 1;
                        (format!("Collapse ({})", ["Fwd", "Back", "Left", "Right"][d]), Some(RED))
                    }
                    Ok(false) => ("Getting up".to_string(), Some(mine)),
                    Err(why) => (format!("No fall: {why}"), Some(RED)),
                }
            }
            Press::Pace => {
                me.slow = !me.slow;
                (if me.slow { "Walk pace" } else { "Jog pace" }.to_string(), Some(mine))
            }
            Press::Ragdoll => {
                sc.stage.bodies = !sc.stage.bodies;
                self.npcs.sync_environment(sc);
                (if sc.stage.bodies { "Ragdoll physics ON" } else { "Ragdoll physics OFF" }.to_string(), Some(mine))
            }
            Press::Use | Press::Down | Press::Swap => {
                match p {
                    Press::Use => act::use_it(sc, None),
                    Press::Down => hands::drop_it(sc),
                    _ => hands::swap_it(sc),
                }
                (["Use", "Put down", "Other hand"][match p { Press::Use => 0, Press::Down => 1, _ => 2 }].to_string(), None)
            }
            Press::Push => (if hands::shove(sc) { if sc.act.hands.strikes() { "Strikes" } else { "Shoves" } } else { "No shove now" }.to_string(), None),
            Press::Search => match hands::search(sc) {
                Ok(()) => ("Looks through the bag".to_string(), None),
                Err(why) => (why, Some(mine)),
            },
            Press::Shove(f) => {
                sc.world_poke(f);
                let hard = f >= 900.0;
                shakes = Some(if hard { (0.85, 0.95, 0.32) } else { (0.40, 0.55, 0.16) });
                (format!("Shove {f:.0} N"), Some(if hard { RED } else { mine }))
            }
        };
        me.last_key = Some((key.to_string(), did.clone(), now));
        (show.map(|c| (did, c)), shakes)
    }
    // A step of the world and of everybody who plays in it. Paused, only the cameras move
    pub fn step(&mut self, w: [Wish; 2], paused: bool, dt: f32) -> Came {
        let mut came = Came::default();
        let eye = self.me.walk(&w[0], self.sc, paused, dt);
        if let Some((eye, over)) = self.second(|t| (t.me.walk(&w[1], t.sc, paused, dt), t.me.over())) {
            let g = self.npcs.guest.as_mut().unwrap();
            (g.eye, g.over) = (eye, over);
        }
        // (from a flight far away the people are left alone, unless somebody walks among them)
        if paused || !(self.me.walking || self.other.is_some() || self.me.pos.distance_squared(self.sc.world_hips()) < 160.0 * 160.0) {
            return came;
        }
        if !self.me.walking {
            if std::mem::take(&mut self.me.astray) {
                let (at, yaw, high) = (self.sc.place, self.sc.world_facing(), self.sc.act.ground());
                self.sc.place_world_high(at, yaw, high);
            }
            let (fwd, _) = self.me.ways();
            self.sc.set_world_steer(Vec2::ZERO, None, 1, (self.me.pos, fwd));
        }
        came.ticked = true;
        roads::step(self, &w, &mut came, dt);
        self.folk.tick(self.npcs, self.sc, self.st, dt, self.me.over());
        if self.me.walking {
            self.talks(&mut came, dt);
        }
        self.second(|t| t.talks(&mut came, dt));
        let hit = self.npcs.step_all(self.sc, self.st, eye, dt);
        if self.me.walking {
            self.felt(&mut came, hit, dt);
        }
        let hit = self.npcs.guest.as_ref().map_or(0.0, |g| g.hit);
        self.second(|t| t.felt(&mut came, hit, dt));
        came
    }
    fn talks(&mut self, came: &mut Came, dt: f32) {
        self.me.talk.tick(self.folk, self.npcs, self.sc, dt);
        let warmth = std::mem::take(&mut self.me.talk.warmth);
        self.sc.daily.gets(daily::COMPANY, warmth);
        let (p, high) = (self.sc.place, self.sc.act_ground());
        self.me.watched = self.npcs.npcs.iter().any(|n| {
            let d = p - n.scene.place;
            let f = n.scene.world_facing();
            d.length() < 9.0 && (n.scene.act_ground() - high).abs() < 1.5 && !n.scene.hunger.dead() && d.dot(Vec2::new(f.sin(), f.cos())) > 0.1 * d.length()
        });
        if let Some(t) = daily::step(self.me, self.sc, self.folk, dt) {
            came.says.push((self.me.who, t));
        }
        if let Some(k) = self.me.talks_to.take().and_then(|id| self.npcs.npcs.iter().position(|n| n.id == id && n.scene.place.distance(p) < 3.0)) {
            self.me.talk.begin(self.folk, self.npcs, k);
        }
        // the hours the player has worked for somebody: for the sun, the weather and the stomach
        let h = std::mem::take(&mut self.me.talk.passed);
        if h > 0.0 {
            self.folk.clock += h as f64;
            came.hours += h;
            self.sc.hunger.step(h, false);
        }
    }
    // what the step did to one of them, and the middle of their picture
    fn felt(&mut self, came: &mut Came, npc_hit: f32, dt: f32) {
        let (me, sc) = (&mut *self.me, &mut *self.sc);
        let who = me.who;
        let mut shake = |a: f32, b: f32, secs: f32| came.rumble.push((who, a, b, secs));
        if let Some(f) = sc.act.hands.struck.take() {
            let hit = self.npcs.shoved(sc, f);
            let harm = std::mem::take(&mut sc.act.hands.harm);
            match hit {
                Some(id) if harm > 0.0 => if let Some(who) = self.folk.beaten(self.npcs, sc, who, id, harm) {
                    came.dead.push((me.who, who));
                },
                Some(id) => self.folk.shoved(self.npcs, id),
                None => {}
            }
            let hit = hit.is_some();
            shake(if hit { 0.55 } else { 0.15 }, if hit { 0.70 } else { 0.25 }, 0.12);
        }
        // a branch or a stone was taken: it is in nobody's way there any more
        if sc.stage.taken.len() != me.lifted {
            me.lifted = sc.stage.taken.len();
            self.npcs.sync_environment(sc);
        }
        if me.seat.is_some() && sc.settle.is_none() {
            me.seat = None;
            self.folk.sits_no_more(me.who);
        }
        if let Some(r) = &mut me.ride {
            r.two = self.other.is_some();
            me.follow(dt);
        } else {
            let target = sc.world_hips() + Vec3::Y * 0.42;
            me.above.fast = 0.0;
            me.focus = me.trail.step(me.focus, target, me.over(), dt);
        }
        let bump = sc.stage.bump.length().max(npc_hit);
        if bump > 1.5 {
            let kv = ((bump - 1.3) / 3.5).clamp(0.25, 0.92);
            shake(kv * 0.75, kv, 0.16);
        }
        let now = sc.world_ragdoll_state();
        if now == "fall" && me.prev_ragdoll != "fall" {
            shake(0.80, 0.90, 0.28);
        }
        me.prev_ragdoll = now;
    }
}
// a free place next to somebody, for one who comes: where, which way they look, how high
pub fn beside(p: &Scene) -> (Vec2, f32, f32) {
    let (yaw, high) = (p.world_facing(), p.act.ground());
    let from = Vec3::new(p.place.x, high + 0.9, p.place.y);
    let free = |a: f32| { let d = Quat::from_rotation_y(yaw + a) * Vec3::Z; p.stage.ray(from, d, 1.5).is_none().then_some(d) };
    let d = [1.57, -1.57, 3.14, 0.8, -0.8, 2.4, -2.4, 0.0].into_iter().find_map(free).unwrap_or(Vec3::ZERO);
    (p.place + Vec2::new(d.x, d.z) * 1.1, yaw, high)
}
// their hands are free, and what lies in reach is not something to be picked up
fn fits(sc: &Scene) -> bool {
    let picks = match sc.act.near { None => false, Some(act::Thing::Item(i)) => sc.stage.items.get(i).is_none_or(|i| i.place != crate::creator::goods::Place::Stands), Some(_) => true };
    !picks && sc.act.hands.open() == [true; 2]
}
// where they could sit down now: with nothing in their hands and nothing else within reach
fn seat(folk: &folk::Folk, sc: &Scene) -> Option<folk::Seat> {
    let free = sc.act.near.is_none() && sc.act.hands.open() == [true; 2];
    if free { folk.seat(sc) } else { None }
}
fn called(n: &npc::Npc, folk: &folk::Folk) -> String {
    match &n.folk { Some(f) if folk.known.contains_key(&f.who) => f.name.clone(), Some(f) if f.woman => "the woman".into(), _ => "the man".into() }
}
// ---------------------------------------------------------------- their part of the window
// What is in reach and in the hands, what the people around call out, whom one could talk to, the talk and the inventory
pub fn part_of(ctx: &mut ui_kit::UiCtx, vp: ui_kit::Rect, me: &mut Seat, p: &Scene, npcs: &NpcManager, folk: &folk::Folk, cam: &Cam, fov: f32) -> ui_bag::Asked {
    let v = ui_bag::view(p);
    let (side, tan) = (cam.fwd.cross(Vec3::Y).normalize_or(Vec3::X), (fov.to_radians() * 0.5).tan());
    let on = |at: Vec3, edge: f32| {
        let d = at - cam.pos;
        let z = d.dot(cam.fwd);
        let (x, y) = (d.dot(side) / (z * tan * vp.w / vp.h), d.dot(side.cross(cam.fwd)) / (z * tan));
        (z > 0.2 && x.abs() < edge && y.abs() < edge).then_some((vp.x + (x * 0.5 + 0.5) * vp.w, vp.y + (0.5 - y * 0.5) * vp.h))
    };
    let mark = p.act.near.map(|n| act::where_is(&p.stage, n, p.place)).and_then(|at| on(at, 1.0));
    let on = |at: Vec3| on(at, 0.95);
    for n in npcs.npcs.iter().filter(|n| !n.hidden) {
        let Some((t, left)) = n.folk.as_ref().and_then(|f| f.say.as_ref()).filter(|s| !s.0.is_empty()) else { continue };
        if n.scene.place.distance(p.place) < 14.0 {
            if let Some(at) = on(n.scene.world_head() + Vec3::Y * 0.28) {
                ctx.scope_viewport(me.who, vp, |ctx| ui_talk::call(ctx, at, t, (left * 2.0).min(1.0)));
            }
        }
    }
    let talks = me.talk.open() || me.talk.show > 0.02;
    let thing = if talks || !fits(p) { None } else { daily::spot(me.who, p, folk) };
    let (hint, mark) = match folk::before(npcs, p).filter(|_| p.act.hands.idle() && thing.is_none()) {
        _ if talks => (None, None),
        _ if me.ride.is_some() => (None, None),
        _ if p.settle.is_some() => (Some(("Get up", String::new(), true)), None),
        Some(k) => {
            let n = &npcs.npcs[k];
            (Some(("Talk to", called(n, folk), true)), on(n.scene.world_head() + Vec3::Y * 0.26))
        }
        None if p.act.near.is_none() && p.act.hands.open() == [true; 2] && roads::with(|r| r.hint(p)).is_some() => {
            let (does, what) = roads::with(|r| r.hint(p)).unwrap();
            (Some((does, what.to_string(), true)), None)
        }
        None if thing.is_some() => {
            let s = thing.unwrap();
            (Some(("Use", s.name.clone(), true)), on(s.at))
        }
        None => match seat(folk, p) {
            Some(s) => { let at = world::to_local2(s.1.at); (Some(("Sit down", String::new(), true)), on(Vec3::new(at.x, p.act.ground() + s.1.high, at.y))) }
            None => {
                let f = p.world_facing();
                let look = Vec2::new(f.sin(), f.cos());
                (hands::hint(p).or_else(|| yards::works::sign(world::to_abs2(p.place), look).or_else(|| family::plate(world::to_abs2(p.place), look)).map(|t| ("", t, false))), mark)
            }
        },
    };
    ui_bag::hud(ctx, me.who, vp, &ui_bag::Seen { hint, mark, view: &v });
    daily::draw(ctx, me, p, folk, vp);
    me.talk.draw(ctx, me.who, vp);
    ui_bag::draw(ctx, me.who, vp, &v, &|t, to| hands::may(p, t, to))
}
