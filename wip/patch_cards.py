# puts the reading of "talk" cards into cards.rs
S='/tmp/claude-0/s/046816329543/scratchpad/city'
p=S+'/work-life/p2/worldsim/src/household/cards.rs'
s=open(p).read()
def sub(a,b):
    global s
    assert a in s,a
    s=s.replace(a,b,1)
sub("pub enum As { Plain, Sleep, Cook, Eat, Shop, Mend, Way, Work, Wait, Idle, Bed }\nconst ASES: [(&str, As); 10] = [","pub enum As { Plain, Sleep, Cook, Eat, Shop, Mend, Way, Work, Wait, Idle, Talk, Phone }\nconst ASES: [(&str, As); 11] = [")
sub('("idle", As::Idle), ("bed", As::Bed)]','("idle", As::Idle), ("talk", As::Talk), ("phone", As::Phone)]')
sub("pub struct Feel { pub by: f32,","""// ---- what one can say
// how things have to stand between the two for it, and what it is about
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum When { Any, Low, Worried, Sore, Guilty, Sweet, Pair, Both }
const WHENS: [(&str, When); 7] = [("low", When::Low), ("worried", When::Worried), ("sore", When::Sore), ("guilty", When::Guilty), ("sweet", When::Sweet), ("pair", When::Pair), ("both", When::Both)];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Topic { Weather, News, Gossip, Common, Shared, Child, Work, Grudge, Guilt, Worry, Trouble }
const TOPICS: [(&str, Topic); 11] = [("weather", Topic::Weather), ("news", Topic::News), ("gossip", Topic::Gossip), ("common", Topic::Common), ("shared", Topic::Shared), ("child", Topic::Child), ("work", Topic::Work), ("grudge", Topic::Grudge), ("guilt", Topic::Guilt), ("worry", Topic::Worry), ("trouble", Topic::Trouble)];
// what the program has to do when it goes well, or badly
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Leads { Nothing, Quarrel, Peace, Pair, Meet }
const LEADS: [(&str, Leads); 4] = [("quarrel", Leads::Quarrel), ("peace", Leads::Peace), ("pair", Leads::Pair), ("meet", Leads::Meet)];
pub struct Say {
    pub id: String,
    pub says: String,
    pub well: Vec<String>,  // what comes back: one of these
    pub badly: Vec<String>,
    pub what: Vec<String>,
    pub when: When,
    pub topic: Option<Topic>,
    pub known: (f32, f32),  // how well they have to know the other, like them, trust them, love them
    pub like: (f32, f32),
    pub trust: (f32, f32),
    pub love: (f32, f32),
    pub often: f32,
    pub draw: [f32; 5],
    pub hard: f32,          // how easily it goes wrong
    pub wears: f32,         // and how much more so when it is said again
    pub again: f32,         // hours after which a third of that is left
    pub by: [f32; 4],       // like, trust, love, known: how much more of it there is when it goes well
    pub hurts: f32,         // how much less they are liked when it does not
    pub gives: [f32; N],
    pub feel: Option<Feel>, // of both when it goes well
    pub sting: Option<Feel>, // of whoever said it when it does not
    pub leads: Leads,
}
pub struct Feel { pub by: f32,""")
sub("    pub offers: Vec<Offer>,\n    pub by: HashMap","    pub offers: Vec<Offer>,\n    pub says: Vec<Say>,\n    pub by: HashMap")
sub("    pub id: String,\n    pub card: usize,","    pub id: String,\n    pub noun: String, // what it is called when people talk about it: \"the cinema\"\n    pub card: usize,")
sub("needs: 0, stocks: 0, most: 1.0, plus: [0.0; N], card, does,",'noun: p.text("noun", false, bad), needs: 0, stocks: 0, most: 1.0, plus: [0.0; N], card, does,')
# one feel reader for both
sub("""        let feel = |p: &mut Part, bad: &mut Bad| p.get("feel").map(|v| {
            let mut q = Part::new(format!("{at}, feel"), v, bad);
            let f = Feel { by: q.num("by", None, -0.6, 0.6, bad), hours: q.num("hours", Some(3.0), 0.2, 72.0, bad), p: q.num("p", Some(1.0), 0.01, 1.0, bad), says: q.text("says", true, bad) };
            q.end(bad);
            f
        });
        let feel = feel(&mut p, bad);
""","""        let feel = p.feel("feel", bad);
""")
sub("    fn end(self, bad: &mut Bad) {","""    fn feel(&mut self, k: &'static str, bad: &mut Bad) -> Option<Feel> {
        let v = self.get(k)?;
        let mut q = Part::new(format!("{}, {k}", self.at), v, bad);
        let f = Feel { by: q.num("by", None, -0.6, 0.6, bad), hours: q.num("hours", Some(3.0), 0.2, 72.0, bad), p: q.num("p", Some(1.0), 0.01, 1.0, bad), says: q.text("says", true, bad) };
        q.end(bad);
        Some(f)
    }
    fn words(&mut self, k: &'static str, bad: &mut Bad) -> Vec<String> {
        let at = self.at.clone();
        self.list(k, bad).iter().map(|w| w.as_str().map_or_else(|| { bad.push(format!("{at}: `{k}` is a list of words")); String::new() }, |w| w.trim().into())).collect()
    }
    fn end(self, bad: &mut Bad) {""")
