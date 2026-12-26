// The money of the land. It is in purses, in the tills of the businesses, in the chests of the places, at the bank, with those who sell (`Shops`: what
// has been paid for this year and has not come to a till yet), and outside, which is the rest of the country. Nobody makes any and nobody loses any: all
// of it together is 0, and `Outside` is below 0 by as much as there is in the land. Every way of paying goes through `pays`, or takes from one what it
// gives another, and `adds_up` looks at it every year. What a year brings is worked out in `pays_out`, once it is known who works where: what is sold
// pays the wages, the wages pay for the living, the rent, the dues and the savings, and what is sold to the rest of the country is all that ever comes in.
use super::jobs::cards;
use super::keep::keep;
use super::trades::{CARE, SCHOOL, TRADES};
use super::*;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where { Purse(u32), Till(u32), Chest(u32), Bank, Shops, Outside }
use Where::*;

// what is written down of every year
pub const SOLD: usize = 0; // to the rest of the country
pub const BOUGHT: usize = 1; // from there
pub const BROUGHT: usize = 2; // by those who came to live here
pub const LOST: usize = 3; // and found: what went to or came from nobody here
pub const WAGES: usize = 4;
pub const LIVING: usize = 5; // spent on living
pub const DUES: usize = 6;
pub const RELIEF: usize = 7; // to those who cannot live from what they have
pub const GAINS: usize = 8; // of all businesses that did well
pub const LOSSES: usize = 9;
pub const SHARE: usize = 10; // how much of what they could have gained people had the money for, 0..1
pub const NOTES: [&str; 11] = ["sold out", "bought in", "brought along", "lost or found", "wages", "living", "dues", "relief", "gains", "losses", "share of the gains"];

// what somebody has their money from, looked at only while a world is made with WEALTH=1
pub const PAY: usize = 0;
pub const BUSINESS: usize = 1;
pub const HOUSES: usize = 2;
pub const LEFT_TO: usize = 3;
pub const ALLOWED: usize = 4; // from one of the ways (ways/)
pub const NOT_ALLOWED: usize = 5;
pub const HAD: [&str; 6] = ["pay", "business", "houses", "inheritance", "ways within the law", "ways outside it"];
#[derive(Clone, Default)]
pub struct Ledger {
    at: [f64; 3],               // Bank, Shops, Outside
    pub years: Vec<[f32; NOTES.len()]>,
    was: f64,                   // all of it together at the last look
    pub odd: usize,             // years in which it did not add up
    pub did: Vec<f32>,          // only while a year is worked out: what each business gains on what it pays its people
    // of the last year that was worked out: what 1 of `earns` is in money, and the share of all income that goes to the places
    usual: f32,
    rate: f32,
    pub had: Vec<[f32; HAD.len()]>,
}
keep!(Ledger { at, years, was, odd, did, usual, rate, had });
// what one day (one of 365) in a job pays, and what is left of it once the dues, the rent and what they live on are paid. Less than 0: it comes out of the purse
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Day { pub pay: f32, pub left: f32 }

