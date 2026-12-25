// Zero-dependency native Windows XInput controller engine (2 gamepad slots + dual-motor rumble + UI nav repeat).
// Dynamically loads xinput1_4.dll (fallback xinput1_3.dll / xinput9_1_0.dll) at runtime so zero extra crates or SDKs are required.

pub const MAX_PADS: usize = 2;
const PORTS: u32 = 4; // XInput numbers controllers from 0 to 3, and the only one there is may have any of these
// Asking XInput for a slot with no controller in it is slow, and Microsoft says to space those questions out: seconds until the next one
const LOOK_AGAIN: f32 = 2.0;

// Standard XInput button bitmasks
pub const BTN_DPAD_UP: u16 = 0x0001;
pub const BTN_DPAD_DOWN: u16 = 0x0002;
pub const BTN_DPAD_LEFT: u16 = 0x0004;
pub const BTN_DPAD_RIGHT: u16 = 0x0008;
pub const BTN_START: u16 = 0x0010;
pub const BTN_BACK: u16 = 0x0020;
pub const BTN_L3: u16 = 0x0040;
pub const BTN_R3: u16 = 0x0080;
pub const BTN_LB: u16 = 0x0100;
pub const BTN_RB: u16 = 0x0200;
pub const BTN_A: u16 = 0x1000;
pub const BTN_B: u16 = 0x2000;
pub const BTN_X: u16 = 0x4000;
pub const BTN_Y: u16 = 0x8000;

