# Lane 5: vehicles to drive, traffic, people on the pavements

Marks: **[F]** a fact, with file and line. **[M]** worked out by me from the finished plans of lane 1 (`work-maker/plans/*/city.bin`), sketches in Python, not the
game. **[P]** my proposal. **[E]** an estimate nobody has measured. **[U]** only the user can decide (all in section 15).
Branches, as they stood on 2026-12-25: `B` = claude/city-buildings (PR #382), `V` = claude/city-views-3 (f497e71), `L1` = claude/city-maker-2 (8a51423), `L4` = claude/city-life (5685f1a). Without a letter: claude/wizardly-bell-sn1vab.

## 1. In short
- **One vehicle, three ways to be moved.** Far from every player it is an entry in the queue of its lane. Near one it drives by eye: keeps its distance, brakes, gives way.
  The one a player drives, and any that is hit, is a body with weight, springs and tyres. It stays the same vehicle, with the same owner on the same errand. **[P]**
- **The clock is the hard part, not the picture.** The day runs 24 times as fast as ours, people walk at their real pace. So 400 m on foot cost two hours of the game, and a drive across the
  city of 2026 costs two hours as well **[M]**. The streets of 2026 bear about 300 drives begun an hour, 4,000 a day; a real city this size has that in half an hour. Section 2 says what follows.
- **Old days first**, because the life begins there: carts, carriages and riders use the same roads, queues and rules as cars; only what pulls is different.
- Driving gets **its own wheels** (about 250 lines). The vehicle controller of rapier3d 0.26 takes a kerb as one jolt and has no handbrake under gas and no tyre that slides (section 7). Rapier keeps what it is good at: bodies that bump into one another.
- Nothing here needs a new crate, a model from outside or a finished movement of people. Until the other agent delivers those, people sit down with what there is (section 8).

## 2. The clock decides how many can be on the way
**[F]** One hour is 150 real seconds (`V:src/folk.rs:24`), people walk 1.3 m/s (`:25`). The game's own day plan reckons with that (`walk()`, `V:src/folk.rs:103`).
**[F]** Lane 4 does not: `way()` in `L4:worldsim/src/household/mod.rs:181` takes 78 m a *minute of the game* on foot and 260 m by vehicle. What one sees is 3.25 m and about 15 m. The two have to agree, or
everybody is due at work before they can have crossed the street.

| Way | metres in an hour of the game | 400 m | 1,720 m (middle drive home to work, 2026) **[M]** |
|---|---|---|---|
| on foot, 1.3 m/s | 195 | 2.1 h | 8.8 h |
| cart at a walk, 1.7 m/s | 255 | 1.6 h | 6.7 h |
| horse at a trot, 3.6 m/s | 540 | 0.7 h | 3.2 h |
| bicycle, 4.5 m/s | 675 | 0.6 h | 2.5 h |
| car with lights and corners, 5.9 m/s on average | 885 | 0.5 h | 1.9 h |

What the streets bear **[M]**: a sketch in which every single car follows the one ahead, waits at the lights of section 5, enters a crossing only if there is room behind it, and looks for another way after 45 s. From homes to firms by the quickest way.

| City and rush | on the road at the most | how it ends |
|---|---|---|
| 4711 in 2026, 150 drives begun an hour, all day | 295 | flows, 6.4 m/s |
| the same, 300 an hour for 5 hours, then 75 | 623 | 4.6 m/s; two hours after it 367, nine hours after it 138: **it dissolves** |
| the same, 450 an hour for 5 hours, then 112 | 1,022 | 4.1, then 2.6 m/s; nine hours after it still 474 on the road |
| the same, 600 an hour for 5 hours, then 150 | 1,412 | 2 m/s, does not dissolve before night |
| the same, 300 an hour for 12 hours, **work nearer** (the nearest of three) | 538 | flows; a drive takes 126 s, not 214 |
| 202 in 2026, 300 an hour for 12 hours | 673 | flows, 5.4 m/s |
| 300 an hour in 4711 **without** another way after 45 s | 882 | 29 stand longer than 90 s after 12 hours, with it none; at 450 an hour 389 against 31 |
| 4711 in 1900, horses and first cars (2.5 to 7 m/s), 150 / 300 an hour for 10 hours | 114 / 294 | flows, 4.1 / 3.2 m/s; a drive takes 100 / 124 s |

**[P]** What follows:
1. **One truth: ways take what they take**, for everybody, seen or not, for the player too. No faster running out of sight: whoever walked past a player would come late because of it.
2. **Aim: 300 drives begun an hour in a rush and at most 5 hours of it, 100 to 150 by day, 30 at night: 500 to 650 moving vehicles at the rush of 2026, 200 to 300 by day, 50 at night; 100 to 200 by day in 1900, 40 to 80 in 1800.** With parked ones the 150 in view of the plan (`docs/MODERN_CITY_PLAN.md`, section 3) are easily there:
   within 250 m of the densest crossing lie 850 bays **[M]**.
3. **About one worker in eleven drives on a given day** (4,000 drives a day, two each, of about 22,000 who work). With work nearer half as many again. The others live near, cycle, or ride with somebody; later tram and bus.
4. **Nobody plans a way of more than two hours.** Whoever would need more looks for work nearer, moves, buys a horse, a bicycle or a car. That is a cause, and a good one: a car gives one hours back.
5. Work has to be near home. Drawn at random the middle distance is 1.3 km **[M]**; it must come under 350 m for those who walk and to about 900 m of road for those who drive (then 300 drives an hour flow all day, and 450 for a while). Lane 1 gives out the jobs, so lane 1 needs this file's ways (section 13, step 1).

## 3. Which vehicles, and when
**[F]** Books today: handcart 30 kg and wagon 400 kg from year 1, bicycle from year 170 (1896), car 1,200 kg from year 198 (1924), truck from year 205 (1931): `docs/LIVING_WORLD.md:482–490`. Year n is 1726 + n. The garage
exists from year 198 (`trades.rs:53`, table at `:100`). **Cars from about 1900 therefore need lane 1.** A hand cart is already pulled through the streets (`Do::Haul`, `src/doings.rs:603`). The horse is there as an animal
with two recorded gaits, 13 m/s at most (`src/fauna.rs:3`, `:70`). All numbers below **[P]**.

| Vehicle | years | kg empty | long x wide | m/s, usual / most | what moves it | who has it |
|---|---|---|---|---|---|---|
| Handcart | 1727–1950 | 30 | 2.4 x 1.0 | 1.2 | a person | pedlars, builders, whoever moves house |
| Cart, 2 wheels | 1727–1935 | 250 | 4.6 x 1.6 | 1.7 / 3.6 | 1 horse | carters, farms, shops, brewery |
| Wagon, 4 wheels | 1727–1940 | 600 | 7.8 x 1.9 | 1.5 / 3.0 | 2 horses | carters, works, quarry |
| Carriage, cab | 1760–1920 | 450 | 5.8 x 1.7 | 3.6 / 5.5 | 1 or 2 horses | the rich; cabs wait at station and inn |
| Rider | 1727–1925 | 550 + 75 | 2.4 x 0.7 | 1.7 / 3.6 / 9 | the horse | farmers, doctor, the rich, messengers |
| Bicycle | 1896– | 15 | 1.8 x 0.6 | 4.5 / 8 | a person | clerks, students, later all |
| First car | 1901–1918 | 750 | 3.2 x 1.6 | 7 / 12 | 8 kW, 3 gears, brakes on the rear wheels only | the richest, the doctor |
| Early saloon | 1919–1948 | 1,000 | 3.9 x 1.6 | 11 / 22 | 22 kW, 3 gears | the well-off, cabs, firms |
| Lorry, delivery van | 1908– | 2,500 | 6.4 x 2.2 | 11 / 17–25 | 25–110 kW | Haulage, shops, works |
| Round car | 1949–1970 | 950 | 4.0 x 1.6 | 14 / 33 | 30 kW, 4 gears | families |
| Square car | 1971–1999 | 1,050 | 4.3 x 1.7 | 14 / 44 | 55 kW, 5 gears | families |
| Hatch, saloon, estate, offroad, van, taxi | 2000– | 1,150–1,900 | 4.0–5.4 x 1.8–2.0 | 14 / 42–55 | 70–120 kW | **[F]** shapes there: `B:src/kit.rs:49`, sizes `:153–195` |
| Police, ambulance, fire; bus; tram | 1910– | 1,500–12,000 | up to 11 x 2.5 | 14 | | hall, hospital, company (second round) |

The look does not jump: a kind is *sold* in its years and driven until it is worn out (cars 12 to 20 years, wagons 20 to 40), so in 1932 carts, first cars and saloons stand in one street. That comes by itself from "bought in year x".

## 4. To whom each belongs, and where everybody at the wheel is going
**[F]** Today no vehicle has an owner. The cars of PR #382 are thrown by dice into 80 % of the bays (`B:src/stands.rs:251–265`, `some_car` `:60`), and `docs/LIVES.md:55` only plans it.
**[P]** One record for each vehicle, 48 bytes; 18,000 of them are under 1 MB:

    pub struct Owned { pub id: u32, pub make: u8, pub made: i16, pub got: i32, pub who: Has, pub worth: f32, pub worn: f32, pub paint: u8, pub bay: Bay }
    pub enum Has { Person(u32), Firm(u32), Nobody }        // Nobody: given up, or the estate of somebody without an heir

- **Bought for a reason**: money for it (first car 4 years' wages, by 1925 one year's, from 1960 half a year's, a used one a fifth of that), and use for it (way to work over 350 m, a trade that carries, showing off). About
  14,000 in 2026 for 19,783 homes and 3,471 firms, on 18,108 bays at the kerb **[M]** and in car parks. A horse and cart in 1900 for each firm that carries, about 250 to 300 in all.
- **Inheritance, exactly as the user has it**: the heir gets everything, so also cart, horse, car, the bay in front of the house. Without an heir everything is lost: `who` becomes `Nobody`, the town sells it, somebody buys it.
  Whoever is born again can meet their own old car twenty-one years later, with its history (`got`, earlier owners in the book) and rust. The world remembers.
- **Who drives**: from the day plan of the person: `Trip { who, with: Option<u32>, vehicle, from: Spot, to: Spot, leaves: f64, for_what }`. A plan entry "8.2 h, works at firm 312" becomes: leaves 6.4 h, walks 60 m to the bay (0.3 h),
  drives 900 m (1.0 h), looks for a bay, walks 90 m (0.5 h). Firms make trips too: the baker's cart goes round 12 shops at 5 h, the carter has a load from the station to the works. Doctor, midwife and undertaker drive when somebody in the
  book is ill, gives birth or dies that day.
- **What nobody plans does not drive.** If streets look empty, more reasons are missing, not more cars.
- **Until lane 1 has the book** (`Owned`) and lane 4 the plan (`Trip`): `cars::stand_in(book, city)` works both out as a pure function of wealth, trade, way to work and `hash(who)`. Same types, so only the source changes
  later. **So the work on lane 5 can start tomorrow.**

## 5. The lanes as a net: `worldsim/src/lanes.rs` (new)
In worldsim, because lane 1 (jobs near home) and lane 4 (how long is the way?) need it too. A pure function of the `City`. (`people/roads.rs` and `city/net.rs` of lane 1 are something else: roads between villages, and the plan.)

    pub struct Net { pub lanes: Vec<Lane>, pub turns: Vec<Turn>, pub points: Vec<Pt>, pub bays: Vec<Bay>, pub zebras: Vec<Zebra>, out: Vec<Range<u32>> }
    pub struct Lane { street: u32, way: bool, nth: u8, long: f32, most: f32, pts: Range<u32>, left: u32, right: u32, turns: Range<u32>, lights: Option<(u32, u8)> }
    pub struct Turn { from: u32, to: u32, node: u32, long: f32, most: f32, pts: Range<u32>, crosses: Range<u32>, first: bool }   // first: the others give way to it
    pub fn of(c: &City) -> Net;   pub fn way(&self, from: Spot, to: Spot, by: By, busy: &Busy) -> Vec<u32>;   pub fn takes(&self, from: Spot, to: Spot, by: By) -> f32 /* seconds */

- **[F]** There to build on: `Street.lanes [along, against]`, right-hand traffic, `parks`, `half` (`worldsim/src/city.rs`); `laid.from/to/stop(end)`, `along()`, `place()`, `lane()` widths (3.15 m street, 3.2 m avenue),
  `light(k, phase, t)` and `phase()` marked "nobody drives yet" (`B:src/streets.rs:142–230`). The lights are a function of time alone: 25 s green, 3 amber, 2 all red, round of 60 s (`:216–226`). Far, near and both players see the same light.
- **[M] Findings in the plans that lane 1 should mend:** some places cannot be reached or left by car, because lanes are one-way: 31 of 943 streets of 4711 in 2026, **117 streets of 101** (whole avenues and a street of 340 m),
  32 of 202, 8 in 1800 and 1900. In the small town of 1800 a third of all ways go over one single street. `lanes::faults()` lists them; lane 1 calls it.
- Speeds **[P]**: motorway 28 m/s, avenue 14, street 11, lane 5.5, through a turn `sqrt(3 x radius)` (6 m: 4.2 m/s). Before 1920 at most 7.
- **Points** every 4 m at most: about 55,000 in 2026, under 1 MB. Turns are arcs from lane to lane, tried so that the longest vehicle allowed there keeps off the kerb (lorry: not into lanes).
- **Dead ends** (42 in 4711 in 2026 **[M]**): turn round at the end, or three times forth and back where the street is under 9 m wide.
- **Right of way without lights [P]**: the greater class first; of equal ones who comes from the right; on foot over a zebra before all. A reserved crossing: a vehicle asks for its `Turn` and gets it only if (a) the light or the right of way lets it,
  (b) no turn in `crosses` is taken or will be within 3 s, (c) **the lane behind has room for its whole length**, (d) nobody is on the zebra or steps onto it. (c) is a must here: a tenth of all streets is shorter than 30 m **[M]**.
- **Jams dissolve**: with (c) nobody blocks a crossing, but a ring of full lanes can still stand still. Who has waited 45 s asks for another way with full lanes counted as 60 s longer; after 90 s it takes any turn that has room. This is what made the difference in section 2 **[M]**.
  Above that a valve: with over 650 on the road (4711 in 2026; `lanes::bears(net)` gives the number for a city) whoever wants to set out leaves up to an hour later, or walks if it is near. They do in life, too.
- **Parking**: bays of 5.9 m, exactly where lane 2 paints them (`Bay { lane, s, taken }`, one function for both). A free one within 250 m of the door, else car park (`Build::CarPark`), else drive on. Pulling in takes 4 s, those behind wait.
  Horses before 1930: at the kerb, at the inn, at the firm's yard; a coachman stays on the box.

## 6. Traffic: `src/traffic.rs` (new)

    pub struct Traffic { net: Arc<Net>, all: Vec<Vehicle>, lanes: Vec<Queue>, hot: Vec<bool>, bodies: phys::World, news: Vec<Event>, clock: f64 }
    pub enum Moved { Parked(u32), Queue { lane: u32, enters: f64, leaves: f64 }, Near { lane: u32, s: f32, v: f32, side: f32, next: u32 }, Body(Box<drive::Rig>) }
    impl Traffic { pub fn begin(&mut self, at: f64); pub fn step(&mut self, dt: f32, eyes: &[Eye2]); pub fn shown(&self, eye: DVec3, far: f32) -> Vec<Shown>; pub fn recentre(&mut self, by: Vec2) }

| | Far: queue | Near: by eye | Body: weight |
|---|---|---|---|
| where | everywhere else | lanes within 450 m of a player | a player drives it, or it was hit |
| how | who enters a lane may leave it after `long / most`, at green, one every 2 s, if there is room behind | following rule in fixed steps of 0.1 s, drawn between two steps | section 7, 60 steps a second |
| how many | up to 650, tested with 1,000 | up to about 200 | 1 or 2, seldom 10 |
| when it is worked on | only when one leaves a lane: about 125 times a second for 1,000 vehicles | all, ten times a second | all, each step |

- **Why queues and not "place = function of the hour"** as folk have it (`Dweller::now`, `V:src/folk.rs:352`): with that two cars stand in each other, nobody waits and no jam is ever there. Queues cost next to nothing, and jams, delays and full
  crossings are the same as near. When a game is loaded or time was skipped, `begin(at)` plays the last 15 minutes of the real clock: about 110,000 events, 0.1 to 0.2 s on a thread **[E]**. So nothing of it has to be saved.
- **Following rule**: a = 1.6 (1 - (v/v0)^4 - (s*/gap)^2), s* = 2 + 1.3 v + v dv / 4, brakes at most 7 m/s2. Horses: 0.6 instead of 1.6, brakes 2. Everybody differs a little by their character in the book: gap 1.0 to 1.8 s, v0 x 0.9 to 1.15.
  The hot-tempered hoot, the old drive slowly, drunk people (from lane 4's needs) react 0.6 s later.
- **Lane change** on two lanes: by the next turn, in the first half of the street, with 8 m free behind, eased over 2.5 s. Overtaking carts on a [1,1] street only with 120 m free ahead (otherwise all of 1905 creeps behind one cart; some of that is right).

### The change nobody sees
- A **lane** is taken over, never a single vehicle. Queue to near: those that wait stand in slots of their length + 2 m from the stop line, those that move lie at `(now - enters) x most`, pushed back where two would touch. `v` is known, the order stays.
- That happens 450 m from the player: there a car is about 9 pixels long (1080 lines, 60 degrees of view). It goes back to a queue at 520 m, so nothing flickers. What is left of an error in place (at most 3 m) is worked off by driving up to 10 % faster or slower, never by a jump.
- Beyond 450 m, seen from a tower or from above, vehicles are drawn straight from the queue, with the same slots.
- Near to body: when a player gets in, when something touches it with over 1 m/s, when it has to swerve off its lane. Body to near: driver at the wheel, upright, slower than 8 m/s, within 1.2 m of a lane and 15 degrees: over 1 s its place is drawn from
  one to the other. Whoever is off the lane drives back to it as a body with the driver of section 7.
- **Who comes late comes late**: when the trip ends the plan of the person is told the hour, and the boss's anger is real.

### Two players, and time
- Two circles of 450 m in **one** traffic; what lies in both is worked out once. At opposite ends of the city there are two times 200 near vehicles, and the queues join them.
- **[F]** Each player has a physics world of their own (`V:src/npc.rs:69` `host`, `Real::new` in `src/stage.rs`). A crash of both would have no common world. **[P]** So the vehicles get a third one, `Traffic.bodies`, a `phys::World` that belongs
  to nobody: vehicles are bodies in it, people near them are upright cans that are moved along. In the players' worlds vehicles are moved boxes one can lean on, stand on and be pushed by. Both directions, no rebuilding in lane 3's files.
- **[F]** Places count from an origin that moves with the player from 4,000 m on (`V:src/main.rs:4276`, only when everybody is calm). `Net` counts from the middle of the city in f64; only `bodies` is shifted (`recentre`), and at 30 m/s too, without waiting for calm.
- **Speeds of the clock** (lane 4: pause and three): near vehicles take more steps of 0.1 s, up to 10 times the pace. Whoever drives themselves holds the clock at 1. When years pass (21 as a child), `Traffic` is dropped and begun anew from the new year's City.

## 7. Driving: `src/drive.rs` (new)
**[F]** Why not `DynamicRayCastVehicleController` (rapier3d 0.26.1, `src/control/ray_cast_vehicle_controller.rs`): one ray a wheel (:340); brakes are ignored while there is gas (:617–637); wheels only turn with the ground, so no spinning and no locking (:478);
no tyre curve (:646–674); up to its limit it takes about 20 % of any sideways speed away with each step, whatever the tyre (:809, :827); it wants a `QueryPipeline` which `src/phys.rs:714` does not keep.

    pub struct Make { kg, size, heart: Vec3, axles: [f32; 2], track, wheel: f32, spring, damp: [f32; 2], bar, lock: f32, pulls: Pulls, torque: &'static [(f32, f32)], gears: &'static [f32], last: f32, brakes: [f32; 2], tyre: Tyre, drag, seats: &'static [Seat], .. }
    pub struct Rig { make: u8, at: DVec3, turn: Quat, go: Vec3, spin: Vec3, wheels: [Wheel; 4], gear: u8, rpm: f32, steer: f32, hurt: Hurt }
    pub struct Asks { gas: f32, brake: f32, steer: f32, hand: bool, horn: bool }
    pub fn step(r: &mut Rig, a: &Asks, under: &dyn Fn(DVec2) -> Under) -> Push       // one 60th in four parts; Push: force and turning force for the body in Rapier

- **Wheels feel the ground at 9 points of their rim**, through `Town::floor` (`B:src/downtown.rs:108`, exact height of kerbs and crossings) and `world::terrain_h` outside. Kerb of 13 cm, quarter of a car **[M]**:

| m/s | one ray: push on the body, load on the tyre | 9 points of a round wheel |
|---|---|---|
| 1.5 | 4.1 g, 8.6 times | 1.5 g, 3.8 times |
| 5 | 4.1 g, 8.6 times | 2.5 g, 4.8 times |
| 14 | 4.1 g, 8.6 times | 3.8 g, 6.7 times, tyre and wheel are hurt |

- **Numbers of a family car [P], tried in a sketch [M]**: 1,200 kg, wheels 2.82 m apart, middle of weight 0.52 m high; springs 26,000 N/m (1.5 swings a second), dampers 1,700 in and 2,900 out, 10 cm of travel, then a hard stop. Tyre: most grip at 10 % slip or 8 degrees,
  72 % of it when sliding. Engine 158 Nm at 3,500 rpm, gears 3.6 / 2.1 / 1.4 / 1.03 / 0.82, last 3.9, shifts in 0.25 s. Result on dry asphalt: 0–50 in 7.3 s with spinning wheels, 0–100 in 14.5 s, most 150 km/h, 0.98 g in a corner; handbrake at 50 km/h: turned round in 3 s.

| Ground, `Under.what` | grip | stop from 50 km/h, wheels locked / braked well **[M]** | rolling, share of the weight |
|---|---|---|---|
| asphalt dry / wet | 1.0 / 0.72 | 13.3 / 10.4 m, 18.4 / 16.3 m | 0.012 |
| cobbles dry / wet | 0.75 / 0.5 | 17.6 / 15.7 m, 26.1 / 23.5 m | 0.03, and they shake |
| earth dry / mud | 0.6 / 0.38 | 21.9 / 19.5 m, 34.0 / 30.3 m | 0.05 / 0.10 |
| snow | 0.28 | 45.3 / 40.7 m | 0.03 |

- **Rain**: grip goes from dry to wet with `Weather.wet` (**[F]** `src/weather.rs:11`, `:37`: soaked in some 14 s, dry again after about 90 s). Below 2 °C wet stone is treated as 0.35.
- **Help, on by default [P]**: gas is held at the slip that pulls best (without it the wet start takes 14.5 s to 50 km/h **[M]**), brakes too, from 1985 as part of the car. Steering is limited to what the tyres can use: at 14 m/s 9.5 degrees, at 25 m/s 3.8, and above
  that only 0.7 g: in the sketch full left and right at 35 m/s with a limit of 0.9 g ends in a spin (86 degrees) **[M]**. A little steering against a slide by itself, 30 %.
- **First car**: same code, other row: narrow tyres 0.55, springs hard and hardly damped, brakes only behind: from 40 km/h it needs over 20 m. One learns to look ahead.
- **Horses pull, they do not obey at once**: `Pulls::Horses(n)`. Gaits stand, walk 1.7, trot 3.6, canter 7; asks change the gait in 1 to 2 s; a horse holds about 650 N for long. A cart with load, 700 kg: 206 N on stones, 343 on earth, 687 in mud **[M]**: in mud one horse
  tires and stops. The drawbar turns at most 45 degrees. Breath goes with the work, fear with shouts, blows and motor cars (in 1903 they shy, by 1915 hardly). Same wheels, same springs, no engine; a cart with two wheels rests on the horse with its shafts, as on a third wheel.
- **Damage**: from the jolt of a crash, above 3 m/s of change: four sides from 0 to 1. Front over 0.6: the radiator leaks and the engine stops after two minutes; a wheel over 0.7 pulls to its side; lamps go out one by one. Shown by up to 4 dents in the shader. The garage repairs for
  money and hours, before it the smith and the cart maker.
- **Camera and keys: lane 3 has begun them.** **[F]** `V:src/ride.rs` (new, not yet committed) has `Ride { which, asks: Wish, pressed, at, turn, vel, half }`, one in `Seat::ride` for each player; `Wish` has `wheel` and `gas` (stick and RT - LT). It says itself that `drive.rs` reads `asks`
  and `pressed` and writes `at`, `turn`, `vel`. The camera swings behind, sooner the faster one goes, stays where one looks for 1.4 s, and works from above too. **[P]** I build on that and ask lane 3 for four things more: 60 degrees of view, 72 at 30 m/s; a second view from the seat;
  back over the shoulder after 0.5 s in reverse; 1 m farther back in splitscreen. Behind horses it stands farther back by itself (`half`).

| | Keys | Controller |
|---|---|---|
| gas; brake, then reverse | W; S: full in 0.25 s | RT; LT |
| steer | A, D: full in 0.45 s, back in 0.3 s, slower with speed | left stick, middle soft (x^1.6) |
| handbrake | Space (`Press::Jump`) | A |
| get in, get out | E (as `Press::Use`, `V:src/main.rs:4842`) | X, a tap |
| horn or "Hoo!"; lamps | H; L | L3; cross up |
| change the view | C | R3 |

On the box: W faster by one gait, S slower, held: stop. Rumble through `Came.rumble` (**[F]** `V:src/seat.rs:90`): heavy motor for kerbs and crashes by their force, light one while a tyre slides and on cobbles.

## 8. Getting in and out, and what the people's agent is asked for
Movement of people belongs to the user's other agent (`docs/MODERN_CITY_PLAN.md`, section 6). I name what I need and change none of those files.

| Needed, in this order | Until then |
|---|---|
| 1. `Scene::aboard(Some(Seat))`: the person hangs on a moving place (turn in all three directions, each frame), their body leaves the physics world | `Settle` (**[F]** `src/settle.rs:10`), renewed each frame: hips on the seat, legs before it, turns only left and right |
| 2. hands to two points, feet to two (wheel, reins, bar, pedals) | hands lie on the thighs; in modern cars the glass is dark and shut, nobody sees it |
| 3. get in left or right in 1.4 s, climb onto a box 1.2 m high in 2 s, and back | walk to the door, 0.4 s door sound, then seated; out: beside the door, if `out()` finds room, else the other side |
| 4. ride: hips follow the horse at three gaits | riders only as others' traffic, seated by `Settle`; the player drives carts first |
| 5. pull somebody out, be thrown off, fall out of a rolling vehicle | the ragdoll begins where the seat was, with the speed of the vehicle (needs a start speed) |
| 6. be hit from any side at 3 to 20 m/s, roll over the bonnet, step back in fright | `world_shove` on the chest and `fell()` (**[F]** `V:src/npc.rs:974`) |
| 7. walk behind a cart with both hands on it; help somebody up; load a sack | the hand cart as `Haul` has it |

Every seat has a number: the partner beside the driver, passengers in a cab. Two players in one car: the second one is a passenger, may look about and get out.

## 9. Hundreds on the pavements: `src/walkers.rs`, `src/walkers.wgsl` (new)
**[F]** Today: at most 34 bodies (`V:src/folk.rs:27`) out of 100 (`V:src/npc.rs:17`), 6 in full and 6 in physics (`:18–19`), three meshes to 9, 22 and 46 m (`:27`), then live pictures to 165 m (`:28–30`), 128 slots of 128 pixels, 24 new ones a frame (`src/npc_imp.rs:14–18`).
Every mesh is its owner's alone, two draws each (`src/npc_lod.rs:14`). 30 people about cost about 5 ms of processor a frame on 16 threads, people in full 3 to 4 ms *each* on the card (`ENGINE.md:631`, `:465`). **So 300 more of the same is impossible; the far ones have to be something else.**
**[M]** Within 250 m of the densest crossing in 2026 there are 7.2 km of pavement; with 5,000 to 7,500 people on foot in the city that is about 260 to 320.

| Ring | Who | How many | How |
|---|---|---|---|
| A, to about 25 m | folk as now, with a name, talk, body, physics | 34 | unchanged, the nearest and those in a plan with the player |
| B, 15 to 60 m | walkers with their own body in the small meshes | up to 90 | `step_crowd_light` (**[F]** `V:src/creator.rs:1255`, about 0.005 ms), one shared step of thinking ten times a second |
| C, 60 to 250 m | walkers as pictures | up to 400 | 32 look-alikes x 8 directions x 6 phases of a step, made once for the year's clothes: 1,536 tiles of 64 x 128, about 100 MB with normals, 57 at 48 x 96. One draw for all |
| D, beyond | trips on foot in the book | thousands | nothing but `leaves` and the way: no steps, no cost |

- Everybody in C and D is a real person of the book on a way of their plan. Colour of coat and trousers, height and pace are their own; only the shape is borrowed. From C to B at 60 m they are 27 pixels tall; the two are mixed over 0.4 s, in the same step phase.
- **How they walk [P]**: each has a lane of their own on the pavement (1.5 to 3.8 m wide), keeps right of those that come towards them, looks 3 s ahead at the 6 nearest and turns or slows by the time that is left until they touch. Friends walk side by side. Never off the kerb but at a zebra, at a corner, or
  before 1900 wherever there is room. `towns::out` keeps ring B out of walls (`V:src/npc.rs:1237`).
- **Crossing**: with lights at green and 8 s left; at a zebra when the next car can still stop at 3 m/s2; elsewhere only with a gap of 8 s. Then they are an obstacle on the lanes they cross, for near vehicles and for queues (the lane is closed for 6 s).
- They stand at stops, look into shop windows, wait for the light in two rows, run when it rains and have umbrellas (after 1800, clothes: other agent).
- Under 18 nobody has a body (rule of the project): children do not appear in the street, so none is run over.

## 10. Being run into, and what follows from it
- **Force**: a person of 75 kg gets nearly the speed of the vehicle. 0.12 s of `world_shove` on chest or legs: at 3 m/s 1,900 N (one stumbles; from 1,200 N on they fall, `docs/RAGDOLL_PLAN.md`), at 8 m/s 5,000 N, at 14 m/s 8,700 N.
- **Harm**, of the 1 anybody can bear (**[F]** `beaten`, `V:src/folk.rs:1589`): (v / 14)^2 x 0.7 to 1.4, half as much again over 70 years: at 3 m/s 0.05, at 30 km/h 0.35, at 50 km/h 1.0. A cart at a trot 0.07, its wheels 0.4 more. The player bears the same.
- **Death goes into the book**, as now: `today::fell(who, By::Stranger, hour)` (**[F]** `V:src/folk.rs:1633`), but `By::Stranger` is the only cause lane 1 has left (`L1:worldsim/src/people/fallen.rs:19`). It needs `By::Road`. Family, firm and inheritance then follow by themselves.
- **Only causes, no script.** `Traffic.news` gives out `Event { hour, at, what: Ran | Crashed | Took | Left | Hurt, by, to, vehicle, seen: Vec<u32> }`. What others make of it:

| What happened | What follows, and from what |
|---|---|
| somebody run over, seen by people within 26 m (`WITNESS`, `V:src/folk.rs:1639`) | they remember driver and vehicle; who stops and helps is remembered differently from who drives on |
| hurt | days at home, no wage, a doctor's bill, perhaps a claim for money; before 1821 (year 95) there is no hospital (**[F]** `trades.rs`, table) |
| vehicle taken | the owner misses it at the hour of the next trip, not before; tells the constable; whoever sees it later knows it by its paint |
| sold on | a price by worth and risk; the buyer now has a car that somebody looks for |
| car broken | not to work, or on foot and late; garage bill; the firm's load was in it |
| the driver was the player and dies | the heir gets the wreck, the debt and the enemies. Without an heir everything is lost and life begins again as a child |

- Ways to get rich that this lane brings: carter, cab, coachman, taxi, haulage with several vehicles (legal); stealing, smuggling a load past the toll, racing for money, insurance after a "crash" (illegal). Prices and police are lanes 4, 6 and 7.
- People in the traffic brake and swerve for people: at 50 km/h they need about 21 m on dry ground, half a second of fright included. Nobody drives into somebody on purpose unless they have a reason in the book.

## 11. The picture: `src/cars.rs`, `src/cars.wgsl` (new)
- **[F]** Today a car is one stiff piece: wheels are part of it (`B:src/kit.rs:332`), glass is dark, three shapes by distance. It stands in the list that never changes (`Stands::all`), in a buffer that is written once (`B:src/downtown.rs`).
- **[P]** A `Form` for each make: body without wheels, one wheel, seats; three shapes: 8,000 / 2,000 / 150 triangles, wheels 500 / 120 / none. Old ones by the same `Soup` tools of kit.rs: boxes, turned spokes, a hood of cloth. Horse from `library/animals` as fauna.rs has it, else a simple one by code.
- One buffer of `Shown` a frame (64 bytes: place, turn, make and shape, paint, dirt, lamps, 4 dents; 32 more for the place a frame ago), 1,200 at most: 115 KB. Drawn instanced: about 30 draws a view, the same in the shadow passes. **The place a frame ago is needed** or FSR smears every moving car (people: `src/trail.rs:1`).
- Parked ones go the same way, so `Stands` no longer makes any (three lines in lane 2's file, asked for below). Those nobody has touched for a while cost only the culling.
- **Lamps**: head and tail lamps, brake, blinking before a turn, drawn as bright faces and a pool of light painted on the road by the shader; real light only for the two of the player's car and the four nearest. Oil lamps on carriages, none on carts: at night one hears them first.
- Ray tracing: the city is not in it yet (`towns::rayed`), so cars begin without. Later two boxes for each of the 24 nearest in `CASTERS` (4,096 places, `V:src/rays.rs:23`).
- **Sound**: engine from `rpm` and gas (three saw waves and noise), tyres from slip, wheels on stones, hoofs by gait, horn. In `src/sound.rs` one new list in `Now` (`V:src/sound.rs:666`): the 8 nearest.

## 12. What it costs, against 16.6 ms on the RX 7700S (all **[E]**; the user's PC has the last word)

| Processor, a frame | on its thread | how |
|---|---|---|
| 1,000 far vehicles | < 0.01 ms | 2 events of about 2 µs |
| new ways, 3 a second | < 0.01 ms | 0.05–0.1 ms each on a worker, 640 crossings |
| 200 near vehicles (400 with two players far apart) | 0.1 (0.2) ms | ten times a second, 3 µs each |
| a player's car | 0.05 + 0.1 ms | 4 x 9 points x 4 parts at 0.3 µs; Rapier with up to 20 bodies |
| 1,200 vehicles put into the buffer, a view | 0.1 ms | |
| 500 walkers thinking | 0.4 ms, 0.05 on 8 threads | ten times a second, 5 µs |
| 90 walkers of ring B taking steps | 0.5 ms, 0.1 on 8 threads | 5 µs each **[F]** |
| **together** | **about 1.5 ms of work, under 0.6 ms on the main thread** | runs beside the drawing, which takes the last finished step |

| Card, a frame, one view | ms | memory |
|---|---|---|
| vehicles: 20 near, 60 middle, 300 far, about 0.35 million triangles | 0.6 | 10 MB |
| their shadows, two times as many | 0.4 | |
| ring C, one draw | 0.2 | 57–100 MB |
| ring B, 90 meshes of 3,200, 180 draws | 1.0 | 40 MB |
| **together** | **about 2.2; two views about 3.5** | **under 160 MB** |

For comparison **[F]**: 17 people cost 5.9 ms, grass 9.2, close shadows 7.2 in a frame of 44 ms (`ENGINE.md:688`). Lane 5 may take 2.5 ms of the card and no more; first to go are cars' shadows beyond 130 m, then ring B down to 50.
**The target "30 people drawn in full" cannot mean the fullest kind** (3 to 4 ms each); it has to mean the 9,000-triangle mesh.

## 13. Order of building, and what proves each step without a graphics card
Each step is a pull request that leaves the game working. Tests use `City::sample()` and, if the file is there, the real plans.

| # | What | New lines | Proof (`cargo test`) |
|---|---|---|---|
| 1 | `worldsim/src/lanes.rs`: net, ways, `takes`, `faults` | 450 | five real plans: every lane has points without a gap over 1 cm, every turn stays on the road; unreachable streets are listed; 1,000 ways like those of a plain search; the net of 2026 in under 100 ms |
| 2 | `traffic.rs`: queues, stand-in owners and trips | 400 | 24 hours of 4711 in 1900 and 2026: all trips end, same seed gives the same places; **a rush of 300 an hour for 5 hours has at most 700 on the road and fewer than 200 nine hours later** (the sketch: 623 and 138), nobody stands over 5 minutes; the day in under 2 s |
| 3 | near driving, lights, right of way, change far/near | 450 | **150 vehicles for one hour in a real plan: no two boxes ever overlap, no red light run, no jam that stays**; a player's circle carried through the city at 14 m/s: no vehicle jumps over 0.5 m within 450 m, none appears or is lost |
| 4 | `cars.rs/.wgsl`: cart, wagon, carriage, first car; the six modern ones; parked ones owned | 700 | models closed and of the right size, wheels on the ground; both shader programs valid (`shader_check.rs`); vehicles in bays = vehicles in the book; two pictures on the software renderer, **without people** |
| 5 | `drive.rs`: wheels, engine, gears, ground | 450 | the numbers of section 7 within 15 %: 0–100, stop on seven grounds, 0.9 to 1.0 g, kerb at 1.5 / 5 / 14 m/s, wall at 8 m/s: no part goes through; 60 s at rest: creeps under 1 cm; 30 and 144 pictures a second give the same way within 2 % |
| 6 | horses: gaits, pull, breath, fear | 250 | load and ground give the speeds of section 7; in mud it stops; never faster than its gait |
| 7 | the player drives cart and car: getting in and out, keys, pad, camera, rumble, clock at 1 | 350 | a script walks to its cart, drives 600 m by lanes, parks, gets out beside it; the same with two players at once, 2 km apart, and one crash of the two |
| 8 | `walkers.rs/.wgsl`: rings B, C, D, crossing | 600 | **300 people for 10 minutes: nobody in a wall, in a car or on the road outside a crossing, overlaps under 2 % of the time**; nobody steps before a car that cannot stop; the number in all rings stays the same when the player moves |
| 9 | being hit, damage, events, `By::Road`, theft | 350 | speed gives harm as in section 10; a death reaches the heir in the book; a stolen cart is missed at the hour of the next trip |
| 10 | lorry, early / round / square car, bicycles, police and ambulance, then buses and trams | 600 | in every year from 1727 to 2026 each vehicle on the road is one that was sold by then |

Steps 1 to 3 need nothing but `city.rs`, 4 to 6 also PR #382, 7 lane 3's `ride.rs`. **Worth showing: after step 4 a street of 1900 with carts, carriages and lit lanterns; after step 7 one drives.** Time is measured on the user's PC after 4, after 7 with two players and after 8, by one line that runs with and without lane 5.

Lines in files of others, as few as possible: `main.rs` (5 `mod` lines, `traffic.step` and `draw`, about 25), `seat.rs` and `ride.rs` (lane 3 has the hook already), `stands.rs` (no cars, bay function shared, 10), `shader_check.rs` (2),
`today.rs` (pass `By`, 5), `sound.rs` (the list, 15), `saves.rs` (what the player owns and where it stands; deeds do the rest, 10), `trail.rs` (nothing: cars write their own).

## 14. Needed from the others, and what is weak
**Lane 1**: cars from year 175 (1901), garage from 1905 and carts' decline fitted to it; the `Owned` book with buying, wear and heirs; `By::Road`; jobs within 350 m for those who walk; every street reachable by car both ways; `parks` in 1900 for waiting carts; stations and firms' yards as places to load.
**Lane 2**: cars out of `Stands::all`; `TOWN` exchangeable when a year passes (**[F]** `B:src/downtown.rs:26` is a `OnceLock`); surface of the road by year readable at a place (`Under.what`); the motorway's middle strip (lanes come out 5.5 m wide now).
**Lane 3**: `ride.rs` finished and merged before step 7, with the four things of section 7; real lamps for six cars. **Lane 4**: `way()` through `lanes::takes`; trips with the hour of leaving; being late. **Movement agent**: section 8.
**The other designs in this folder**: whether the life begins in 1800, 1850 or 1890 (`line_a.md`, `line_b.md`) changes nothing in steps 1 to 9, they need the old vehicles anyway. `wealth.md` counts on stolen cars, smuggling by cart, number plates and police cars: events, `Owned` and step 10 deliver those.
Weak: (1) all times are estimates. (2) The clock makes ways long; if people live far from work the plan of the day breaks, not the traffic. (3) Two agents change `downtown.rs` and `main.rs` at the same time. (4) Old vehicles by code look poor if the forms are not good; a horse without the library is worse.
(5) The shaded pool of a lamp on the road is not real light. (6) The seat until the movement agent delivers does not lean with the car. (7) The jam rules hold in a sketch without turning conflicts and people crossing; the real thing will bear somewhat less. If step 3 fails, fewer drives are the way out, not cars that vanish.

## 15. What only the user can decide **[U]**

| Question | I recommend | Other ways |
|---|---|---|
| A day lasts one hour. So 400 m on foot are two hours of the game, a drive across the city two as well. Keep it? | keep; people live near their work, and a horse, bicycle or car wins hours | a day of two hours (all ways cost half); or ways out of sight are shortened (then neighbours come late only when you are near) |
| How should driving feel? | close to real, but it forgives: help on, can be switched off; old cars brake badly | easy and quick; or hard and real without help |
| What does one see when somebody is run over? | the real fall, wounds that keep them in bed, grief and police; no blood | blood too; or people always jump aside in time |
| Trams and buses? | after cars and pavements are good (step 10); until then few drive and most walk | horse tram and tram first, since most of the city of 1900 would ride them |

Settled by the user's words and not asked again: it begins in the old days; vehicles can be earned, bought and stolen; the heir gets them all; without an heir all is lost, and 21 years later the city still knows whose cart it was.
