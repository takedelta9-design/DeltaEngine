// The view from above: always from the same side, through a narrow lens from far away, so that it looks nearly isometric. The pointer is free and
// says where the character looks, aims and reaches; what hangs over them or stands before them is opened by the shaders (cut_k in common.wgsl).
// Debug switches to the view over the shoulder and back.
use super::*;
use glam::Vec2;

pub const YAW: f32 = std::f32::consts::FRAC_PI_4; // as App::yaw: the camera looks this way
pub const FOV: f32 = 30.0;
const PITCH: f32 = 0.74;
const ZOOM: (f32, f32) = (11.0, 62.0);

pub struct Above {
    pub on: bool,
    pub far: f32, // metres from the camera to the player
    want: f32,
    pitch: f32,
    lean: Vec2,          // when they aim, the picture moves on towards the pointer
    pub pad: bool,       // the controller was used last, not the mouse
    pub stick: Vec2,     // where its right stick points on the land
    pub fast: f32,       // m/s of what they drive: the picture draws back
    pub turn: f32,       // after a click they face the pointer for so many seconds
    pub aim: Option<Vec3>, // what the pointer or the stick points at
    room: (u32, f32, f32), // the house they are in, + 1; the storey; how far its roof and walls are opened
}
impl Above {
    pub fn new(on: bool) -> Above {
        Above { on, far: 25.0, want: 25.0, pitch: PITCH, lean: Vec2::ZERO, pad: false, stick: Vec2::ZERO, fast: 0.0, turn: 0.0, aim: None, room: (0, 0.0, 0.0) }
    }
    pub fn zoom(&mut self, steps: f32) {
        self.want = (self.want * 0.88f32.powf(steps)).clamp(ZOOM.0, ZOOM.1);
    }
    // how far they have set it, to be written down with the game; and set to that again, without the way there
    pub fn kept(&self) -> f32 {
        self.want
    }
    pub fn restore(&mut self, far: f32) {
        (self.far, self.want) = (far.clamp(ZOOM.0, ZOOM.1), far.clamp(ZOOM.0, ZOOM.1));
    }
    pub fn pitch(&self) -> f32 {
        -self.pitch
    }
    pub fn fwd(&self) -> Vec3 {
        Vec3::new(YAW.cos() * self.pitch.cos(), -self.pitch.sin(), YAW.sin() * self.pitch.cos())
    }
    fn mid(&self, focus: Vec3) -> Vec3 {
        focus + Vec3::new(self.lean.x, 0.0, self.lean.y)
    }
    pub fn eye(&self, focus: Vec3) -> Vec3 {
        self.mid(focus) - self.fwd() * self.far
    }
    // for whoever decides by distance how finely something is drawn: through the narrow lens everything looks this much nearer
    pub fn as_near(&self, focus: Vec3) -> Vec3 {
        focus - self.fwd() * self.far * 0.46
    }
    // focus: the player's shoulders; aims: they are in the fighting stance
    pub fn step(&mut self, focus: Vec3, aims: bool, dt: f32) {
        self.far += (self.want * (1.0 + (self.fast * 0.02).min(0.7)) - self.far) * (1.0 - (-dt * if self.fast > 0.0 { 2.0 } else { 9.0 }).exp());
        self.turn = (self.turn - dt).max(0.0);
        let to = self.aim.filter(|_| aims).map_or(Vec2::ZERO, |p| (Vec2::new(p.x - focus.x, p.z - focus.z) * 0.30).clamp_length_max(self.far * 0.17));
        self.lean += (to - self.lean) * (1.0 - (-dt * 5.0).exp());
        // before a steep slope the camera climbs, so that no hill stands between it and the player
        let need = (1..=10).map(|i| {
            let s = self.far * i as f32 * 0.1 * PITCH.cos();
            let (x, z) = (focus.x - YAW.cos() * s, focus.z - YAW.sin() * s);
            (world::land(x, z).0 + 1.6 - focus.y).atan2(s)
        });
        let pitch = need.fold(PITCH, f32::max).min(1.38);
        self.pitch += (pitch - self.pitch) * (1.0 - (-dt * 3.0).exp());
    }
    // the place on the land under the pointer. at: from the left and the top, 0..1
    pub fn pointed(&self, focus: Vec3, at: Vec2, aspect: f32) -> Option<Vec3> {
        let (f, eye) = (self.fwd(), self.eye(focus));
        let side = f.cross(Vec3::Y).normalize();
        let tan = (FOV.to_radians() * 0.5).tan();
        let d = (f + side * ((at.x * 2.0 - 1.0) * tan * aspect) + side.cross(f) * ((1.0 - at.y * 2.0) * tan)).normalize();
        if d.y > -0.05 {
            return None;
        }
        let mut p = focus - Vec3::Y * 1.3;
        for _ in 0..5 {
            p = eye + d * ((p.y - eye.y) / d.y).clamp(0.0, 400.0);
            let (h, w) = world::land(p.x, p.z);
            p.y = h.max(w);
        }
        Some(p)
    }
    // from where to where they look: what the hands reach for and the eyes follow goes by this instead of by the camera
    pub fn sight(&self, head: Vec3, facing: f32) -> (Vec3, Vec3) {
        let ahead = Vec3::new(facing.sin(), -0.30, facing.cos());
        let to = self.aim.map(|p| p + Vec3::Y * 0.12 - head).filter(|v| v.x.hypot(v.z) > 0.45).unwrap_or(ahead);
        (head, to.normalize())
    }
    pub fn face(&self, me: Vec2) -> Option<f32> {
        self.aim.map(|p| Vec2::new(p.x, p.z) - me).filter(|v| v.length() > 0.25).map(|v| v.x.atan2(v.y))
    }
    // what is opened round the player, for the shaders: from the camera
    pub fn cut(&self, hips: Vec3, feet: f32, eye: Vec3) -> [[f32; 4]; 2] {
        let p = hips + Vec3::Y * 0.2 - eye;
        [[p.x, p.y, p.z, (self.far * 0.36).clamp(7.0, 16.0)], [feet - eye.y, self.room.0 as f32, self.room.1, self.room.2]]
    }
    // who goes into a house has its roof taken off, and the walls before them lowered; behind them it closes again
    pub fn inside(&mut self, at: Option<(u32, usize)>, dt: f32) {
        let (house, storey, open) = &mut self.room;
        match at {
            Some((k, s)) => {
                if *house != k + 1 {
                    (*house, *open) = (k + 1, 0.0);
                } else if *storey != s as f32 {
                    *open = open.min(0.4);
                }
                *storey = s as f32;
                *open = (*open + dt * 3.5).min(1.0);
            }
            None => {
                *open = (*open - dt * 3.5).max(0.0);
                if *open == 0.0 {
                    *house = 0;
                }
            }
        }
    }
}

