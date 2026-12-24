// What there is to make and to do, and the kinds of businesses that do it. One unit of a ware is what one worker makes in a year where the place
// is as good as it gets: all amounts are counted in work, and fewer hands for the same thing show as a smaller share of it (`need`).
pub const W: usize = 24;
pub const K: usize = 25;
// the wares
pub const GRAIN: usize = 0;
pub const STOCK: usize = 1;
pub const FISH: usize = 2;
pub const TIMBER: usize = 3;
pub const STONE: usize = 4;
pub const ORE: usize = 5;
pub const COAL: usize = 6;
pub const BREAD: usize = 7;
pub const CLOTH: usize = 8;
pub const TOOLS: usize = 9;
pub const FURNITURE: usize = 10;
pub const DRINK: usize = 11;
pub const MACHINES: usize = 12;
pub const MEDICINE: usize = 13;
pub const SHOPS: usize = 14;
pub const INNS: usize = 15;
pub const CARE: usize = 16;
pub const SCHOOL: usize = 17;
pub const BUILDING: usize = 18;
pub const HAULAGE: usize = 19;
pub const OFFICES: usize = 20;
pub const REPAIRS: usize = 21;
pub const POWER: usize = 22;
pub const ORDER: usize = 23;
// the kinds of businesses
pub const FARM: usize = 0;
pub const HERDS: usize = 1;
pub const BOATS: usize = 2;
pub const WOODS: usize = 3;
pub const QUARRY: usize = 4;
pub const MINE: usize = 5;
pub const COLLIERY: usize = 6;
pub const BAKER: usize = 7;
pub const WEAVER: usize = 8;
pub const SMITH: usize = 9;
pub const JOINER: usize = 10;
pub const BREWER: usize = 11;
pub const ENGINES: usize = 12;
pub const CHEMIST: usize = 13;
pub const SHOP: usize = 14;
pub const INN: usize = 15;
pub const DOCTOR: usize = 16;
pub const HOSPITAL: usize = 17;
pub const TEACHER: usize = 18;
pub const BUILDER: usize = 19;
pub const CARTER: usize = 20;
pub const OFFICE: usize = 21;
pub const GARAGE: usize = 22;
pub const PLANT: usize = 23;
pub const HALL: usize = 24;

pub struct Ware {
    pub name: &'static str,
    pub unit: &'static str, // what a price is for
    pub usual: f32,         // crowns
    pub need: [f32; 4],     // the share of all work that people want it to be, in the years 1, 100, 200 and 300
    pub far: f32,           // how much dearer it gets with every km; what cannot be carried is walked to
    pub goods: bool,
}
const fn ware(name: &'static str, unit: &'static str, usual: f32, need: [f32; 4], far: f32, goods: bool) -> Ware {
    Ware { name, unit, usual, need, far, goods }
}
pub const WARES: [Ware; W] = [
    ware("Grain", "a sack of grain", 18.0, [0.080, 0.050, 0.020, 0.006], 0.012, true),
    ware("Meat and milk", "a joint of meat", 7.0, [0.150, 0.110, 0.050, 0.015], 0.014, true),
    ware("Fish", "a basket of fish", 5.0, [0.070, 0.050, 0.020, 0.006], 0.018, true),
    ware("Timber", "a cord of wood", 24.0, [0.070, 0.045, 0.015, 0.003], 0.020, true),
    ware("Stone", "a cart of stone", 15.0, [0.010, 0.010, 0.004, 0.002], 0.024, true),
    ware("Ore", "a cart of ore", 40.0, [0.0, 0.0, 0.0, 0.0], 0.007, true),
    ware("Coal", "a sack of coal", 9.0, [0.0, 0.012, 0.012, 0.002], 0.008, true),
    ware("Bread", "a loaf of bread", 2.0, [0.050, 0.050, 0.040, 0.030], 0.020, true),
    ware("Cloth", "a coat", 65.0, [0.080, 0.080, 0.045, 0.015], 0.004, true),
    ware("Tools", "an axe", 34.0, [0.035, 0.040, 0.025, 0.012], 0.004, true),
    ware("Furniture", "a chair", 28.0, [0.030, 0.030, 0.025, 0.015], 0.010, true),
    ware("Drink", "a jug of beer", 3.0, [0.030, 0.030, 0.020, 0.012], 0.012, true),
    ware("Machines", "an engine", 900.0, [0.0, 0.005, 0.040, 0.070], 0.002, true),
    ware("Medicine", "a bottle of medicine", 12.0, [0.0, 0.003, 0.008, 0.012], 0.002, true),
    ware("Shops", "a week's shopping", 22.0, [0.030, 0.060, 0.110, 0.140], 0.065, false),
    ware("Inns", "a meal at the inn", 6.0, [0.020, 0.030, 0.045, 0.075], 0.060, false),
    ware("Care", "a visit to the doctor", 20.0, [0.010, 0.015, 0.040, 0.110], 0.040, false),
    ware("Schooling", "a year of school", 80.0, [0.010, 0.025, 0.050, 0.080], 0.080, false),
    ware("Building", "a new roof", 450.0, [0.070, 0.070, 0.070, 0.070], 0.035, false),
    ware("Haulage", "a cart for a day", 14.0, [0.015, 0.030, 0.035, 0.040], 0.025, false),
    ware("Offices", "an hour at the office", 30.0, [0.0, 0.010, 0.050, 0.120], 0.030, false),
    ware("Repairs", "a repair", 45.0, [0.0, 0.0, 0.015, 0.030], 0.040, false),
    ware("Power", "a month of light", 16.0, [0.0, 0.0, 0.008, 0.012], 0.004, false),
    ware("Public order", "a year's dues", 35.0, [0.010, 0.020, 0.040, 0.060], 0.050, false),
];