sub("impl Cards {\n    pub fn read(","""impl Say {
    fn read(name: &str, v: &Value, bad: &mut Bad) -> Say {
        let mut p = Part::new(format!("{name}.json, a line"), v, bad);
        let id = p.text("id", true, bad);
        p.at = format!("{name}.json, {id}");
        let mut one = |k: &'static str, of: &[&str]| p.v.get(k).is_some().then(|| p.one(k, of, bad)).flatten();
        let when = one("when", &WHENS.map(|w| w.0)).map_or(When::Any, |i| WHENS[i].1);
        let topic = one("topic", &TOPICS.map(|w| w.0)).map(|i| TOPICS[i].1);
        let leads = one("leads", &LEADS.map(|w| w.0)).map_or(Leads::Nothing, |i| LEADS[i].1);
        // from -1 for like and trust, from 0 for the others
        let mut range = |k: &'static str, lo: f32| -> (f32, f32) {
            let Some(v) = p.get(k) else { return (lo, 1.0) };
            let n: Vec<f32> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default();
            if n.len() == 2 && lo <= n[0] && n[0] < n[1] && n[1] <= 1.0 { return (n[0], n[1]) }
            bad.push(format!("{}: `{k}` has to be two numbers from {lo} to 1, the smaller one first", p.at));
            (lo, 1.0)
        };
        let (known, like, trust, love) = (range("known", 0.0), range("like", -1.0), range("trust", -1.0), range("love", 0.0));
        let s = Say {
            says: p.text("says", true, bad), well: p.words("well", bad), badly: p.words("badly", bad), what: p.words("what", bad), when, topic, leads, known, like, trust, love,
            often: p.num("often", Some(1.0), 0.0, 5.0, bad), draw: p.some("draw", &TRAITS, -1.0, 1.0, bad), hard: p.num("hard", Some(0.0), -0.5, 1.0, bad), wears: p.num("wears", Some(0.12), 0.0, 1.0, bad), again: p.num("again", Some(24.0), 1.0, 9000.0, bad),
            by: [p.num("like+", Some(0.0), -0.1, 0.1, bad), p.num("trust+", Some(0.0), -0.1, 0.1, bad), p.num("love+", Some(0.0), 0.0, 0.1, bad), p.num("known+", Some(0.0), 0.0, 0.1, bad)], hurts: p.num("hurts", Some(0.005), 0.0, 0.3, bad),
            gives: p.some("gives", &NEEDS, -0.5, 0.5, bad), feel: p.feel("feel", bad), sting: p.feel("sting", bad), id,
        };
        if s.says.contains("{what}") == s.what.is_empty() {
            bad.push(format!("{}: {{what}} in `says` and the list `what` belong together", p.at));
        }
        if (s.topic.is_some()) != [&s.says].into_iter().chain(&s.well).any(|w| w.contains("{topic}")) && s.topic != Some(Topic::Guilt) {
            bad.push(format!("{}: {{topic}} in `says` or `well` and the word `topic` belong together", p.at));
        }
        if s.leads == Leads::Pair && s.when != When::Both {
            bad.push(format!("{}: whoever is to become a couple has to be free for it: `when` has to be both", p.at));
        }
        if s.says.ends_with('.') {
            bad.push(format!("{}: `says` goes on after a name and has no full stop", p.at));
        }
        p.end(bad);
        s
    }
}
impl Cards {
    pub fn read(""")
sub("""            let b = &mut bad;
            let mut p = Part::new(format!("{file}.json"), &v, b);
""","""            let b = &mut bad;
            let mut p = Part::new(format!("{file}.json"), &v, b);
            if v.get("talk").is_some() {
                p.text("talk", true, b);
                p.text("about", true, b);
                for v in p.list("lines", b) {
                    let s = Say::read(file, v, b);
                    if c.says.iter().any(|o| o.id == s.id) {
                        b.push(format!("{file}.json: something to say is already called `{}`", s.id));
                    }
                    c.says.push(s);
                }
                p.end(b);
                continue;
            }
""")
sub('("sit about", As::Idle, &mut c.idle)]','("sit about", As::Idle, &mut c.idle), ("talk", As::Talk, &mut c.talk), ("phone somebody", As::Phone, &mut c.phone)]')
sub("    pub idle: usize,\n}","    pub idle: usize,\n    pub talk: usize,\n    pub phone: usize,\n}")
open(p,'w').write(s)