const SAFE: f32 = 2.5; // who has put more than that aside lives better from it
const KEEPS: f32 = 3.0; // years' wages a till holds at the most: what is over is for whoever it belongs to, and for tools
// What a job is paid, in years' pay, where 1 is what people earn on average. In the old days they were nearer to one another
const PAID: &str = "farmer 1.0|ploughman .8|farm hand .65|herder 1.0|herdsman .75|milker .65|shepherd .65|skipper 1.15|fisher .85|deckhand .75|net maker .7|fish packer .6|forester 1.1|woodcutter .8|sawyer .9|charcoal burner .7|\
quarry master 1.3|stonecutter 1.0|quarryman .8|digger driver .95|mine captain 1.5|miner 1.0|ore washer .6|machine operator .95|colliery manager 1.7|hauler .75|hoist operator .9|miller 1.15|baker .9|miller's hand .65|\
delivery driver .75|weaver .85|mill owner 1.5|spinner .6|tailor .9|seamstress .6|cutter .8|smith 1.15|works owner 1.6|smith's mate .75|striker .7|founder 1.05|metalworker 1.0|furnace hand .85|joiner 1.0|furniture maker 1.3|\
turner .9|apprentice joiner .5|upholsterer .85|finisher .8|brewer 1.2|brewery worker .8|cooper .95|bottler .65|engineer 1.9|factory owner 1.8|fitter 1.1|boilermaker 1.1|assembler .85|machinist 1.05|apothecary 1.4|\
apothecary's assistant .7|herb gatherer .55|laboratory assistant 1.0|packer .6|storekeeper 1.1|shop assistant .65|pedlar .6|cashier .65|storeroom hand .65|innkeeper 1.1|cook .8|waiter .6|stable hand .55|barkeeper .7|healer 1.2|\
doctor 2.2|midwife 1.0|bonesetter .95|nurse 1.15|receptionist .75|head physician 2.6|orderly .7|hospital porter .65|head teacher 1.7|teacher 1.3|caretaker .75|master builder 1.4|carpenter 1.05|mason 1.05|roofer 1.0|labourer .65|\
electrician 1.2|crane operator 1.15|carter .9|haulier 1.3|groom .6|goods porter .65|dispatcher .95|loader .65|banker 2.0|clerk .95|scribe .9|accountant 1.5|lawyer 2.2|programmer 1.8|mechanic 1.05|apprentice mechanic .5|\
parts clerk .75|station engineer 1.9|stoker .85|technician 1.3|mayor 1.8|police officer 1.15|watchman .75|fire fighter 1.05|street keeper .65|plumber 1.15";
// by the number of the card
fn paid() -> &'static [f32] {
    static L: OnceLock<Vec<f32>> = OnceLock::new();
    L.get_or_init(|| {
        let l: HashMap<&str, f32> = PAID.split('|').filter_map(|w| w.rsplit_once(' ')).map(|(w, n)| (w, n.parse().unwrap())).collect();
        cards().all.iter().map(|c| l.get(c.job.as_str()).copied().unwrap_or(1.0)).collect()
    })
}

