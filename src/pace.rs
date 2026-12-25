// How fast the world's clock goes. There is one clock for both who play: each has a wish, the slower one wins, and what stops one stops the other.
// What they wish, what stops it and how far the books are worked out comes from the family's line (family.rs): `Folk::pace` is for it to set and
// for everybody who moves something by the clock to read. What a speed does to the picture is in seat.rs (Table::step) and main.rs.
use crate::folk::HOUR;

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)]
#[allow(dead_code)] // (until the family's line asks for them)
pub enum Pace {
    #[default]
    Living,
    Quick(u8), // so many times as fast; all who walk and drive are still there
    Passing,   // a year in 36 s: nobody walks, one sees the street
    Years,     // a year in 3.5 s
}
impl Pace {
    // so much of the game's time goes by, in hours
    pub fn hours(self, dt: f32) -> f64 {
        const YEAR: f64 = 365.0 * 24.0;
        dt as f64 * match self { Pace::Living => 1.0 / HOUR as f64, Pace::Quick(n) => n.max(1) as f64 / HOUR as f64, Pace::Passing => YEAR / 36.0, Pace::Years => YEAR / 3.5 }
    }
    pub fn walks(self) -> bool {
        self < Pace::Passing
    }
}

#[derive(Default)]
pub struct Clock {
    asks: [Pace; 2],
    busy: [bool; 2], // at the wheel: that is done at the speed of living
    two: bool,
    still: bool, // nobody walked, the last time somebody asked
    known: f64, // the hour up to which the books are worked out: years pass no farther than that
}
#[allow(dead_code)]
impl Clock {
    pub fn now(&self) -> Pace {
        let of = |k: usize| if self.busy[k] { Pace::Living } else { self.asks[k] };
        if self.two && of(1) < of(0) { of(1) } else { of(0) }
    }
    pub fn ask(&mut self, who: usize, p: Pace) {
        self.asks[who] = p;
    }
    // what the other one would like, and this one has not agreed to
    pub fn waits(&self, who: usize) -> Option<Pace> {
        Some(self.asks[1 - who]).filter(|p| self.two && *p > self.asks[who])
    }
    pub fn known(&mut self, until: f64) {
        self.known = until;
    }
    pub fn stop(&mut self) {
        self.asks = [Pace::Living; 2];
    }
    // did everybody begin to walk again, or stop, since this was asked last?
    pub fn turned(&mut self) -> bool {
        let still = !self.now().walks();
        std::mem::replace(&mut self.still, still) != still
    }
    // the hours that go by in this step beyond those that dt has itself. clock: what it is now
    pub fn more(&mut self, two: bool, busy: [bool; 2], clock: f64, dt: f32) -> f64 {
        (self.two, self.busy) = (two, busy);
        let p = self.now();
        let more = (p.hours(dt) - Pace::Living.hours(dt)).max(0.0);
        if p.walks() { more } else { more.min((self.known - clock).max(0.0)) }
    }
}

#[test]
fn the_slower_clock_wins() {
    let mut c = Clock::default();
    let second = |c: &mut Clock, two: bool, busy: [bool; 2]| (0..60).map(|_| c.more(two, busy, 0.0, 1.0 / 60.0)).sum::<f64>() * HOUR as f64;
    assert_eq!(second(&mut c, false, [false; 2]), 0.0);
    c.ask(0, Pace::Quick(10));
    assert!((second(&mut c, false, [false; 2]) - 9.0).abs() < 1e-3);
    // somebody else is there: nothing is faster until they agree, and as fast as the slower of the two likes it
    assert!(second(&mut c, true, [false; 2]) == 0.0 && c.waits(1) == Some(Pace::Quick(10)) && c.waits(0).is_none());
    c.ask(1, Pace::Quick(3));
    assert!((second(&mut c, true, [false; 2]) - 2.0).abs() < 1e-3);
    assert_eq!(second(&mut c, true, [false, true]), 0.0);
    // years go as far as the books
    (c.ask(0, Pace::Years), c.ask(1, Pace::Passing));
    assert_eq!(second(&mut c, true, [false; 2]), 0.0);
    c.known(1.0e9);
    let year = 36.0 * second(&mut c, true, [false; 2]) / HOUR as f64;
    assert!((year / 24.0 - 365.0).abs() < 1.0 && c.turned() && !c.turned(), "{year}");
    c.known(10.0);
    assert_eq!(c.more(true, [false; 2], 9.5, 1.0), 0.5);
    c.stop();
    assert!(c.turned() && c.now() == Pace::Living && c.waits(0).is_none() && c.waits(1).is_none());
}
