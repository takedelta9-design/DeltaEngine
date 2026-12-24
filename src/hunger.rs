// Hunger: what is left in somebody's stomach, and what becomes of them when that is nothing. Only rules, they know no scene: main.rs lets the
// time pass, hands.rs eats, goods.rs slows down who is weak, ui_bag.rs shows it, saves.rs keeps it. Every number somebody might want to change is here.
//   a full stomach lasts a day of the game, an hour of playing; running takes twice as much
//   below a quarter they are hungry and run slower; with nothing left they starve: no running, and things weigh on them sooner
//   two days of starving, and they die. With food in them they recover from it, twice as fast as it came
pub const FULL: f32 = 2400.0; // kcal: what somebody uses in a day, and what goes in
const START: f32 = 0.75 * FULL;
const HUNGRY: f32 = 0.25 * FULL;
const RUNS: f32 = 2.0; // running takes so much more
pub const LAST: f32 = 48.0; // hours of starving until they die
const MEND: f32 = 2.0; // so much faster it goes back
const GRACE: f32 = 6.0; // hours that whoever loads a game has at least

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Level {
    Fed,
    Hungry,
    Starving,
    Dead,
}
impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Fed => "not hungry",
            Level::Hungry => "hungry",
            Level::Starving => "starving",
            Level::Dead => "starved",
        }
    }
    // how much of their speed is left when they run
    pub fn run(self) -> f32 {
        if self == Level::Fed { 1.0 } else { 0.85 }
    }
    // the fastest they can go: 1 jog, 2 run
    pub fn gait(self) -> usize {
        if self >= Level::Starving { 1 } else { 2 }
    }
    // how much of what they carry easily when they are well
    pub fn bears(self) -> f32 {
        if self >= Level::Starving { 0.7 } else { 1.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hunger {
    pub kcal: f32,    // in the stomach
    pub starved: f32, // hours of the game with nothing in it
}
impl Default for Hunger {
    fn default() -> Hunger {
        Hunger { kcal: START, starved: 0.0 }
    }
}
impl Hunger {
    // from a saved game. Whoever saved shortly before the end still gets the time to find something
    pub fn kept(kcal: f32, starved: f32) -> Hunger {
        Hunger { kcal: kcal.clamp(0.0, FULL), starved: starved.clamp(0.0, LAST - GRACE) }
    }
    pub fn level(&self) -> Level {
        if self.starved >= LAST {
            Level::Dead
        } else if self.kcal <= 0.0 {
            Level::Starving
        } else if self.kcal < HUNGRY {
            Level::Hungry
        } else {
            Level::Fed
        }
    }
    pub fn dead(&self) -> bool {
        self.level() == Level::Dead
    }
    // dead of something else: it is all the same to the body, which does not get up any more
    pub fn die(&mut self) {
        self.starved = LAST;
    }
    // 0 empty, 1 full
    pub fn share(&self) -> f32 {
        self.kcal / FULL
    }
    // hours of the game until they die, if they find nothing
    pub fn left(&self) -> f32 {
        LAST - self.starved
    }
    // so many hours of the game go by
    pub fn step(&mut self, hours: f32, runs: bool) {
        if self.dead() {
            return;
        }
        let rate = FULL / 24.0 * if runs { RUNS } else { 1.0 };
        let fed = (self.kcal / rate).min(hours); // so long there is something
        self.kcal = if fed < hours { 0.0 } else { (self.kcal - rate * hours).max(0.0) };
        self.starved = (self.starved - MEND * fed).max(0.0) + (hours - fed);
    }
    // would they eat now?
    pub fn wants(&self) -> bool {
        self.kcal < 0.95 * FULL && !self.dead()
    }
    // what does not go in any more is lost
    pub fn eat(&mut self, kcal: f32) {
        if !self.dead() {
            self.kcal = (self.kcal + kcal.max(0.0)).min(FULL);
        }
    }
}
// seconds it takes to eat so much
pub fn meal(kcal: f32) -> f32 {
    (2.0 + kcal / 250.0).min(8.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    // in the steps the game takes
    fn pass(h: &mut Hunger, hours: f32, runs: bool) {
        for _ in 0..(hours * 60.0).round() as usize {
            h.step(1.0 / 60.0, runs);
        }
    }
    #[test]
    fn hunger_a_day() {
        let mut h = Hunger { kcal: FULL, starved: 0.0 };
        assert!(!h.wants());
        pass(&mut h, 17.9, false);
        assert_eq!(h.level(), Level::Fed);
        pass(&mut h, 0.2, false);
        assert_eq!(h.level(), Level::Hungry);
        pass(&mut h, 5.8, false);
        assert_eq!(h.level(), Level::Hungry);
        pass(&mut h, 0.2, false);
        assert_eq!(h.level(), Level::Starving);
        // running: half as long
        let mut r = Hunger { kcal: FULL, starved: 0.0 };
        pass(&mut r, 11.9, true);
        assert!(r.kcal > 0.0);
        pass(&mut r, 0.2, true);
        assert_eq!(r.level(), Level::Starving);
        // no time, no hunger: the pause
        let was = h;
        h.step(0.0, true);
        assert_eq!(h, was);
    }
    #[test]
    fn hunger_kills_and_food_saves() {
        let mut h = Hunger { kcal: 0.0, starved: 0.0 };
        pass(&mut h, 47.8, false);
        assert_eq!(h.level(), Level::Starving);
        let mut saved = h;
        pass(&mut h, 0.4, false);
        assert!(h.dead());
        // nothing helps the dead
        h.eat(1000.0);
        assert!(h.dead() && h.kcal == 0.0);
        // something to eat in time: they are weak no more, and with every hour the end is two hours farther off
        saved.eat(1000.0);
        assert_eq!(saved.level(), Level::Fed);
        let was = saved.left();
        pass(&mut saved, 5.0, false);
        assert!((saved.left() - was - 10.0).abs() < 0.1, "{saved:?}");
        // one long step does the same as many small ones
        let (mut a, mut b) = (Hunger { kcal: 300.0, starved: 10.0 }, Hunger { kcal: 300.0, starved: 10.0 });
        a.step(9.0, false);
        pass(&mut b, 9.0, false);
        assert!((a.starved - b.starved).abs() < 0.05 && a.kcal == b.kcal, "{a:?} {b:?}");
    }
    #[test]
    fn hunger_eating() {
        let mut h = Hunger { kcal: 2000.0, starved: 0.0 };
        assert!(h.wants());
        h.eat(900.0);
        assert_eq!(h.kcal, FULL, "no more goes in than there is room for");
        assert!(!h.wants());
        assert!(meal(50.0) < meal(900.0) && meal(20_000.0) == 8.0);
    }
    #[test]
    fn hunger_weakens() {
        assert!(Level::Fed.run() == 1.0 && Level::Fed.gait() == 2 && Level::Fed.bears() == 1.0);
        assert!(Level::Hungry.run() < 1.0 && Level::Hungry.gait() == 2 && Level::Hungry.bears() == 1.0);
        assert!(Level::Starving.gait() == 1 && Level::Starving.bears() < 1.0);
    }
}