// The middle of the picture goes with them. It is a spring without swing: a change of pace is eased into, and a shove, or a body that is set
// right by half a metre in one frame, never jolts the picture. Seen from above it looks a little ahead of where they are going.
const FOLLOW: f32 = 20.0; // how stiff, over the floor
const RISE: f32 = 9.0; // and up and down, softer: the bob of the steps does not shake the picture
const AHEAD: f32 = 0.15; // seconds of their way that it looks ahead, from above

#[derive(Default)]
pub struct Follow {
    last: Vec3, // where they were
    pace: Vec2, // how fast they go, evened out
    vel: Vec3,  // and how fast the picture does
}
impl Follow {
    // focus: where the middle is now; to: what it is to show. Gives the new middle
    pub fn step(&mut self, focus: Vec3, to: Vec3, over: bool, dt: f32) -> Vec3 {
        if dt <= 0.0 {
            return focus;
        }
        let step = Vec2::new(to.x - self.last.x, to.z - self.last.z);
        self.last = to;
        // somewhere else altogether: there at once
        if focus.distance_squared(to) > 8.0 * 8.0 {
            (self.pace, self.vel) = (Vec2::ZERO, Vec3::ZERO);
            return to;
        }
        // (faster than anybody runs: they were put there, that says nothing about where they are going)
        let pace = if step.length() > 9.0 * dt { self.pace } else { step / dt };
        self.pace += (pace - self.pace) * (1.0 - (-dt * 4.0).exp());
        // the spring would trail behind by 2 / FOLLOW seconds of their way: that much it is aimed ahead, and from above a little more
        let on = self.pace * (2.0 / FOLLOW + if over { AHEAD } else { 0.0 });
        let aim = to + Vec3::new(on.x, 0.0, on.y);
        let w = Vec3::new(FOLLOW, RISE, FOLLOW);
        let off = focus - aim;
        let fade = Vec3::new((-w.x * dt).exp(), (-w.y * dt).exp(), (-w.z * dt).exp());
        let push = self.vel + w * off;
        self.vel = (self.vel - w * push * dt) * fade;
        aim + (off + push * dt) * fade
    }
}