// where a business of this kind stands
#[derive(Clone, Copy, PartialEq)]
pub enum Site { Town, Fields, Shore, Woods, Hills, Ore, Coal, Edge }
pub struct Trade {
    pub name: [&'static str; 2], // early and late
    pub ware: usize,
    pub uses: &'static [(usize, f32, f32)], // how much of what for one unit, early and late
    pub most: [f32; 3], // how many work there at most, in the years 1, 150 and 300
    pub from: i32,
    pub turn: i32,      // from this year on the late words hold
    pub site: Site,
    pub public: bool,   // it belongs to the place: one of a kind, nobody inherits it, it cannot go broke
    pub boss: [&'static str; 2],
    pub hand: [&'static str; 2], // several, with a bar between them; behind a + those that `title` does not give
    pub called: &'static [(&'static str, i32, i32)], // {F} the family, {P} the place, {I} the name of an inn; from and until which year
    pub like: [f32; 5], // who is drawn to it: bold, warm, hard-working, curious, hot-tempered
}
const LATE: i32 = 999;
pub const TRADES: [Trade; K] = [
    Trade { name: ["Farm", "Farm"], ware: GRAIN, uses: &[(TOOLS, 0.04, 0.1), (MACHINES, 0.0, 0.1)], most: [5.0, 8.0, 14.0], from: 1, turn: 190, site: Site::Fields, public: false, boss: ["farmer", "farmer"], hand: ["farm hand|ploughman|farm hand", "farm worker|tractor driver"], called: &[("{F} Farm", 0, LATE), ("{F} Fields", 0, LATE), ("{F} Homestead", 0, 140), ("Upper {P} Farm", 60, LATE), ("Lower {P} Farm", 60, LATE)], like: [0.0, 0.0, 1.0, 0.0, 0.0] },
    Trade { name: ["Herds", "Stock farm"], ware: STOCK, uses: &[(GRAIN, 0.05, 0.2)], most: [5.0, 8.0, 14.0], from: 1, turn: 190, site: Site::Fields, public: false, boss: ["herder", "stock farmer"], hand: ["herdsman|milker|shepherd", "farm worker|milker+shepherd"], called: &[("{F} Pastures", 0, LATE), ("{F} Dairy", 40, LATE), ("{F} Herds", 0, 170), ("{F} Ranch", 150, LATE)], like: [0.0, 0.5, 1.0, 0.0, 0.0] },
    Trade { name: ["Fishing boats", "Fishery"], ware: FISH, uses: &[(TIMBER, 0.06, 0.02), (CLOTH, 0.02, 0.01)], most: [5.0, 9.0, 24.0], from: 1, turn: 200, site: Site::Shore, public: false, boss: ["skipper", "skipper"], hand: ["fisher|fisher|net maker", "fisher|deckhand|fish packer+net maker"], called: &[("{F}'s Boats", 0, LATE), ("{F} Fishery", 0, LATE), ("{P} Fishing Company", 120, LATE)], like: [1.0, 0.0, 0.5, 0.0, 0.3] },
    Trade { name: ["Woodcutters", "Forestry"], ware: TIMBER, uses: &[(TOOLS, 0.05, 0.1)], most: [6.0, 14.0, 20.0], from: 1, turn: 200, site: Site::Woods, public: false, boss: ["master woodcutter", "forester"], hand: ["woodcutter|sawyer|charcoal burner", "forest worker|saw operator"], called: &[("{F} Timber", 0, LATE), ("{F} Sawmill", 30, LATE), ("{P} Timber Company", 100, LATE)], like: [0.5, -0.3, 1.0, 0.0, 0.0] },
    Trade { name: ["Quarry", "Quarry"], ware: STONE, uses: &[(TOOLS, 0.06, 0.1)], most: [5.0, 14.0, 20.0], from: 4, turn: 210, site: Site::Hills, public: false, boss: ["quarry master", "quarry manager"], hand: ["stonecutter|quarryman", "quarry worker|digger driver+stonecutter"], called: &[("{P} Quarry", 0, LATE), ("{F} Stone", 0, LATE), ("{F} Brickworks", 60, LATE)], like: [0.3, 0.0, 1.0, 0.0, 0.3] },
    Trade { name: ["Mine", "Mine"], ware: ORE, uses: &[(TOOLS, 0.06, 0.08), (TIMBER, 0.08, 0.02)], most: [8.0, 55.0, 80.0], from: 6, turn: 200, site: Site::Ore, public: false, boss: ["mine captain", "mine manager"], hand: ["miner|miner|ore washer", "miner|miner|machine operator"], called: &[("{P} Mine", 0, LATE), ("{F} Mine", 0, LATE), ("{F} Mining", 130, LATE)], like: [0.7, 0.0, 1.0, 0.0, 0.4] },
    Trade { name: ["Coal pit", "Colliery"], ware: COAL, uses: &[(TOOLS, 0.05, 0.08), (TIMBER, 0.08, 0.02)], most: [6.0, 70.0, 80.0], from: 62, turn: 120, site: Site::Coal, public: false, boss: ["pit captain", "colliery manager"], hand: ["collier|collier|hauler", "miner|miner|hoist operator"], called: &[("{P} Colliery", 0, LATE), ("{F} Coal", 0, LATE), ("{F} Pit", 0, 160)], like: [0.7, 0.0, 1.0, 0.0, 0.4] },
    Trade { name: ["Mill and bakery", "Bakery"], ware: BREAD, uses: &[(GRAIN, 0.45, 0.2)], most: [3.0, 7.0, 30.0], from: 1, turn: 130, site: Site::Town, public: false, boss: ["miller", "baker"], hand: ["miller's hand|baker", "baker|baker|delivery driver+miller"], called: &[("{F}'s Mill", 0, 170), ("{P} Mill", 0, 170), ("{F} Bakery", 30, LATE), ("{F}'s Bread", 180, LATE)], like: [0.0, 0.5, 1.0, 0.0, 0.0] },
    Trade { name: ["Weavers", "Cloth mill"], ware: CLOTH, uses: &[(STOCK, 0.3, 0.1)], most: [4.0, 60.0, 50.0], from: 1, turn: 115, site: Site::Town, public: false, boss: ["weaver", "mill owner"], hand: ["weaver|spinner|tailor", "loom operator|seamstress|cutter+tailor"], called: &[("{F} Weavers", 0, 130), ("{F} Tailors", 20, 200), ("{P} Cloth Mill", 105, LATE), ("{F} & Sons Textiles", 115, LATE), ("{F} Clothing", 205, LATE)], like: [0.0, 0.3, 0.7, 0.0, -0.3] },
    Trade { name: ["Smithy", "Ironworks"], ware: TOOLS, uses: &[(ORE, 0.32, 0.2), (TIMBER, 0.14, 0.0), (COAL, 0.0, 0.12)], most: [3.0, 65.0, 60.0], from: 1, turn: 120, site: Site::Town, public: false, boss: ["smith", "works owner"], hand: ["smith's mate|striker", "founder|metalworker|furnace hand+smith"], called: &[("{F} Smithy", 0, 150), ("{P} Ironworks", 100, LATE), ("{F} Steel", 160, LATE), ("{F} Tools", 90, LATE)], like: [0.4, 0.0, 1.0, 0.2, 0.3] },
    Trade { name: ["Joinery", "Furniture works"], ware: FURNITURE, uses: &[(TIMBER, 0.3, 0.1)], most: [3.0, 12.0, 40.0], from: 1, turn: 150, site: Site::Town, public: false, boss: ["joiner", "furniture maker"], hand: ["joiner|turner|apprentice joiner", "joiner|upholsterer|finisher+apprentice joiner"], called: &[("{F} Joinery", 0, LATE), ("{F} Furniture", 120, LATE), ("{F} & Sons", 60, LATE)], like: [0.0, 0.0, 0.7, 0.5, -0.2] },
    Trade { name: ["Brewery", "Brewery"], ware: DRINK, uses: &[(GRAIN, 0.3, 0.1)], most: [3.0, 14.0, 30.0], from: 2, turn: 150, site: Site::Town, public: false, boss: ["brewer", "brewer"], hand: ["brewer's hand|cooper", "brewery worker|bottler+cooper"], called: &[("{F} Brewery", 0, LATE), ("{P} Brewery", 40, LATE), ("{F} Cider", 0, LATE)], like: [0.3, 0.5, 0.4, 0.2, 0.0] },
    Trade { name: ["Engine works", "Machine works"], ware: MACHINES, uses: &[(TOOLS, 0.3, 0.2), (COAL, 0.05, 0.02)], most: [10.0, 45.0, 160.0], from: 92, turn: 185, site: Site::Edge, public: false, boss: ["engineer", "factory owner"], hand: ["fitter|boilermaker|founder", "assembler|machinist|fitter|engineer"], called: &[("{F} Engines", 0, 200), ("{F} Engineering", 120, LATE), ("{P} Motor Works", 205, LATE), ("{F} Machines", 150, LATE)], like: [0.3, 0.0, 0.6, 1.0, 0.0] },
    Trade { name: ["Apothecary", "Pharmacy"], ware: MEDICINE, uses: &[(GRAIN, 0.05, 0.02)], most: [2.0, 12.0, 50.0], from: 48, turn: 165, site: Site::Town, public: false, boss: ["apothecary", "chemist"], hand: ["apothecary's assistant|herb gatherer", "chemist|laboratory assistant|packer"], called: &[("{F} Apothecary", 0, 180), ("{F} Pharmacy", 150, LATE), ("{F} Laboratories", 200, LATE)], like: [-0.3, 0.5, 0.3, 1.0, 0.0] },
    Trade { name: ["Store", "Shop"], ware: SHOPS, uses: &[], most: [2.0, 8.0, 36.0], from: 1, turn: 170, site: Site::Town, public: false, boss: ["storekeeper", "shop owner"], hand: ["storekeeper's help|pedlar", "shop assistant|cashier|storeroom hand"], called: &[("{F}'s Store", 0, 200), ("{F} & Sons Store", 40, 200), ("{F} Goods", 0, LATE), ("{F} Market", 150, LATE), ("{P} Stores", 170, LATE), ("{F} Supermarket", 232, LATE), ("{F} Books", 130, LATE), ("{F} Fashion", 195, LATE), ("{F} Electronics", 225, LATE)], like: [0.0, 0.8, 0.3, 0.0, -0.3] },
    Trade { name: ["Inn", "Restaurant"], ware: INNS, uses: &[(DRINK, 0.12, 0.08), (BREAD, 0.08, 0.06)], most: [4.0, 9.0, 24.0], from: 1, turn: 190, site: Site::Town, public: false, boss: ["innkeeper", "restaurant owner"], hand: ["cook|innservant|stable hand", "cook|waiter|waiter|barkeeper"], called: &[("{I}", 0, LATE), ("{I}", 0, LATE), ("{P} Hotel", 115, LATE), ("{F}'s Kitchen", 190, LATE), ("Cafe {F}", 170, LATE), ("{F}'s Bar", 200, LATE), ("{F}'s Pizzeria", 240, LATE)], like: [0.3, 1.0, 0.2, 0.0, 0.0] },
    Trade { name: ["Healer's house", "Doctor's practice"], ware: CARE, uses: &[(MEDICINE, 0.03, 0.08)], most: [2.0, 4.0, 16.0], from: 1, turn: 90, site: Site::Town, public: false, boss: ["healer", "doctor"], hand: ["midwife|bonesetter", "nurse|nurse|receptionist|doctor+midwife"], called: &[("{F}'s Healing House", 0, 100), ("Dr {F}", 85, LATE), ("{F} Practice", 170, LATE)], like: [0.0, 1.0, 0.3, 0.8, -0.4] },
    Trade { name: ["Hospital", "Hospital"], ware: CARE, uses: &[(MEDICINE, 0.05, 0.08)], most: [4.0, 20.0, 150.0], from: 95, turn: 180, site: Site::Town, public: true, boss: ["head physician", "head physician"], hand: ["nurse|doctor|orderly", "nurse|nurse|nurse|doctor|doctor|orderly|porter"], called: &[("{P} Hospital", 0, LATE)], like: [0.0, 1.0, 0.4, 0.7, -0.4] },
    Trade { name: ["School", "School"], ware: SCHOOL, uses: &[], most: [2.0, 12.0, 70.0], from: 6, turn: 160, site: Site::Town, public: true, boss: ["schoolmaster", "head teacher"], hand: ["teacher", "teacher|teacher|teacher|caretaker"], called: &[("{P} School", 0, LATE), ("{P} University", 999, LATE), ("{P} Grammar School", 90, LATE), ("{P} Girls' School", 120, 240), ("{P} High School", 165, LATE), ("{P} Primary School", 150, LATE), ("{P} Technical College", 175, LATE), ("{P} Nursery School", 180, LATE), ("{F} School", 0, LATE)], like: [-0.2, 0.8, 0.0, 1.0, -0.4] },
    Trade { name: ["Builders", "Builders"], ware: BUILDING, uses: &[(TIMBER, 0.2, 0.05), (STONE, 0.15, 0.06), (TOOLS, 0.05, 0.04)], most: [5.0, 16.0, 50.0], from: 1, turn: 185, site: Site::Town, public: false, boss: ["master builder", "building contractor"], hand: ["carpenter|mason|thatcher|labourer", "bricklayer|electrician|roofer|plumber|crane operator+carpenter|labourer"], called: &[("{F} Builders", 0, LATE), ("{F} & Sons Builders", 50, LATE), ("{F} Construction", 180, LATE)], like: [0.5, 0.0, 0.9, 0.0, 0.2] },
    Trade { name: ["Carters", "Haulage"], ware: HAULAGE, uses: &[(GRAIN, 0.05, 0.0), (MACHINES, 0.0, 0.08)], most: [3.0, 14.0, 45.0], from: 1, turn: 185, site: Site::Town, public: false, boss: ["carter", "haulier"], hand: ["carter|groom|porter", "driver|driver|dispatcher|loader"], called: &[("{F} Carters", 0, 195), ("{F} Haulage", 165, LATE), ("{P} Freight", 130, LATE), ("{F} Transport", 190, LATE), ("{F} Taxi", 195, LATE), ("{P} Buses", 198, LATE)], like: [0.8, 0.0, 0.5, 0.3, 0.3] },
    Trade { name: ["Counting house", "Office"], ware: OFFICES, uses: &[], most: [3.0, 14.0, 80.0], from: 82, turn: 170, site: Site::Town, public: false, boss: ["banker", "director"], hand: ["clerk|scribe|bookkeeper", "clerk|accountant|lawyer|engineer|secretary|programmer"], called: &[("{F} Bank", 0, LATE), ("{P} Savings Bank", 110, LATE), ("{F} Insurance", 150, LATE), ("{F} Law Office", 120, LATE), ("{P} Post Office", 105, LATE), ("{F} Systems", 250, LATE), ("{F} Architects", 165, LATE), ("{P} News", 140, LATE), ("{F} Consulting", 255, LATE), ("{F} Software", 262, LATE), ("{F} Travel", 230, LATE)], like: [0.0, 0.0, 0.4, 0.8, -0.4] },
    Trade { name: ["Garage", "Garage"], ware: REPAIRS, uses: &[(MACHINES, 0.12, 0.1)], most: [2.0, 4.0, 12.0], from: 198, turn: 198, site: Site::Town, public: false, boss: ["mechanic", "mechanic"], hand: ["mechanic|apprentice mechanic", "mechanic|mechanic|parts clerk+apprentice mechanic"], called: &[("{F}'s Garage", 0, LATE), ("{F} Motors", 0, LATE)], like: [0.3, 0.0, 0.6, 0.7, 0.0] },
    Trade { name: ["Power station", "Power station"], ware: POWER, uses: &[(COAL, 0.3, 0.04)], most: [10.0, 20.0, 55.0], from: 192, turn: 192, site: Site::Edge, public: true, boss: ["station engineer", "station engineer"], hand: ["stoker|electrician", "electrician|technician|stoker"], called: &[("{P} Power Station", 0, LATE)], like: [0.0, 0.0, 0.6, 0.8, 0.0] },
    Trade { name: ["Village hall", "Town hall"], ware: ORDER, uses: &[], most: [2.0, 14.0, 130.0], from: 2, turn: 130, site: Site::Town, public: true, boss: ["mayor", "mayor"], hand: ["constable|scribe|watchman", "police officer|clerk|fire fighter|street keeper|police officer"], called: &[("{P} Hall", 0, LATE)], like: [0.5, 0.5, 0.2, 0.3, -0.5] },
];
pub const INNS_1: &str = "Red White Black Golden Silver Old Blue Green Laughing Sleeping Lost Broken Crooked Three Seven Quiet";
pub const INNS_2: &str = "Lion Stag Boar Anchor Ship Crown Bell Fox Swan Horse Oak Heron Kettle Wheel Star Goose Salmon Lantern";
// what something is in a year: the early number, the late one, or between
pub fn over(v: &[f32], first: f32, last: f32, year: i32) -> f32 {
    let t = ((year as f32 - first) / (last - first)).clamp(0.0, 1.0) * (v.len() - 1) as f32;
    let i = (t as usize).min(v.len() - 2);
    v[i] + (v[i + 1] - v[i]) * (t - i as f32)
}
impl Trade {
    pub fn word<'a>(&'a self, w: &[&'a str; 2], day: i32) -> &'a str {
        w[(day / 365 + 1 >= self.turn) as usize]
    }
    // what somebody is there
    pub fn title(&self, boss: bool, who: u32, day: i32) -> &'static str {
        let late = (day / 365 + 1 >= self.turn) as usize;
        if boss {
            return self.boss[late];
        }
        let l = self.hand[late].split('+').next().unwrap();
        l.split('|').nth(crate::grid::hash(who ^ 0x77) as usize % l.split('|').count()).unwrap()
    }
    // all that somebody can be there; those after a + came later, and worlds of before do not know them
    pub fn words(&self, late: bool) -> impl Iterator<Item = &'static str> {
        self.hand[late as usize].split(['|', '+'])
    }
    pub fn needs(&self, year: i32) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.uses.iter().map(move |u| (u.0, over(&[u.1, u.2], 60.0, 260.0, year)))
    }
    pub fn most(&self, year: i32) -> f32 {
        over(&self.most, 1.0, 300.0, year)
    }
}
// the name over the door
pub fn called(kind: usize, which: usize, family: &str, place: &str, id: u32) -> String {
    let t = &TRADES[kind];
    let (a, b): (Vec<&str>, Vec<&str>) = (INNS_1.split(' ').collect(), INNS_2.split(' ').collect());
    let h = crate::grid::hash(id ^ 0x1a2b);
    let (x, y) = (a[h as usize % a.len()], b[(h >> 12) as usize % b.len()]);
    let inn = format!("The {x} {y}{}", if x == "Three" || x == "Seven" { if y == "Fox" { "es" } else if y == "Goose" || y == "Salmon" { "" } else { "s" } } else { "" }).replace("Seven Goose", "Seven Geese").replace("Three Goose", "Three Geese");
    t.called[which % t.called.len()].0.replace("& Sons", if h >> 24 & 3 == 0 { "& Daughters" } else { "& Sons" }).replace("{F}", family).replace("{P}", place).replace("{I}", &inn)
}
