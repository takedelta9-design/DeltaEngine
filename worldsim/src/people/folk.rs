// What the people of today say when somebody talks to them, and whom they like and whom they do not. Friends and feuds are not kept anywhere: they follow
// from who knows whom (work, neighbours, the same school) and from what the two are like, and are the same whichever of the two one asks.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Work, Near, School, Kin }
#[derive(Clone, Copy, Debug)]
pub struct Bond {
    pub who: u32,
    pub like: f32, // above 0 a friend, below 0 a feud; 1 as close as it gets
    pub how: How,
    why: u32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask { Who, Work, Family, Friends, Feuds, Town, News, Health, House, Help, Where(u8) }
// what one can ask the way to
pub const WHERE: [(&str, &[usize]); 6] = [("a shop", &[SHOP]), ("the baker", &[BAKER]), ("a doctor", &[DOCTOR, HOSPITAL]), ("a smith", &[SMITH]), ("an inn", &[INN]), ("medicine", &[CHEMIST, DOCTOR, HOSPITAL])];
use super::past::Trouble;
use crate::people::lives::{AFRAID, LANDLORD, OWES, POOR};
use super::trades::*;

const FEUD: [[&str; 5]; 4] = [
    ["who does the work and who gets the thanks", "a tool that never came back", "a job that only one of us could have", "money that was missing from the till", "being shouted at in front of everybody"],
    ["the hedge between our houses", "a dog that barked all night", "a tree that takes the light from the garden", "the rain that runs off that roof into my yard", "noise at night"],
    ["an old love", "money that was lent and never came back", "something that was said at a wedding", "a game of cards", "a lie that made the rounds"],
    ["what was left when the old ones died", "who looks after the parents", "a promise that was not kept", "a wedding nobody was asked to", "money, what else"],
];
const FRIEND: [[&str; 4]; 4] = [
    ["We work side by side", "We have a drink after work", "I would not get through the week without", "We started there at the same time"],
    ["We live next door", "We share a garden wall", "Always there when something breaks", "We borrow everything from each other"],
    ["We sat at the same desk at school", "We have known each other since we could walk", "We used to climb every tree around here", "We go fishing together"],
    ["Family, and a friend as well", "We grew up under one roof", "Blood, but I like that one", "We tell each other everything"],
];

fn mixed(a: u32, b: u32, k: u32) -> f32 {
    let (a, b) = (a.min(b), a.max(b));
    (hash(hash(a ^ 0x5bd1).wrapping_add(b).wrapping_mul(0x9e37_79b1) ^ k) >> 8) as f32 / 16_777_216.0
}
const LIST: usize = 6;
const HANDS: f32 = 6.0; // so many days' work one stranger can take off somebody; nobody asks them to build a house

// how many in the place have it
fn going_round(ill: &str, n: usize, town: &str) -> String {
    let the = if ill.starts_with("the ") { "" } else { "the " };
    format!("I am well. But {the}{ill} is going around, {} in {town} {} it.", thousands(n), if n == 1 { "has" } else { "have" })
}

// which way, and about how many metres. None: they stand before it
fn way(from: (f32, f32), to: (f32, f32)) -> Option<(&'static str, f32)> {
    let (x, z) = (to.0 - from.0, to.1 - from.1);
    let far = x.hypot(z);
    // north is up on the map: towards -z
    let way = ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][((x.atan2(-z) / std::f32::consts::TAU * 8.0).round() as i32).rem_euclid(8) as usize];
    (far >= 14.0).then(|| (way, if far < 100.0 { (far / 10.0).round() * 10.0 } else { (far / 50.0).round() * 50.0 }))
}
// The cards tell what happened without saying to whom: "broke a bone", "the old roof was worn through". The first kind needs somebody before it
const THINGS: [&str; 30] = ["the", "a", "an", "there", "something", "somebody", "nothing", "two", "bale", "beetles", "blunt", "brick", "bright", "filth", "fire", "flour", "goods", "new", "rain", "salting", "sawdust", "scab", "sheep", "water", "wood", "one", "no", "some", "cattle", "smoke"];
// told by the one it happened to
pub(super) fn of_me(what: &str) -> String {
    what.split(' ').map(|w| match w { "their" => "my", "they" => "I", "them" => "me", "theirs" => "mine", "themselves" => "myself", w => w }).collect::<Vec<_>>().join(" ")
}
fn said(what: &str, who: Option<&str>) -> String {
    let first = what.split(' ').next().unwrap_or("");
    let what = if who.is_some() { what.to_string() } else { of_me(what) };
    if THINGS.contains(&first) { format!("{}.", upper(&what)) } else { format!("{} {what}.", who.unwrap_or("I")) }
}