// over the shoulder: how far back the camera is now. What comes between them pulls it in at once; when the way is free again it goes back gently
pub fn arm(was: f32, room: f32, dt: f32) -> f32 {
    if room <= was {
        room
    } else {
        was + (room - was) * (1.0 - (-dt * 5.0).exp())
    }
}

#[test]
fn camera_arm() {
    assert!(arm(3.6, 0.55, 1.0 / 60.0) == 0.55);
    let mut a = 0.55;
    let first = arm(a, 3.6, 1.0 / 60.0);
    assert!(first > a && first < 1.0);
    for _ in 0..120 {
        a = arm(a, 3.6, 1.0 / 60.0);
    }
    assert!((a - 3.6).abs() < 0.01);
}

#[test]
fn camera_follows() {
    let dt = 1.0 / 60.0;
    // running: from above it is a little ahead of them, over the shoulder right with them, and neither lags
    for (over, ahead) in [(true, AHEAD * 5.0), (false, 0.0)] {
        let (mut f, mut at, mut x) = (Follow::default(), Vec3::ZERO, 0.0);
        for _ in 0..240 {
            x += 5.0 * dt;
            at = f.step(at, Vec3::new(x, 0.0, 0.0), over, dt);
        }
        assert!((at.x - x - ahead).abs() < 0.08, "{over}: {}", at.x - x);
    }
    // they are set right by 0.8 m in one frame: the picture starts gently and does not swing past
    let (mut f, mut at, to) = (Follow::default(), Vec3::ZERO, Vec3::new(0.8, 0.0, 0.0));
    let (mut most, mut first) = (0.0f32, 0.0);
    for i in 0..90 {
        let was = at.x;
        at = f.step(at, to, true, dt);
        if i == 0 {
            first = at.x;
        }
        most = most.max(at.x - was);
    }
    assert!(first < 0.05 && most < 0.12 && at.x < 0.85 && (at.x - 0.8).abs() < 0.02, "{first} {most} {}", at.x);
    // far away (the map, a load): there at once
    assert!(f.step(at, Vec3::new(500.0, 0.0, 0.0), true, dt).x == 500.0);
}

#[test]
fn pointer_from_above() {
    let mut a = Above::new(true);
    let f = Vec3::new(3.0, 101.3, -7.0);
    // the middle of the picture shows the player, and up in the picture is away from the camera
    let eye = a.eye(f);
    assert!((eye.distance(f) - a.far).abs() < 1e-3 && eye.y > f.y + 10.0);
    let v = (f - eye).normalize();
    assert!(v.distance(a.fwd()) < 1e-4);
    assert!(a.fwd().dot(Vec3::new(YAW.cos(), 0.0, YAW.sin())) > 0.6);
    a.zoom(100.0);
    assert!(a.want == ZOOM.0);
    a.aim = Some(f + Vec3::new(5.0, -1.3, 0.0));
    assert!((a.face(Vec2::new(f.x, f.z)).unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    let s = a.sight(f, 0.0);
    assert!(s.1.x > 0.9 && s.1.y < 0.0);
}