#[derive(Clone, Copy, Default, Debug)]
pub struct NavEvents {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub cancel: bool,
    pub reset: bool,
    pub tab_prev: bool,
    pub tab_next: bool,
    pub menu: bool,
    /// Continuous horizontal scrub value in [-1, 1] for smooth slider adjustment on controller
    pub scrub: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Pad {
    pub connected: bool,
    pub buttons: u16,
    pub prev_buttons: u16,
    /// Left stick (x: right+, y: up+) with radial deadzone and smooth response curve
    pub lx: f32,
    pub ly: f32,
    /// Right stick (x: right+, y: up+)
    pub rx: f32,
    pub ry: f32,
    /// Triggers in [0, 1]
    pub lt: f32,
    pub rt: f32,
    /// Navigation repeat timers [up, down, left, right]
    nav_hold: [f32; 4],
    pub nav: NavEvents,
    /// Seconds until an empty slot is asked about again
    wait: f32,
    /// Which of XInput's numbers the controller in this seat has
    port: u32,
    /// Rumble remaining seconds + motor strengths
    rumble_t: f32,
    rumble_lo: f32,
    rumble_hi: f32,
    /// True if any input occurred on this pad this frame (used for adaptive glyph switching)
    pub active_this_frame: bool,
    /// Buttons that were held while another window was in front: they count once they have been let go
    muted: u16,
}

impl Pad {
    pub fn down(&self, mask: u16) -> bool {
        self.connected && (self.buttons & mask) != 0
    }
    pub fn just_pressed(&self, mask: u16) -> bool {
        self.connected && (self.buttons & mask) != 0 && (self.prev_buttons & mask) == 0
    }
    pub fn just_released(&self, mask: u16) -> bool {
        self.connected && (self.buttons & mask) == 0 && (self.prev_buttons & mask) != 0
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct XInputGamepad {
        pub buttons: u16,
        pub left_trigger: u8,
        pub right_trigger: u8,
        pub thumb_lx: i16,
        pub thumb_ly: i16,
        pub thumb_rx: i16,
        pub thumb_ry: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct XInputState {
        pub packet_number: u32,
        pub gamepad: XInputGamepad,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct XInputVibration {
        pub left_motor: u16,
        pub right_motor: u16,
    }

    type GetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
    type SetStateFn = unsafe extern "system" fn(u32, *mut XInputVibration) -> u32;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    pub struct Api {
        get_state: Option<GetStateFn>,
        set_state: Option<SetStateFn>,
    }

    impl Api {
        pub fn load() -> Self {
            for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput1_3.dll\0", b"xinput9_1_0.dll\0"] {
                unsafe {
                    let h = LoadLibraryA(dll.as_ptr());
                    if !h.is_null() {
                        let gs = GetProcAddress(h, b"XInputGetState\0".as_ptr());
                        let ss = GetProcAddress(h, b"XInputSetState\0".as_ptr());
                        if !gs.is_null() {
                            return Api {
                                get_state: Some(std::mem::transmute::<*mut c_void, GetStateFn>(gs)),
                                set_state: if ss.is_null() { None } else { Some(std::mem::transmute::<*mut c_void, SetStateFn>(ss)) },
                            };
                        }
                    }
                }
            }
            Api { get_state: None, set_state: None }
        }

        pub fn poll(&self, idx: u32) -> Option<XInputGamepad> {
            let f = self.get_state?;
            let mut st = XInputState::default();
            let res = unsafe { f(idx, &mut st) };
            if res == 0 { Some(st.gamepad) } else { None }
        }

        pub fn rumble(&self, idx: u32, lo: f32, hi: f32) {
            let Some(f) = self.set_state else { return };
            let mut vib = XInputVibration {
                left_motor: (lo.clamp(0.0, 1.0) * 65535.0) as u16,
                right_motor: (hi.clamp(0.0, 1.0) * 65535.0) as u16,
            };
            unsafe {
                f(idx, &mut vib);
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    #[derive(Clone, Copy, Default)]
    pub struct XInputGamepad {
        pub buttons: u16,
        pub left_trigger: u8,
        pub right_trigger: u8,
        pub thumb_lx: i16,
        pub thumb_ly: i16,
        pub thumb_rx: i16,
        pub thumb_ry: i16,
    }
    pub struct Api {
        pub there: [bool; 4], // there is no XInput here; the tests plug controllers in
    }
    impl Api {
        pub fn load() -> Self { Api { there: [false; 4] } }
        pub fn poll(&self, i: u32) -> Option<XInputGamepad> { self.there.get(i as usize)?.then(Default::default) }
        pub fn rumble(&self, _: u32, _: f32, _: f32) {}
    }
}

// Another window is in front: Windows goes on telling what the controller does, the game does not listen
fn unheard(away: bool, muted: &mut u16, g: &mut win::XInputGamepad) {
    if away {
        *muted |= g.buttons;
        *g = Default::default();
    } else {
        *muted &= g.buttons;
        g.buttons &= !*muted;
    }
}

#[test]
fn pad_is_not_heard_behind_another_window() {
    let held = |b: u16| win::XInputGamepad { buttons: b, thumb_lx: 30000, ..Default::default() };
    let mut muted = 0;
    let mut g = held(BTN_A);
    unheard(true, &mut muted, &mut g);
    assert!(g.buttons == 0 && g.thumb_lx == 0);
    // back in front with A still down: not a press. Let go and pressed again, it is one
    let mut seen = vec![];
    for b in [BTN_A | BTN_B, BTN_B, BTN_A] {
        let mut g = held(b);
        unheard(false, &mut muted, &mut g);
        seen.push(g.buttons);
        assert!(g.thumb_lx == 30000);
    }
    assert_eq!(seen, [BTN_B, BTN_B, BTN_A]);
}

fn stick(raw_x: i16, raw_y: i16, deadzone: f32) -> (f32, f32) {
    let fx = (raw_x as f32 * (1.0 / 32767.0)).clamp(-1.0, 1.0);
    let fy = (raw_y as f32 * (1.0 / 32767.0)).clamp(-1.0, 1.0);
    let len_sq = fx * fx + fy * fy;
    if len_sq <= deadzone * deadzone {
        return (0.0, 0.0);
    }
    let len = len_sq.sqrt();
    let norm = ((len - deadzone) / (1.0 - deadzone)).clamp(0.0, 1.0);
    // Gentle quadratic-linear blend for fine aiming & responsive full tilt
    let scale = norm * (0.45 + 0.55 * norm) / len;
    (fx * scale, fy * scale)
}

pub struct Gamepads {
    api: win::Api,
    pub pads: [Pad; MAX_PADS],
    /// Event notices emitted on connect/disconnect
    pub events: Vec<String>,
    /// Another window is in front
    pub away: bool,
    /// Two people play: the second seat is the second player's. The first may be empty: they play with mouse and keyboard
    pub two: bool,
}

impl Gamepads {
    pub fn new() -> Self {
        Gamepads { api: win::Api::load(), pads: [Pad::default(); MAX_PADS], events: Vec::new(), away: false, two: false }
    }

    pub fn connected_count(&self) -> usize {
        self.pads.iter().filter(|p| p.connected).count()
    }

    /// The controller in seat k is the second player's from now on, and the other one, if there is any, the first one's
    pub fn join(&mut self, k: usize) {
        if k == 0 {
            self.pads.swap(0, 1);
        }
        self.two = true;
    }
    pub fn part(&mut self) {
        self.two = false;
    }

    pub fn rumble(&mut self, slot: usize, low: f32, high: f32, secs: f32) {
        if let Some(p) = self.pads.get_mut(slot) {
            if p.connected && !self.away {
                p.rumble_lo = p.rumble_lo.max(low);
                p.rumble_hi = p.rumble_hi.max(high);
                p.rumble_t = p.rumble_t.max(secs);
                self.api.rumble(p.port, p.rumble_lo, p.rumble_hi);
            }
        }
    }

    pub fn poll(&mut self, dt: f32) {
        self.events.clear();
        for i in 0..MAX_PADS {
            let taken: [Option<u32>; MAX_PADS] = std::array::from_fn(|k| (k != i && self.pads[k].connected).then_some(self.pads[k].port));
            // (one that is plugged in again is the second player's, who has nothing else to play with)
            let waits = self.two && i == 0 && !self.pads[1].connected;
            let p = &mut self.pads[i];
            let was_connected = p.connected;
            p.prev_buttons = p.buttons;
            p.nav = NavEvents::default();
            p.active_this_frame = false;

            if !was_connected && waits {
                continue;
            }
            if !was_connected && p.wait > 0.0 {
                p.wait -= dt;
                continue;
            }
            // the one that sits here is asked by its number; an empty seat takes the first that nobody else has
            let found = if was_connected {
                self.api.poll(p.port).map(|g| (p.port, g))
            } else {
                (0..PORTS).filter(|n| !taken.contains(&Some(*n))).find_map(|n| self.api.poll(n).map(|g| (n, g)))
            };
            if let Some((port, g)) = found {
                p.port = port;
                p.connected = true;
                if !was_connected {
                    self.events.push(format!("Controller {} connected", i + 1));
                }
                let mut g = g;
                unheard(self.away, &mut p.muted, &mut g);
                if self.away {
                    p.prev_buttons = 0; // (nor is anything let go: that does things as well)
                }
                p.buttons = g.buttons;
                (p.lx, p.ly) = stick(g.thumb_lx, g.thumb_ly, 0.16);
                (p.rx, p.ry) = stick(g.thumb_rx, g.thumb_ry, 0.16);
                p.lt = ((g.left_trigger as f32 / 255.0 - 0.08) / 0.92).clamp(0.0, 1.0);
                p.rt = ((g.right_trigger as f32 / 255.0 - 0.08) / 0.92).clamp(0.0, 1.0);

                if p.buttons != 0 || p.lx.abs() > 0.1 || p.ly.abs() > 0.1 || p.rx.abs() > 0.1 || p.ry.abs() > 0.1 || p.lt > 0.1 || p.rt > 0.1 {
                    p.active_this_frame = true;
                }

                // UI directional navigation with smooth repeat delay/rate
                let dirs = [
                    p.down(BTN_DPAD_UP) || p.ly > 0.55,
                    p.down(BTN_DPAD_DOWN) || p.ly < -0.55,
                    p.down(BTN_DPAD_LEFT) || p.lx < -0.55,
                    p.down(BTN_DPAD_RIGHT) || p.lx > 0.55,
                ];
                let mut fire = [false; 4];
                for k in 0..4 {
                    if dirs[k] {
                        if p.nav_hold[k] == 0.0 {
                            fire[k] = true;
                        }
                        p.nav_hold[k] += dt;
                        if p.nav_hold[k] >= 0.36 {
                            p.nav_hold[k] -= 0.11;
                            fire[k] = true;
                        }
                    } else {
                        p.nav_hold[k] = 0.0;
                    }
                }
                p.nav = NavEvents {
                    up: fire[0],
                    down: fire[1],
                    left: fire[2],
                    right: fire[3],
                    confirm: p.just_pressed(BTN_A),
                    cancel: p.just_pressed(BTN_B),
                    reset: p.just_pressed(BTN_X),
                    tab_prev: p.just_pressed(BTN_LB),
                    tab_next: p.just_pressed(BTN_RB),
                    menu: p.just_pressed(BTN_START),
                    scrub: if p.down(BTN_DPAD_RIGHT) {
                        0.75
                    } else if p.down(BTN_DPAD_LEFT) {
                        -0.75
                    } else if p.lx.abs() > 0.25 {
                        p.lx
                    } else {
                        0.0
                    },
                };

                // Update rumble decay
                if p.rumble_t > 0.0 {
                    p.rumble_t -= if self.away { p.rumble_t } else { dt };
                    if p.rumble_t <= 0.0 {
                        p.rumble_t = 0.0;
                        p.rumble_lo = 0.0;
                        p.rumble_hi = 0.0;
                        self.api.rumble(p.port, 0.0, 0.0);
                    }
                }
            } else {
                if was_connected {
                    self.events.push(format!("Controller {} disconnected", i + 1));
                }
                *p = Pad { wait: LOOK_AGAIN, ..Default::default() };
            }
        }
        // the game is played with the first seat: whoever is left moves up into it
        if !self.two && !self.pads[0].connected && self.pads[1].connected {
            self.pads.swap(0, 1);
        }
    }
}

#[cfg(all(test, not(windows)))]
#[test]
fn empty_slots_are_left_alone_for_a_while() {
    // (there is no XInput here: every slot is empty)
    let mut g = Gamepads::new();
    g.poll(0.5);
    assert!(g.pads[0].wait == LOOK_AGAIN && g.events.is_empty());
    g.poll(0.5);
    assert!(g.pads[0].wait == LOOK_AGAIN - 0.5);
    for _ in 0..4 {
        g.poll(0.5);
    }
    assert!(g.pads[0].wait == LOOK_AGAIN);
}

#[cfg(all(test, not(windows)))]
#[test]
fn any_number_of_controller_plays() {
    let mut g = Gamepads::new();
    g.api.there = [false, false, true, false];
    g.poll(0.1);
    assert!(g.pads[0].connected && g.pads[0].port == 2 && !g.pads[1].connected);
    // a second one with a lower number sits down beside it, the first stays where it is
    g.api.there[0] = true;
    (0..30).for_each(|_| g.poll(0.1));
    assert!(g.pads[0].port == 2 && g.pads[1].connected && g.pads[1].port == 0);
    // the first is unplugged: the other one plays
    g.api.there[2] = false;
    g.poll(0.1);
    assert!(g.pads[0].connected && g.pads[0].port == 0 && !g.pads[1].connected);
}

#[cfg(all(test, not(windows)))]
#[test]
fn the_second_player_keeps_their_controller() {
    let long = |g: &mut Gamepads| (0..30).for_each(|_| g.poll(0.1));
    let mut g = Gamepads::new();
    // there is only one: the first player has mouse and keyboard then
    g.api.there[3] = true;
    g.poll(0.1);
    g.join(0);
    long(&mut g);
    assert!(!g.pads[0].connected && g.pads[1].connected && g.pads[1].port == 3);
    // unplugged and plugged in elsewhere: it is still theirs
    g.api.there[3] = false;
    long(&mut g);
    assert!(!g.pads[0].connected && !g.pads[1].connected);
    g.api.there[1] = true;
    long(&mut g);
    assert!(!g.pads[0].connected && g.pads[1].connected && g.pads[1].port == 1);
    // another one is for the first player, and when that goes nobody takes the second one's away
    g.api.there[0] = true;
    long(&mut g);
    assert!(g.pads[0].port == 0 && g.pads[0].connected && g.pads[1].port == 1);
    g.api.there[0] = false;
    g.poll(0.1);
    assert!(!g.pads[0].connected && g.pads[1].connected);
    // they leave: whoever is left plays with it
    g.part();
    g.poll(0.1);
    assert!(g.pads[0].connected && g.pads[0].port == 1);
}