impl Book {
    pub fn is_woman(&self, p: u32) -> bool {
        self.woman(p)
    }
    // which of the peoples that came from far away they belong to
    pub fn folk_of(&self, p: u32) -> u32 {
        self.pe(8, p) >> 8 & 255
    }
    pub fn family_of(&self, p: u32) -> u32 {
        self.pe(0, p) >> 16
    }
    pub fn called(&self, p: u32) -> &str {
        self.first(p)
    }
    // careful - bold, cool - warm, easy-going - hard-working, set in their ways - curious, even - hot-tempered: -1 to 1 each
    pub fn mind(&self, p: u32) -> [f32; 5] {
        std::array::from_fn(|i| ((self.pe(9, p) >> (i * 5) & 31) as f32 - 15.5) / 15.5)
    }
    // what they are at work, and whether they lead it
    pub fn title(&self, p: u32) -> Option<(&'static str, bool)> {
        self.job(p, self.today - 1).map(|j| (self.title_in(j.firm, j.boss, p, self.today - 1), j.boss))
    }
    pub fn wed(&self, p: u32) -> Option<u32> {
        self.partners(p).into_iter().rev().find(|q| self.alive(*q))
    }
    fn bond(&self, p: u32, q: u32, how: How) -> Bond {
        let (a, b) = (self.mind(p), self.mind(q));
        let far = (0..5).map(|i| (a[i] - b[i]).abs()).sum::<f32>() / 5.0;
        let warm = (a[1] + b[1]) * 0.5;
        let hot = (a[4] + b[4]) * 0.5;
        let luck = mixed(p, q, 1) * 2.0 - 1.0;
        let like = 0.34 - far * 0.9 + warm * 0.30 - hot.max(0.0) * 0.25 + luck * (0.62 + 0.25 * hot.max(0.0));
        Bond { who: q, like, how, why: hash(hash(p.min(q)) ^ p.max(q)) }
    }
    // everybody they know well: the best friends first, the worst feuds last
    pub fn bonds(&self, p: u32) -> Vec<Bond> {
        let home = self.home(p);
        let at = self.house(home);
        let mut l: Vec<(u32, How)> = vec![];
        let grown = |q: u32| q != p && self.alive(q) && self.age(q, self.today) >= 14;
        l.extend(self.kin(p).into_iter().filter(|q| grown(*q) && self.home(*q) != home).map(|q| (q, How::Kin)));
        if let Some(f) = self.works_at(p, self.today - 1) {
            l.extend(self.staff(f, self.today - 1).into_iter().filter(|q| grown(*q) && mixed(p, *q, 5) < 0.6).map(|q| (q, How::Work)));
        }
        let age = self.age(p, self.today);
        let many = self.places[at.place as usize].pop.max(1) as f32;
        for h in self.houses(at.place) {
            let s = self.house(*h);
            if s.to <= self.today || *h == home {
                continue;
            }
            let near = (s.at.0 - at.at.0).hypot(s.at.1 - at.at.1) < 45.0;
            for q in self.lives(*h).iter().filter(|q| grown(**q)) {
                if near && mixed(p, *q, 3) < 0.5 {
                    l.push((*q, How::Near));
                } else if (self.age(*q, self.today) - age).abs() < 4 && mixed(p, *q, 4) < 90.0 / many {
                    l.push((*q, How::School));
                }
            }
        }
        l.sort_by_key(|x| (x.0, [How::Kin, How::Work, How::Near, How::School].iter().position(|h| *h == x.1)));
        l.dedup_by_key(|x| x.0);
        let mut l: Vec<Bond> = l.into_iter().map(|(q, how)| self.bond(p, q, how)).filter(|b| b.like > 0.30 || b.like < -0.90).collect();
        l.sort_by(|a, b| b.like.total_cmp(&a.like));
        // nobody has more than a handful
        let bad = l.iter().filter(|b| b.like < 0.0).count();
        let good = l.len() - bad;
        (0..l.len()).filter(|i| *i < LIST.min(good) || *i >= good && *i >= l.len() - bad.min(3)).map(|i| l[i]).collect()
    }
    // what somebody is to them, in a word
    pub fn as_said(&self, p: u32, q: u32) -> String {
        let r = self.related(p, q);
        if r.is_empty() { self.name(q) } else { format!("my {r} {}", self.first(q)) }
    }
    fn listed(&self, l: &[String]) -> String {
        match l.len() {
            0 => String::new(),
            1 => l[0].clone(),
            n => format!("{} and {}", l[..n - 1].join(", "), l[n - 1]),
        }
    }
    pub fn hello(&self, p: u32, known: bool, like: f32, hour: f32) -> String {
        let m = self.mind(p);
        let day = if hour < 5.0 || hour >= 22.0 { "It is late" } else if hour < 11.0 { "Good morning" } else if hour < 18.0 { "Good day" } else { "Good evening" };
        if like < -0.45 {
            return "You again. Say what you want and then leave me alone.".into();
        }
        match (known, m[1] > 0.25, m[4] > 0.45) {
            (true, true, _) => format!("{day}! Good to see you again."),
            (true, _, _) => format!("{day}. What is it?"),
            (false, _, true) => format!("{day}. I have not got all day."),
            (false, true, _) => format!("{day}! I don't think we have met."),
            _ => format!("{day}."),
        }
    }
    // Does anybody need help? Their own trouble or one under their roof comes with the answer: that is what can be seen to here and now. Else they
    // tell of somebody else in the place, and where to find them. `seen`: the player has done that one already, the books only know tomorrow
    pub fn help(&self, p: u32, from: (f32, f32), like: f32, seen: &dyn Fn(&Trouble) -> bool) -> (String, Option<&Trouble>) {
        if self.refuses(Ask::Help, like) {
            return (self.answer(p, Ask::Help, from, like), None);
        }
        let place = self.house(self.home(p)).place;
        let open: Vec<&Trouble> = self.past.as_ref().map_or(vec![], |l| l.open.iter().filter(|t| t.days <= HANDS && self.house(self.home(t.who)).place == place && !seen(t)).collect());
        let why = |t: &Trouble, i: bool| match (t.why, i) {
            (POOR, true) => " And I cannot pay for it.",
            (POOR, _) => " And there is no money for it.",
            (LANDLORD, _) => " And whoever the house belongs to does not want to pay for it.",
            (OWES, true) => " Somebody would have to talk to them.",
            (OWES, _) => " Somebody ought to talk to that landlord.",
            (AFRAID, true) => " I should have sent for somebody, but I am afraid to.",
            (AFRAID, _) => " They are afraid to send for anybody.",
            (_, true) => " I have asked around, and nobody comes.",
            _ => " And nobody comes.",
        };
        let since = |t: &Trouble| match self.today - 1 - t.since { d if d < 1 => "Since yesterday".to_string(), d if d < 14 => format!("For {} now", count(d as usize, "day", "days")), d => format!("For {} weeks now", d / 7) };
        // the worst first: what cannot wait
        if let Some(t) = open.iter().filter(|t| t.who == p).min_by_key(|t| t.till) {
            return (format!("Yes. {} {}.{}", self.in_words(t, p), since(t), why(t, true)), Some(t));
        }
        if let Some(t) = open.iter().filter(|t| self.home(t.who) == self.home(p)).min_by_key(|t| t.till) {
            return (format!("Yes, here at home. {} {}.{}", self.in_words(t, p), since(t), why(t, false)), Some(t));
        }
        // of whom would they know: their own people, and who lives near
        let own: Vec<u32> = self.kin(p).into_iter().chain(self.bonds(p).iter().filter(|b| b.like > 0.0).map(|b| b.who)).collect();
        let h = self.house(self.home(p));
        let far = |t: &Trouble, o: (f32, f32)| { let s = self.house(self.home(t.who)); (s.at.0 - o.0).hypot(s.at.1 - o.1) };
        let Some(t) = open.iter().filter(|t| own.contains(&t.who) || far(t, h.at) < 250.0).min_by(|a, b| { let k = |t: &Trouble| (!own.contains(&t.who), far(t, h.at)); k(a).0.cmp(&k(b).0).then(k(a).1.total_cmp(&k(b).1)) }) else {
            return (if open.is_empty() { "Not that I know of. We manage here." } else { "Not me, thank you. In this street everybody manages." }.into(), None);
        };
        let s = self.house(self.home(t.who));
        (format!("Not me. But {} might. {} {}.{} {}", self.as_said(p, t.who), self.in_words(t, p), since(t), why(t, false), match way(from, s.at) { Some((way, m)) => format!("You find them if you go {way} from here, about {m} m."), None => "They live right here.".into() }), None)
    }
    // a trouble as `p` says it, their own or that of somebody else
    fn in_words(&self, t: &Trouble, p: u32) -> String {
        let l = self.past.as_ref().unwrap();
        let name = |q: u32| if q == NONE { "somebody".to_string() } else { self.as_said(p, q) };
        let what = l.texts[t.text as usize].replace("{by}", &name(t.by)).replace("{and}", &name(t.and));
        said(&what, if t.who == p { None } else { Some(self.first(t.who)) }.as_deref())
    }
    // somebody who can't stand whoever asks tells them nothing about themselves. The way somewhere they still tell
    pub fn refuses(&self, ask: Ask, like: f32) -> bool {
        like < -0.45 && !matches!(ask, Ask::Where(_))
    }
    // the answer of somebody who stands there. from: that place
    pub fn answer(&self, p: u32, ask: Ask, from: (f32, f32), like: f32) -> String {
        let m = self.mind(p);
        let day = self.today - 1;
        let home = self.house(self.home(p));
        let town = &self.places[home.place as usize];
        if self.refuses(ask, like) {
            return ["That is none of your business.", "Ask somebody else.", "We have nothing to talk about."][hash(p) as usize % 3].into();
        }
        match ask {
            Ask::Who => {
                let a = self.age(p, self.today);
                let mother = self.pe(3, p);
                let from = self.pe(7, p);
                let born = if mother == NONE {
                    "I was not born here, I came from far away.".to_string()
                } else if from == home.place {
                    format!("I was born here in {}.", town.name)
                } else if from == NONE {
                    format!("I live in {} now.", town.name)
                } else {
                    format!("I was born in {}, but I live in {} now.", self.places[from as usize].name, town.name)
                };
                let kind = self.nature(p);
                let kind = if kind.starts_with("of an") { "There is nothing special about me.".to_string() } else { format!("People say I am {kind}.") };
                format!("{}, {}. {born} {kind}", self.name(p), count(a.max(0) as usize, "year old", "years old"))
            }
            Ask::Work => match self.job(p, day) {
                Some(j) => {
                    let years = (day - j.from).div_euclid(YEAR);
                    let long = if years < 1 { "only since this year".to_string() } else { format!("for {}", count(years as usize, "year", "years")) };
                    let much = if m[2] > 0.35 { " There is always something to do, and I like it that way." } else if m[2] < -0.35 { " It is work. The best part of it is the evening." } else { "" };
                    let with = self.staff(j.firm, day).len();
                    let many = if with > 1 { format!(" There are {with} of us.") } else { " I do it all on my own.".into() };
                    format!("I am {} at {}, {long}.{many}{much}", an(self.title_in(j.firm, j.boss, p, day)), self.firm(j.firm))
                }
                None if self.age(p, self.today) >= 60 => "I have worked long enough. These days I look after the garden and watch the others hurry.".into(),
                None if self.children(p).iter().any(|k| self.alive(*k) && self.age(*k, self.today) < 6) => "I am at home with the children. Believe me, that is work.".into(),
                None => "I have no work at the moment. If you hear of something, tell me.".into(),
            },
            Ask::Family => {
                let mut o = vec![];
                match self.partners(p).last() {
                    Some(q) if self.alive(*q) => o.push(format!("I am married to {}.", self.name(*q))),
                    Some(q) => o.push(format!("I was married to {}. That was before {}.", self.name(*q), if self.woman(*q) { "she died" } else { "he died" })),
                    None => o.push(if self.age(p, self.today) < 24 { "I am not married. There is time for that.".into() } else { "I never married.".into() }),
                }
                let kids: Vec<u32> = self.children(p).into_iter().filter(|k| self.alive(*k)).collect();
                if !kids.is_empty() {
                    let l: Vec<String> = kids.iter().take(5).map(|k| self.first(*k).to_string()).collect();
                    o.push(if kids.len() == 1 { format!("One child, {}.", l[0]) } else { format!("{} children: {}{}.", upper(["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"].get(kids.len()).unwrap_or(&"Many")), self.listed(&l), if kids.len() > 5 { " and more" } else { "" }) });
                }
                let old: Vec<String> = self.parents(p).filter(|q| self.alive(*q)).map(|q| self.first(q).to_string()).collect();
                if !old.is_empty() {
                    o.push(format!("My {} {} still alive, {}.", if old.len() > 1 { "parents" } else if self.parents(p).any(|q| self.alive(q) && self.woman(q)) { "mother" } else { "father" }, if old.len() > 1 { "are" } else { "is" }, self.listed(&old)));
                }
                o.join(" ")
            }
            Ask::Friends => {
                let l: Vec<Bond> = self.bonds(p).into_iter().filter(|b| b.like > 0.0).collect();
                let Some(b) = l.first() else { return if m[1] < -0.2 { "I keep to myself. It is quieter.".into() } else { "Nobody I would call that. Not yet.".into() } };
                let why = FRIEND[b.how as usize][b.why as usize % 4];
                let mut o = if why.ends_with("without") { format!("{why} {}.", self.as_said(p, b.who)) } else { format!("{}, above all. {why}.", upper(&self.as_said(p, b.who))) };
                let rest: Vec<String> = l.iter().skip(1).take(3).map(|b| self.as_said(p, b.who)).collect();
                if !rest.is_empty() {
                    o += &format!(" And {}.", self.listed(&rest));
                }
                o
            }
            Ask::Feuds => {
                let Some(b) = self.bonds(p).into_iter().rev().find(|b| b.like < 0.0) else { return if m[4] > 0.3 { "Plenty of people get on my nerves. Nobody I would call an enemy.".into() } else { "No. I get along with everybody.".into() } };
                let why = FEUD[b.how as usize][(b.why >> 8) as usize % 5];
                let worst = if b.why >> 20 & 3 == 0 { " We have not spoken a word since." } else if m[4] > 0.3 { " One of these days I will say what I think." } else { "" };
                format!("{}. It began with {why}.{worst}", upper(&self.as_said(p, b.who)))
            }
            Ask::House => {
                let (h, day_of) = (self.held(self.home(p)), |d: i32| self.today - d < 3 * YEAR);
                let last = self.dealt.of(self.home(p)).iter().map(|k| self.deal(*k)).filter(|d| d.how.owns()).last();
                let ours = h.owner == p || self.wed(p) == Some(h.owner);
                let mut o = if ours {
                    let we = if h.owner == p { "It is mine." } else { "It is ours." };
                    match last {
                        Some(d) if d.how == Got::Raised => format!("{we} Built with our own hands, and you can see it here and there."),
                        Some(d) if d.how == Got::Built => format!("{we} It was built for us, and it cost {}.", crowns(d.price)),
                        Some(d) if d.how == Got::Bought => format!("{we} We bought it {} for {}.", if day_of(d.day) { "not long ago".to_string() } else { format!("in {}", ad(d.day)) }, crowns(d.price)),
                        Some(d) if d.how == Got::Left => format!("{we} It has been in the family. I would not sell it."),
                        _ => we.to_string(),
                    }
                } else if h.owner == NONE {
                    "It belongs to the parish, as long as nobody asks.".into()
                } else if h.rent > 0.0 {
                    let up: Vec<f32> = self.dealt.of(self.home(p)).iter().map(|k| self.deal(*k)).filter(|d| matches!(d.how, Got::Let | Got::Rent)).map(|d| d.price).collect();
                    let more = up.len() > 1 && up[up.len() - 1] > up[up.len() - 2] * 1.1;
                    format!("It belongs to {}. We pay {} a month.{}", self.as_said(p, h.owner), crowns(h.rent / 12.0), if more { " It used to be less." } else { "" })
                } else {
                    format!("It belongs to {}. Family does not pay rent.", self.as_said(p, h.owner))
                };
                let let_: Vec<u32> = self.owns(p).filter(|x| *x != self.home(p) && self.held(*x).rent > 0.0).collect();
                if !let_.is_empty() {
                    let much: f32 = let_.iter().map(|x| self.held(*x).rent).sum();
                    o += &format!(" And I let {}, for {} a month.", if let_.len() == 1 { "another one".to_string() } else { format!("{} others", let_.len()) }, crowns(much / 12.0));
                }
                o
            }
            Ask::Town => {
                let old = year(self.today) - year(town.from);
                let story = self.news.iter().filter(|n| n.place == home.place).max_by(|a, b| a.weight.total_cmp(&b.weight)).map(|n| self.told(n));
                let story = story.map(|l| { let t: String = l.bits.iter().map(|b| match b { Bit::Say(t) | Bit::Link(t, _) => t.as_str() }).collect(); format!(" The old ones still talk about {}: \"{}\"", l.when, t.trim()) }).unwrap_or_default();
                format!("{} has been here for {}. {} of us live here now.{story}", town.name, count(old.max(1) as usize, "year", "years"), thousands(town.pop as usize))
            }
            Ask::News => {
                // what happened among those they know, or in the place
                let mut o: Vec<(i32, String)> = vec![];
                for q in self.kin(p).into_iter().chain(self.bonds(p).iter().map(|b| b.who)) {
                    for e in self.happened.of(q) {
                        let (d, kind, _, a, b) = self.event(*e);
                        if d < self.today - 3 * YEAR || kind != Kind::Wed as u32 {
                            continue;
                        }
                        let other = if a == q { b } else { a };
                        if other != p {
                            o.push((d, format!("{} married {}.", upper(&self.as_said(p, q)), self.name(other))));
                        }
                    }
                    if let Some(k) = self.children(q).last().filter(|k| self.born(**k) > self.today - 2 * YEAR && self.alive(**k) && !self.parents(**k).any(|m| m == p)) {
                        o.push((self.born(*k), format!("{} had a child, little {}.", upper(&self.as_said(p, q)), self.first(*k))));
                    }
                }
                o.sort_by_key(|x| std::cmp::Reverse(x.0));
                o.dedup_by(|a, b| a.1 == b.1);
                match o.first() {
                    Some((d, t)) => format!("{t} That was {}.", { let n = self.today - d; if n < 60 { "only just now".to_string() } else if n < YEAR { format!("{} months ago", n / 30) } else { count((n / YEAR) as usize, "year ago", "years ago") } }),
                    None => "Nothing ever happens here. I don't mind.".into(),
                }
            }
            Ask::Health => {
                let own = self.ill_on(day).find(|c| c.who == p);
                if let Some(c) = own {
                    return format!("Keep your distance. I think it is {}.", self.ill_name(c.strain));
                }
                let mut l: Vec<(u32, usize)> = vec![];
                let mut near = None;
                let own: Vec<u32> = self.kin(p).into_iter().chain(self.bonds(p).iter().filter(|b| b.like > 0.0).map(|b| b.who)).collect();
                for c in self.ill_on(day).filter(|c| c.place == home.place) {
                    match l.iter_mut().find(|x| x.0 == c.strain) { Some(x) => x.1 += 1, None => l.push((c.strain, 1)) }
                    if own.contains(&c.who) {
                        near = Some(c.who);
                    }
                }
                let Some((x, n)) = l.iter().copied().max_by_key(|x| x.1) else { return self.weighs(p).unwrap_or_else(|| "I am well, thank you. Nobody is ill here that I know of.".into()) };
                let mut o = going_round(&self.ill_name(x), n, &town.name);
                if let Some(q) = near {
                    o += &format!(" {} too.", upper(&self.as_said(p, q)));
                }
                o
            }
            Ask::Help => self.help(p, from, like, &|_| false).0,
            Ask::Where(k) => {
                let (name, kinds) = WHERE[k as usize % WHERE.len()];
                let best = self.businesses(home.place).iter().filter(|f| self.open(**f) && kinds.contains(&self.trade(**f))).map(|f| (self.shop(*f), *f)).min_by(|a, b| { let d = |s: &Spot| (s.at.0 - from.0).hypot(s.at.1 - from.1); d(&a.0).total_cmp(&d(&b.0)) });
                let Some((s, f)) = best else { return format!("You won't find {name} in {}. You would have to go to another place for that.", town.name) };
                match way(from, s.at) {
                    None => format!("You are standing right in front of it: {}.", self.firm(f)),
                    Some((way, m)) => format!("{}. Go {way} from here, about {m} m.", self.firm(f)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_trouble_has_somebody() {
        assert_eq!(said("put their back out lifting", None), "I put my back out lifting.");
        assert_eq!(said("put their back out lifting", Some("Ada")), "Ada put their back out lifting.");
        assert_eq!(said("the old roof was worn through", None), "The old roof was worn through.");
        assert_eq!(way((0.0, 0.0), (3.0, 4.0)), None);
        assert_eq!(way((0.0, 0.0), (0.0, -120.0)), Some(("north", 100.0)));
    }
    #[test]
    fn one_has_it_many_have_it() {
        assert_eq!(going_round("flux", 1, "Ash"), "I am well. But the flux is going around, 1 in Ash has it.");
        assert_eq!(going_round("the flux", 3, "Ash"), "I am well. But the flux is going around, 3 in Ash have it.");
    }
    // WORLD=worlds/108079: how many friends and feuds people have, and what some of them say
    #[test]
    fn people_talk() {
        let Ok(w) = std::env::var("WORLD") else { return println!("SKIPPED: no WORLD") };
        let b = Book::read(Path::new(&w)).expect("nobody lives there");
        let big = (0..b.places.len() as u32).max_by_key(|p| b.places[*p as usize].pop).unwrap();
        let all: Vec<u32> = b.houses(big).iter().flat_map(|h| b.lives(*h).to_vec()).filter(|p| b.alive(*p) && b.age(*p, b.today) > 16).collect();
        let t0 = std::time::Instant::now();
        let some: Vec<u32> = all.iter().step_by((all.len() / 300).max(1)).copied().collect();
        let (mut good, mut bad, mut none) = (0, 0, 0);
        for p in &some {
            let l = b.bonds(*p);
            let n = l.iter().filter(|x| x.like > 0.0).count();
            (good, bad, none) = (good + n, bad + l.len() - n, none + (n == 0) as usize);
            for x in l.iter().filter(|x| x.how != How::Near) {
                // the other one says the same
                let same = b.bond(x.who, *p, x.how).like;
                assert!((same - x.like).abs() < 1e-5);
            }
        }
        let n = some.len() as f32;
        println!("RESULT {} of {} people: {:.1} friends and {:.2} feuds each, {none} without a friend; {:.2} ms each", some.len(), all.len(), good as f32 / n, bad as f32 / n, t0.elapsed().as_secs_f32() * 1000.0 / n);
        let at = b.places[big as usize].at;
        for p in some.iter().step_by(some.len() / 7 + 1) {
            println!("\n{}", b.hello(*p, false, 0.0, 9.0));
            for a in [Ask::Who, Ask::Work, Ask::Family, Ask::Friends, Ask::Feuds, Ask::Town, Ask::News, Ask::Health, Ask::Where(0), Ask::Where(2)] {
                println!("  {a:?}: {}", b.answer(*p, a, at, 0.0));
            }
        }
    }
}