// What the work of somebody is worth, before all of it is brought to 1 on average. `old`: 0 long ago, 1 today; `knows`: how well they know it; `want`:
// how much more of it is asked for than there is; `leads`: how many, 0 if they lead nobody
fn worth_of(base: f32, old: f32, knows: f32, want: f32, leads: usize) -> f32 {
    let base = 1.0 + (base - 1.0) * lerp(0.6, 1.0, old);
    let lead = if leads > 0 { 1.0 + 0.28 * (leads as f32).ln() } else { 1.0 };
    (base * (0.8 + 0.4 * knows) * want.powf(0.12).clamp(0.8, 1.25) * lead).min(3.4)
}
impl Ledger {
    // what is at the bank: below 0 as long as it has lent out more than it has earned
    pub(super) fn bank(&self) -> f32 {
        self.at[0] as f32
    }
    pub(super) fn had(&mut self, p: u32, what: usize, much: f32) {
        if let Some(h) = self.had.get_mut(p as usize) {
            h[what] += much;
        }
    }
    fn note(&mut self, what: usize, much: f32) {
        if let Some(y) = self.years.last_mut() {
            y[what] += much;
        }
    }
}
impl Sim<'_> {
    // From one to another, as far as there is any. A till and the bank can be overdrawn by whoever may do that (`owes`), and what is paid out of nobody's
    // purse here comes from outside. What really was paid
    pub fn pays(&mut self, from: Where, to: Where, much: f32) -> f32 {
        let there = match from {
            Purse(p) => self.all[p as usize].purse,
            Till(f) => self.firms[f as usize].money,
            Chest(p) => self.places[p as usize].chest,
            Bank | Shops | Outside => f32::MAX,
        };
        let much = much.min(there).max(0.0);
        if much > 0.0 && from != to {
            self.puts(from, -much);
            self.puts(to, much);
        }
        much
    }
    // one half of it: the other has to follow at once
    pub(super) fn puts(&mut self, at: Where, much: f32) {
        match at {
            Purse(p) => { let q = &mut self.all[p as usize]; q.purse = if much < 0.0 { (q.purse + much).max(0.0) } else { q.purse + much } }
            Till(f) => self.firms[f as usize].money += much,
            Chest(p) => self.places[p as usize].chest += much,
            Bank => self.ledger.at[0] += much as f64,
            Shops => self.ledger.at[1] += much as f64,
            Outside => {
                self.ledger.at[2] += much as f64;
                self.ledger.note(LOST, much);
            }
        }
    }
    // in or out of the land for one of the reasons that have a name
    fn abroad(&mut self, much: f32, why: usize) {
        self.ledger.at[2] += much as f64;
        self.ledger.note(why, much.abs());
    }
    // all there is, wherever it is: 0
    pub(super) fn money(&self) -> f64 {
        self.all.iter().filter(|p| p.died == ALIVE && p.home != NONE).map(|p| p.purse as f64).sum::<f64>() + self.places.iter().map(|p| p.chest as f64).sum::<f64>() + self.firms.iter().filter(|f| f.to == ALIVE).map(|f| f.money as f64).sum::<f64>() + self.ledger.at.iter().sum::<f64>()
    }
    // so much can come from adding numbers that are not exact
    pub(super) fn may_be_odd(&self) -> f64 {
        0.02 + self.ledger.at[2].abs() * 2e-6
    }
    pub(super) fn adds_up(&mut self) {
        let now = self.money();
        let odd = (now - self.ledger.was).abs();
        // (every purse is rounded when something goes in or out of it, so with many people more goes astray)
        let much = self.may_be_odd() + self.living.len() as f64 * 2e-5;
        self.ledger.odd += (odd > much) as usize;
        if odd > much && std::env::var_os("LEDGER").is_some() {
            println!("\nLEDGER year {}: {odd} too {}", self.year, if now > self.ledger.was { "much" } else { "little" });
        }
        self.ledger.was = now;
    }
    // Who gets the money somebody leaves: whoever is next, in equal parts, and if there is nobody the place. The law takes a tenth for that
    pub(super) fn leaves_money(&mut self, p: u32, with: u32, much: f32, day: i32) {
        let place = self.places.get(self.homes[self.all[p as usize].home as usize].place as usize).map_or(0, |_| self.place(p));
        let to = self.next_of(p, with, day);
        let each = if to.is_empty() { 0.0 } else { much * 0.9 / to.len() as f32 };
        to.iter().for_each(|k| { self.puts(Purse(*k), each); self.ledger.had(*k, LEFT_TO, each); });
        self.puts(Chest(place), much - each * to.len() as f32);
    }
    // a business is no more: what is in the till, or what it owes
    pub(super) fn clears(&mut self, f: u32, head: u32) {
        let much = std::mem::take(&mut self.firms[f as usize].money);
        let place = self.firms[f as usize].place;
        if much <= 0.0 {
            self.puts(Shops, much); // those it bought from never see it
        } else if head == NONE || TRADES[self.firms[f as usize].kind as usize].public {
            self.puts(Chest(place), much);
        } else if self.all[head as usize].died == ALIVE {
            self.puts(Purse(head), much);
        } else {
            self.leaves_money(head, NONE, much, self.all[head as usize].died);
        }
    }
    // What the work of somebody is worth in a year: by the job, by how well they know it and by how many are asked for, and more for leading many
    fn earns(&self, p: u32, boss: bool, many: usize, place: usize) -> f32 {
        let m = &self.lives.minds.get(p as usize);
        let card = m.map(|m| m.card as usize).filter(|c| *c < cards().all.len());
        let (knows, want) = card.map_or((0.5, 1.0), |c| (m.unwrap().knows(c as u16), self.lives.want.get(place * cards().all.len() + c).copied().unwrap_or(1.0)));
        worth_of(card.map_or(0.9, |c| paid()[c]), self.era(40, 170), knows, want, if boss { many } else { 0 })
    }
    // what the least costs that a home needs in a year: food, fire, clothes
    fn needs(&self, who: &[u32], day: i32) -> f32 {
        let grown = who.iter().filter(|p| self.age(**p, day) >= 16.0).count() as f32;
        (0.40 + 0.25 * (grown - 1.0).max(0.0) + 0.12 * (who.len() as f32 - grown)) * lerp(1.3, 1.0, self.era(60, 200))
    }
    // What a home spends in a year besides the rent, if so much comes in: the least first, and of what is left a share. Who works hard puts more aside,
    // and who has much lives better from it
    fn lives_on(&self, who: &[u32], needs: f32, left: f32, purse: f32) -> f32 {
        let aside = 0.12 + 0.26 * who.iter().map(|p| self.all[*p as usize].traits[2] as f32).sum::<f32>() / who.len().max(1) as f32 / 31.0;
        let lives = if left >= needs { needs + (1.0 - aside) * (left - needs) } else { left.max(needs * 0.8) };
        lives + purse.max(0.0) * 0.02 + (purse - SAFE).max(0.0) * 0.05
    }
    // A day in that job for them (NONE: without work), at the rates of the last year that was worked out: 365 of them are what `pays_out` gives and takes.
    // Whoever lives with others bears as much of what the home needs as their part of what comes in
    pub fn day_of(&self, p: u32, job: u32) -> Day {
        let q = &self.all[p as usize];
        let (day, x) = (self.now(), &self.homes[q.home as usize]);
        let of = |p: u32, job: u32| if job == NONE { 0.0 } else { let f = &self.firms[job as usize]; self.earns(p, f.owner == p, f.staff.len() + (q.job != job) as usize, f.place as usize) * self.ledger.usual };
        let grown: Vec<u32> = x.who.iter().copied().filter(|k| self.age(*k, day) >= 16.0).collect();
        let (pay, others) = (of(p, job), grown.iter().filter(|k| **k != p).map(|k| of(*k, self.all[*k as usize].job)).sum::<f32>());
        let (all, rent) = (pay + others, x.rent + x.owed);
        let lives = self.lives_on(&grown, self.needs(&x.who, day), all * (1.0 - self.ledger.rate) - rent, grown.iter().map(|k| self.all[*k as usize].purse).sum());
        let share = if all > 0.0 { pay / all } else { 1.0 / grown.len().max(1) as f32 };
        let left = pay * (1.0 - self.ledger.rate) - share * (rent + lives);
        Day { pay: pay / YEAR as f32, left: left / YEAR as f32 }
    }
    // what each unit costs to make, all that goes into it counted
    pub(super) fn base(&self) -> [f32; W] {
        let mut base = [1.0f32; W];
        for _ in 0..4 {
            for t in &TRADES {
                base[t.ware] = 1.0 + t.needs(self.year).map(|(w, k)| k * base[w]).sum::<f32>();
            }
        }
        base
    }

    // The money of a year
    pub(super) fn pays_out(&mut self) {
        self.ledger.years.resize(self.year as usize - 1, Default::default());
        self.ledger.years.push(Default::default());
        let (start, end) = (self.now(), self.now() + YEAR - 1);
        if std::env::var_os("WEALTH").is_some() {
            self.ledger.had.resize(self.all.len(), Default::default());
        }
        // ---- what they are paid
        let mut pay = vec![0.0f32; self.all.len()];
        let firms: Vec<usize> = (0..self.firms.len()).filter(|f| self.firms[*f].to == ALIVE && !self.firms[*f].staff.is_empty()).collect();
        let (mut all, mut heads) = (0.0f64, 0);
        for f in &firms {
            let f = &self.firms[*f];
            for p in &f.staff {
                pay[*p as usize] = self.earns(*p, f.owner == *p, f.staff.len(), f.place as usize);
                (all, heads) = (all + pay[*p as usize] as f64, heads + 1);
            }
        }
        self.ledger.usual = (heads as f64 / all.max(1e-3)) as f32;
        pay.iter_mut().for_each(|p| *p *= self.ledger.usual);
        let wages: Vec<f32> = firms.iter().map(|f| self.firms[*f].staff.iter().map(|p| pay[*p as usize]).sum()).collect();
        let (public, works): (Vec<(usize, f32)>, Vec<(usize, f32)>) = firms.iter().copied().zip(wages.iter().copied()).partition(|f| TRADES[self.firms[f.0].kind as usize].public);
        // ---- who came this year has brought something along
        for k in 0..self.living.len() {
            let p = self.living[k];
            let q = &self.all[p as usize];
            if q.from == NONE && q.moved >= start && q.born + 18 * YEAR < start {
                let has = 0.04 + 0.30 * unit(hash(q.key ^ 0x7a5e)).powi(2);
                self.all[p as usize].purse += has;
                self.abroad(-has, BROUGHT);
            }
        }
        // ---- how each home stands: what comes in, what the least is, and what the place gives to those who have less
        struct House { home: usize, own: f32, needs: f32, relief: f32 }
        let mut houses = vec![];
        let aid = lerp(0.25, 0.85, self.era(150, 250));
        let (mut income, mut relief) = (0.0f32, vec![0.0f32; self.places.len()]);
        let let_out = |s: &Self, p: u32| s.all[p as usize].owns.iter().map(|h| &s.homes[*h as usize]).filter(|h| h.leased < start).map(|h| h.rent).sum::<f32>();
        for h in 0..self.homes.len() {
            let x = &self.homes[h];
            if x.to != ALIVE || x.who.is_empty() {
                continue;
            }
            let own: f32 = x.who.iter().map(|p| pay[*p as usize] + let_out(self, *p)).sum();
            let (needs, purse) = (self.needs(&x.who, end), x.who.iter().map(|p| self.all[*p as usize].purse).sum::<f32>());
            let less = (needs * aid - own - purse * 0.25).max(0.0);
            relief[x.place as usize] += less;
            income += own;
            houses.push(House { home: h, own, needs, relief: less });
        }
        // ---- what the rest of the country buys here
        let (base, calls, city) = (self.base(), self.calls(), self.city());
        let m = &self.places[city].market;
        let worth = |w: usize| calls[w] / m.short(w).max(1.0) * base[w] * m.price[w];
        let sold: [f32; 2] = (0..W).fold([0.0; 2], |mut s, w| { s[(w == SCHOOL || w == CARE) as usize] += worth(w); s });
        self.abroad(-sold[0] - sold[1], SOLD);
        self.puts(Shops, sold[0]);
        // ---- the dues: for those who work for the place, and for the relief
        let mut owes = relief.clone(); // what each place has to pay
        public.iter().for_each(|(f, w)| owes[self.firms[*f].place as usize] += w);
        let total: f32 = owes.iter().sum();
        let spare = self.places.iter().map(|p| p.chest).sum::<f32>() - total * 0.25; // (a quarter of a year is kept back)
        let dues = (total - sold[1] - spare * 0.3).max(0.0).min(income * 0.5);
        let rate = dues / income.max(1e-3);
        self.ledger.rate = rate;
        // ---- wages go out, and are spent
        works.iter().for_each(|(f, w)| self.firms[*f].money -= w);
        firms.iter().for_each(|f| for k in 0..self.firms[*f].staff.len() { let p = self.firms[*f].staff[k]; self.all[p as usize].purse += pay[p as usize]; self.ledger.had(p, PAY, pay[p as usize]); });
        let (mut got, mut spent) = (0.0f64, 0.0f64); // (so many small ones are not to be added up in f32)
        for h in &houses {
            let who: Vec<u32> = { let g: Vec<u32> = self.homes[h.home].who.iter().copied().filter(|p| self.age(*p, end) >= 16.0).collect(); if g.is_empty() { self.homes[h.home].who.clone() } else { g } };
            let rent = self.homes[h.home].rent + self.homes[h.home].owed;
            let purse: f32 = who.iter().map(|p| self.all[*p as usize].purse).sum::<f32>() - who.iter().map(|p| pay[*p as usize]).sum::<f32>();
            let left = h.own * (1.0 - rate) + h.relief - rent;
            let lives = self.lives_on(&who, h.needs, left, purse);
            if h.relief > 0.0 {
                self.all[who[0] as usize].purse += h.relief;
            }
            // each by what they earn and have
            let by: Vec<f32> = who.iter().map(|p| pay[*p as usize] + self.all[*p as usize].purse * 0.1 + 1e-4).collect();
            let sum: f32 = by.iter().sum();
            let much = h.own * rate + lives;
            let mut paid = 0.0;
            for (p, b) in who.iter().zip(&by) {
                let q = &mut self.all[*p as usize];
                let n = (much * b / sum).min(q.purse);
                (q.purse, paid) = (q.purse - n, paid + n);
            }
            if paid < much {
                paid += self.takes(&who, much - paid);
            }
            // the dues come first
            let d = (h.own * rate).min(paid);
            (got, spent) = (got + d as f64, spent + (paid - d) as f64);
        }
        self.ledger.at[1] += spent;
        // ---- what the places have to pay
        let all = got + sold[1] as f64;
        let mut left = all; // (and what rounding leaves)
        for (p, o) in owes.iter().enumerate() {
            let part = all as f32 * if total > 0.0 { o / total } else { (p == city) as u32 as f32 };
            self.places[p].chest += part - o;
            left -= part as f64;
        }
        self.ledger.at[1] += left;
        let less: f32 = self.places.iter().map(|p| p.chest.min(0.0)).sum();
        if less < 0.0 {
            // (one place helps another, and if none can it is put on the slate)
            let more: f32 = self.places.iter().map(|p| p.chest.max(0.0)).sum();
            let k = (-less / more.max(1e-3)).min(1.0);
            self.places.iter_mut().for_each(|p| p.chest = p.chest.max(0.0) * (1.0 - k));
            self.puts(Shops, less + more * k);
        }
        // ---- what the businesses make of it. First those that did badly: whoever leads them has less, and those they buy from wait
        let mut gains = 0.0f64;
        for (f, w) in &works {
            let gain = self.ledger.did.get(*f).copied().unwrap_or(0.0) * w;
            let (till, owner) = (self.firms[*f].money + w, self.firms[*f].owner);
            // tools and stock wear out; and some of what is owed is never asked for again
            let worn = till * 0.1;
            self.firms[*f].money -= worn;
            let mut from = worn - w;
            if gain < 0.0 {
                let hers = if owner == NONE { 0.0 } else { (-gain * 0.5).min(self.all[owner as usize].purse * 0.5) };
                if owner != NONE {
                    self.all[owner as usize].purse -= hers;
                }
                self.firms[*f].money += gain * 0.5;
                from += hers - gain * 0.5;
                self.ledger.note(LOSSES, -gain);
                self.firms[*f].money += w;
            } else {
                gains += gain as f64;
                self.firms[*f].money += w;
            }
            self.puts(Shops, from);
        }
        // the others gain as much as there is left to be gained: nobody can sell for more than people have
        let share = if gains > 0.0 { (self.ledger.at[1] / (gains * 0.75)).clamp(0.0, 1.0) as f32 } else { 1.0 };
        for (f, w) in &works {
            let gain = self.ledger.did.get(*f).copied().unwrap_or(0.0) * w;
            let gain = if gain > 0.0 { gain * share } else { gain };
            let g = &mut self.firms[*f].gains;
            *g = [gain, g[0], g[1]];
            let owner = self.firms[*f].owner;
            let over = (self.firms[*f].money + gain.max(0.0) * 0.5 - w * KEEPS).max(0.0);
            let hers = if owner == NONE { 0.0 } else { gain.max(0.0) * 0.25 + over * 0.5 };
            if gain > 0.0 || over > 0.0 {
                self.firms[*f].money += gain.max(0.0) * 0.5 - over;
                if owner != NONE {
                    self.shares_out(*f as u32, hers);
                }
                self.puts(Shops, over - hers - gain.max(0.0) * 0.5);
            }
        }
        // ---- what is left has gone for what is not made here
        let left = std::mem::take(&mut self.ledger.at[1]);
        self.ledger.at[2] += left;
        self.ledger.note(if left >= 0.0 { BOUGHT } else { LOST }, left.abs() as f32);
        for (what, much) in [(WAGES, wages.iter().sum()), (LIVING, spent as f32), (DUES, got as f32), (RELIEF, relief.iter().sum()), (GAINS, gains as f32 * share), (SHARE, share)] {
            self.ledger.note(what, much);
        }
        self.ledger.did.clear();
    }
    pub(super) fn ledger_report(&self) -> String {
        let mut o = "money, a year around, in years' pay:\n".to_string();
        for y in [5, 15, 30, 60, 100, 130, 165, 200, 225, 250, 275, 297].into_iter().filter(|y| *y < self.ledger.years.len()) {
            let l = &self.ledger.years[y.saturating_sub(3)..(y + 2).min(self.ledger.years.len())];
            o += &format!("  LEDGER {}:{}\n", y as i32 + FIRST - 1, NOTES.iter().enumerate().map(|(i, n)| format!(" {n} {:.*},", if i == SHARE { 2 } else { 1 }, l.iter().map(|x| x[i]).sum::<f32>() / l.len() as f32)).collect::<String>());
        }
        o + &format!("  in the land {:.0}, {} years in which it did not add up\n", -self.ledger.at[2], self.ledger.odd)
    }
    // how rich people are, for whoever makes a world with WEALTH=1
    pub(super) fn tells_wealth(&self) {
        let y = self.year;
        if ![4, 14, 34, 64, 94, 124, 144, 164, 184, 204, 224, 254, 274, 299].contains(&y) {
            return;
        }
        let end = self.now() + YEAR;
        let grown: Vec<u32> = self.living.iter().copied().filter(|p| self.age(*p, end) >= 21.0).collect();
        let worth = |p: u32| { let q = &self.all[p as usize]; q.purse + q.owns.iter().filter(|h| **h != q.home).map(|h| self.worth(*h)).sum::<f32>() };
        let q = |l: &mut Vec<f32>| { l.sort_by(f32::total_cmp); [0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 1.0].map(|p| l.get(((l.len().max(1) - 1) as f32 * p) as usize).copied().unwrap_or(0.0)).iter().map(|v| format!(" {v:.2}")).collect::<String>() };
        let mut purse: Vec<f32> = grown.iter().map(|p| self.all[*p as usize].purse).collect();
        let mut all: Vec<f32> = grown.iter().map(|p| worth(*p)).collect();
        let part = |f: &dyn Fn(&Person, u32) -> bool| -> Vec<f32> { grown.iter().filter(|p| f(&self.all[**p as usize], **p)).map(|p| worth(*p)).collect() };
        let boss = |x: &Person, p: u32| x.job != NONE && self.firms[x.job as usize].owner == p && !TRADES[self.firms[x.job as usize].kind as usize].public;
        let (mut b, mut e, mut n) = (part(&boss), part(&|x, p| x.job != NONE && !boss(x, p)), part(&|x, _| x.job == NONE));
        let over = |v: f32| all.iter().filter(|x| **x > v).count() as f32 / all.len().max(1) as f32 * 100.0;
        let o = [3.0, 10.0, 50.0, 300.0].map(over);
        let sum: f32 = all.iter().sum();
        let mut tills: Vec<f32> = self.firms.iter().filter(|f| f.to == ALIVE).map(|f| f.money / f.staff.len().max(1) as f32).collect();
        let open = tills.len();
        let since = |d: i32| (self.now() - 9 * YEAR..end).contains(&d);
        let (new, broke) = (self.firms.iter().filter(|f| since(f.from)).count(), self.firms.iter().filter(|f| f.to != ALIVE && since(f.to) && f.end == super::work::End::Broke).count());
        let work = grown.iter().filter(|p| self.all[**p as usize].job != NONE).count();
        let mut t = format!("WEALTH {} people {} grown {} work {work} | purse{} | with houses{} | over 3 10 50 300: {:.1} {:.1} {:.2} {:.2} %", y + FIRST - 1, self.living.len(), grown.len(), q(&mut purse), q(&mut all), o[0], o[1], o[2], o[3]);
        all.sort_by(|a, b| b.total_cmp(a));
        t += &format!(" | top tenth has {:.0} %, top hundredth {:.0} %", all[..all.len() / 10].iter().sum::<f32>() / sum * 100.0, all[..all.len() / 100].iter().sum::<f32>() / sum * 100.0);
        t += &format!(" | bosses{} | staff{} | none{}", q(&mut b), q(&mut e), q(&mut n));
        t += &format!(" | purses {:.0} tills {:.0} chests {:.0} | firms {open}, in 10 years {new} new {broke} broke, tills per head{}", purse.iter().sum::<f32>(), self.firms.iter().filter(|f| f.to == ALIVE).map(|f| f.money).sum::<f32>(), self.places.iter().map(|p| p.chest).sum::<f32>(), q(&mut tills));
        // and with the businesses, or the parts of them, that are theirs
        let with: Vec<f32> = grown.iter().map(|p| worth(*p) + self.holds_of_firms(*p)).collect();
        t += &format!(" | with businesses over 3 10 50 300:{}", [3.0, 10.0, 50.0, 300.0].map(|v| format!(" {:.2}", with.iter().filter(|x| **x > v).count() as f32 / with.len().max(1) as f32 * 100.0)).concat());
        let (n, middle, over) = self.ways_to_work();
        let m = &self.places[self.city()].market;
        t += &format!(" | {n} work in the city, middle way {middle:.0} m, {:.0} % too far, idle {:.3} open {:.3}", over * 100.0, m.idle, m.open);
        println!("\n{t}");
        if [164, 224, 299].contains(&y) {
            self.tells_careers();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn named(job: &str) -> f32 {
        paid()[cards().all.iter().position(|c| c.job == job).unwrap()]
    }
    #[test]
    fn every_job_has_its_pay() {
        let l: Vec<&str> = PAID.split('|').map(|w| w.rsplit_once(' ').unwrap().0).collect();
        for c in &cards().all {
            assert!(l.contains(&c.job.as_str()), "nobody has said what a {} is paid", c.job);
        }
        for w in &l {
            assert!(cards().all.iter().any(|c| c.job == *w), "there is no {w}");
        }
        assert!(paid().iter().all(|p| (0.4..3.0).contains(p)));
    }
    #[test]
    fn who_knows_more_has_more() {
        // 1800, 1890, 2000
        for y in [74, 164, 274] {
            let old = ((y - 40) as f32 / 130.0).clamp(0.0, 1.0);
            let of = |job: &str| worth_of(named(job), old, 0.5, 1.0, 0);
            assert!(of("doctor") > of("clerk") * 1.3 && of("clerk") > of("labourer") * 1.15, "year {y}");
            assert!(worth_of(1.0, old, 0.9, 1.0, 0) > worth_of(1.0, old, 0.1, 1.0, 0) && worth_of(1.0, old, 0.5, 3.0, 0) > worth_of(1.0, old, 0.5, 0.5, 0) && worth_of(1.0, old, 0.5, 1.0, 50) > worth_of(1.0, old, 0.5, 1.0, 3));
        }
    }
    // WORLD=<its folder>: the money of the land in every year until its today and in the next, and what a day of work is in that year
    #[test]
    fn nothing_out_of_nothing() {
        let Ok(w) = std::env::var("WORLD") else { return };
        let library = std::env::var("LIBRARY").unwrap_or("../library".into());
        let Some(mut l) = living::Living::read(Path::new(&w), Path::new(&library)) else { return println!("SKIPPED: no living.bin") };
        let land = Land::read(Path::new(&w), Path::new(&library)).unwrap();
        for _ in 0..2 {
            let s = Sim::again(&land, &l.kept).unwrap();
            let there: f64 = s.living.iter().map(|p| s.all[*p as usize].purse as f64).sum();
            println!("{}: {:.1} in purses, {:+.3} too much in all", s.year + FIRST - 1, there, s.money());
            assert!(s.ledger.odd == 0 && s.ledger.years.len() == s.year as usize && s.money().abs() < 0.5 + there * 1e-4, "{} years do not add up, {}", s.ledger.odd, s.money());
            assert!(s.living.iter().all(|p| s.all[*p as usize].purse >= 0.0) && s.places.iter().all(|p| p.chest >= -0.01));
            // a year of days is the pay of a year: all of it together is what the ledger has written down
            let f = |f: u32| !TRADES[s.firms[f as usize].kind as usize].public;
            let work: Vec<u32> = s.living.iter().copied().filter(|p| s.all[*p as usize].job != NONE).collect();
            let days: Vec<Day> = work.iter().map(|p| s.day_of(*p, s.all[*p as usize].job)).collect();
            let (all, year) = (days.iter().map(|d| d.pay * YEAR as f32).sum::<f32>(), s.ledger.years.last().unwrap()[WAGES]);
            println!("  a year of days pays {all:.0}, the ledger says {year:.0}; {} of {} work where nobody but those who buy pays", work.iter().filter(|p| f(s.all[**p as usize].job)).count(), work.len());
            assert!((all / year - 1.0).abs() < 0.06);
            assert!(days.iter().all(|d| d.left < d.pay) && days.iter().filter(|d| d.left > 0.0).count() > days.len() / 2);
            let none = s.day_of(work[0], NONE);
            assert!(none.pay == 0.0 && none.left < 0.0);
            let next = l.year() + 1;
            assert!(l.goes_to(next, &mut |_| true));
        }
    }
}
