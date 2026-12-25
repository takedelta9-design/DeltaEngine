# Vehicles to drive, traffic, people on the pavements

Made from `traffic.md`, fitted to what the builders have written since. Where the two differ, this one counts; its numbers and tables still stand unless something else is said here. Sister: `FAMILY_LINE.md`.
**[F]** read in the code on 2026-12-25, about 05:25 UTC, much of it not committed yet. **[M]** worked out from the finished plans of the city maker (`city.bin`), not the game. **[E]** an estimate nobody
has measured.
**[D]** decided here, the user can overturn it. I compiled nothing; whether the code named here builds and passes its tests is for its builder to say.

## 1. In short
1. **One vehicle, three ways to be moved.** Far away it is an entry in the queue of its lane. Near a player it drives by eye. In a player's hands, or when it is hit, it has weight, springs and tyres. It
   stays the same vehicle with the same owner.
2. Most of the single parts are written: the net of lanes, queues, near driving, the day's errands, 24 kinds of vehicle, driving, horses, the camera. **What is missing is the joints between them**, and
   that is what this document settles.
3. The most urgent one: **three lanes each fill the parking places by their own dice** (section 4, J1). One source has to stay: the traffic.
4. A day lasts an hour, people walk at their real pace. So 400 m on foot cost two hours of the game. Work has to be near home, or the day breaks, not the traffic (section 3).
5. The smallest thing to test: 24 hours of traffic in the cities of 1900 and 2026, without the engine. The smallest thing to play: one gets onto a cart in front of one's own door in 1890 and drives it
   through a street where others drive.

## 2. What is there
| part | file | state **[F]** |
|---|---|---|
| Lanes, turns, places at the kerb, ways for feet, who has the say at a crossing, the quickest way | `worldsim/src/lanes.rs` | committed (11510b1), 5 tests |
| Queues far away, near driving, the errands of a day | `src/traffic.rs`, `src/traffic/{near,day}.rs` | 1,900 lines, not committed; `tests.rs` is empty |
| 24 kinds with years, sizes, paint; `Shown`, `Hit`, `Hurt` | `src/cars.rs` | committed (d8c49db) |
| Driving: wheels, tyres, engine, damage, running into things | `src/drive.rs` (`Rig`) | 912 lines, 7 tests, not committed |
| Horses: gaits, breath, fear, bolting | `src/horses.rs` (`Team`) | 358 lines, 4 tests, not committed |
| Shapes and drawing | `src/{carform,carold,carmesh,cardraw}.rs`, `cars.wgsl` | being written |
| The list of all vehicles that stand or move, for feet, cameras and drawing | `src/fleet.rs` (`Fleet`) | new, being written |
| Where a player sits: camera, view from the seat, looking back, split screen | `src/ride.rs` (`Seat::ride`) | on `city-views-3`; all four wishes of `traffic.md` are met there |
| Crowds on the pavements | `src/walkers.rs/.wgsl` | nothing yet |

## 3. The clock, and what follows
An hour is 150 real seconds, people walk 1.3 m/s, for everybody and always, seen or not. No faster running out of sight: whoever had walked past a player would then come late because of it.

| way | metres in an hour of the game | 400 m | 1,720 m |
|---|---|---|---|
| on foot | 195 | 2.1 h | 8.8 h |
| cart at a walk / horse at a trot | 255 / 540 | 1.6 / 0.7 h | 6.7 / 3.2 h |
| bicycle | 675 | 0.6 h | 2.5 h |
| car, with lights and corners | 885 | 0.5 h | 1.9 h |

**How near work could be [M].** Counted for this document out of the finished plans, from every seventh home, straight ahead (205 m straight are about 250 m of way):

| city | businesses within 205 m: middle home / one home in ten has fewer than | homes with none | a home and a business picked at random |
|---|---|---|---|
| 4711 in 1900 | 190 / 91 | 0.5 % | 375 m apart |
| 4711 in 2026 | 122 / 42 | 0.5 % | 1,150 m |
| 101 and 202 in 2026 | 110 / 37 and 47 | 0.6 % and less | 1,330 and 1,480 m |
| a young city of 1820 | 45 / 0 | 13 % | 450 m |

So nearly everybody *can* work within an hour's walk, in every century. But the books give out work within 3,600 to 11,000 m (`reach()`, `work.rs:180` **[F]**), without looking where in the city home and
work lie. That has to change (section 6, step 5).

**What the streets bear [M]** (sketch in `traffic.md`, section 2): the plan of 2026 clears about 300 drives begun an hour for 5 hours (623 on the road at the most); at 450 it clears very slowly, at 600 not
before night. Aim: 500 to 650 moving vehicles at the rush of 2026, 200 to 300 by day, 50 at night;
100 to 200 by day in 1900. If streets look empty, more reasons are missing, not more cars.

**Four speeds of time** (`FAMILY_LINE.md`, section 6). *Living* and *Quick* (3 or 10 times): `Traffic::step` takes more steps of 0.1 s; whoever is at the wheel holds the clock at 1. *Passing* and *Years*:
no traffic at all; at the stop a new one is made from that day's city with `Traffic::new(.., day, hour)`.
That works out the day so far: on a thread, while the sentence of the stop is read. Aim under 2 s **[E]**.

## 4. Joints: what must fit, and who changes what
| | what is wrong **[F]** | what it has to be |
|---|---|---|
| J1 | **Parked vehicles exist three times:** `Folk::owned` + `Stand` (traffic), `fleet::parked()` (cars, dice by street), `standing_cars()` (buildings, `stands.rs`, dice, from 1965 on) | the traffic says what stands where; `Fleet` holds and draws it. `standing_cars` goes. `parked()` stays only for tests and single pictures without a traffic. `Shown.id` = `Owned.id` everywhere |
| J2 | **Places at the kerb exist three times** too: `Net::bays`, `stands::bays`, the loop in `fleet::parked()`, each with its own spacing and margins | `Net::bays` is the only list for the kerb, `Net` gets `yards: Vec<Bay>` for painted places on yards. Buildings paint what the net says. Test: no painted place without a bay and the other way round |
| J3 | `HOUR` and the walking pace stand in `folk.rs`, `traffic.rs`, `day.rs`, and `way()` in `household/mod.rs` reckons with 78 m a **minute of the game**, where one sees 3.25 m | `lanes.rs`: `pub const HOUR: f32 = 150.0; pub const FOOT: f32 = 1.3;`, read by all. `household::way` asks `Net::walk_way` or takes `metres / 195` hours |
| J4 | The souls of the traffic are made up: `Soul.who = home * 4 + k` is nobody in the books | step 5: `Folk::of_books`. Until then nothing that names a person may come out of `News` |
| J5 | A vehicle that somebody else drives cannot be taken out of the traffic, and nothing can be put back in | `Traffic::takes` and `Traffic::gives` (below) |
| J6 | `Thing` (what lies in the way) has no speed, so others brake for a player's moving vehicle as if it stood | `Thing { .., go: Vec2 }`, told anew before each step, as `Body` is |
| J7 | `downtown::TOWN` can be set only once (`OnceLock`), `Traffic` and `Fleet` hang on that city | buildings make it exchangeable; when it changes, `Fleet` is emptied and `Traffic` made anew |
| J8 | Who owns the player's cart? `Owned` knows it for the traffic, `lineage::Thing` for the family | the family's books. `Folk` gets the vehicles of played people from there and does not deal them any |

**The calls between the lanes**
```rust
// traffic.rs (traffic lane)
pub fn step(&mut self, dt: f64, eyes: &[Vec2]);                          // there. Before it: `things` and `bodies` are told anew
pub fn shown(&self, eye: Vec2, far: f32, o: &mut Vec<Shown>);            // + near ones by `poses`, far ones out of the queue, standing ones once
pub fn takes(&mut self, car: u32) -> Option<Shown>;                      // + out of the traffic: its place is free, its errand is off, whoever waits behind goes on
pub fn gives(&mut self, car: u32, s: &Shown) -> bool;                    // + back: into its lane if it stands within 1.2 m and 15 degrees of it, slower than 8 m/s; else it stands there as a thing
pub enum News { Horn, There, + Hit { car: u32, by: Has, what: Struck, speed: f32, at: Vec2 }, + Missing { car: u32, who: Has } }   // Missing: its next errand begins and it is not there
// fleet.rs (cars lane): the one place that is asked what vehicle is in the way: feet, cameras, other vehicles
pub fn near(&self, p: Vec2, r: f32) -> impl Iterator<Item = &Shown>;     // there; out, top and hit too
// steer.rs (new, cars lane): whoever a player drives, for each of the two
pub enum Drive { Engine(Rig), Horses(Team) }
pub struct AtWheel { pub car: u32, pub drive: Drive, pub seat: u8 }
pub fn step(me: &mut Seat, w: &mut Option<AtWheel>, t: &mut Traffic, dt: f32);   // reads ride.asks and pressed, moves it, writes at, turn, vel
```
**Order in a picture:** views calls `steer::step` for each player, then writes their vehicles into `traffic.things` and people on the road into `traffic.bodies`, then `traffic.step`, then `shown` into
`Fleet.moving`, then draws. `traffic.step` may run beside the drawing, which then takes the last finished step.

**Places.** All of it counts in metres from the middle of the city (x east, z south). `downtown` turns that into places near the player and back (`mine`). Nobody else does.

**Running into one another.** `Rig::meet` (against what stands), `Rig::crash` (two that are free) and `Team::meet` are written **[F]**. So no third physics world for vehicles, as `traffic.md` wanted. A
vehicle of the traffic that is hit at over 1 m/s is taken out (`takes`), becomes a `Rig` with `Rig::from`, and is moved by the cars lane until it rests.
Then `gives`. In the players' own physics vehicles are boxes that are moved, through `Fleet::out`, `top` and `hit`.

## 5. Vehicles and the family line
- **Which one it is:** `lineage::Thing.what` is one number: the kind (`Make as u8`, 8 bits, 0 to 63 are vehicles, the rest is for clocks and pictures), the year it was made less 1700 (10 bits), the paint
  (5 bits), a running number (9 bits), so that no two are the same. `worldsim` does not know what a `Make` is and need not. Pack and unpack in `cars.rs`, with a test.
- **Bought**: act `Gets { what, worth, price, of }`, from a business (carter, cart maker, garage) or a person. A first car costs about 4 years' pay, by 1925 one, from 1960 half a year's; a used one a
  fifth; a horse and cart 0.15 to 0.3 **[E]**. **Inherited** with everything else, by itself. **Without an heir** it goes to the town, which sells it: it is on the road again with
  another owner, and whoever is born again can meet it.
- **Taken**: act `Steals { way, what, worth, of, left }` (`FAMILY_LINE.md`, step 6). The owner notices at the hour of the next errand (`News::Missing`), not before, and goes to the police. The paint and
  the plate are what others know it by. Sold on: 25 to 40 % of its worth, to somebody who asks no questions.
- **Run over**: harm = (speed / 14)^2 x 0.7 to 1.4 of what a person can bear, half as much again over 70 years: at 3 m/s 0.05, at 30 km/h 0.35, at 50 km/h 1.0. A cart at a trot 0.07, its wheels 0.4 more.
  The same for the player. Dead: `Kills(who, How::Road, left)` if a player drove, `Fall` with `By::Road` if somebody else did, `Dies(How::Road)` if it was the player.
  Then family, firm, heir, police follow by themselves. Seen by whoever stands within 26 m with the eyes on it (`WITNESS`, `folk.rs` **[F]**).
- **Late**: `News::There { late }` in the player's sight tells the boss. The year itself is not changed by single minutes; three late days in a month are one mark on that person.
- **Everybody else's vehicles** are not in the books. They follow from who somebody is, how rich, and the year (`cars::some(year, use, key)`), always the same for the same person and year. That is enough
  until the ledger sells vehicles, and it costs nothing in 300 years of history.
- Cars from 1899 on (`cars.rs` **[F]**), but the first garage opens in 1924 (`trades.rs:136` **[F]**). Until 1924 the smith and the engine works mend them. Maker brings the garage to about 1905.

## 6. Steps
Logic without the engine is tested in the small crates that exist (`work-traffic/shop`, `work-cars/rules`). Nobody opens a picture with people in it; plans from above with vehicles as rectangles and people
as dots are fine.

**Step 1. A day of traffic that holds. The smallest thing to test** (traffic, now)
- Files: `src/traffic/tests.rs`, `lanes.rs`; J3.
- Tests, on the real plans of 1800, 1900 and 2026 (`work-traffic/cities`), with `stand_in`:
  - 24 hours: every errand ends; the same seed gives the same places at the end; nobody waits longer than 5 minutes; the day takes under 2 s.
  - Rush: 300 begun an hour for 5 hours, never over 700 on the road, under 200 nine hours later.
  - Near: 150 vehicles for one hour round a player: no two boxes ever overlap, nobody goes over red, no jam that stays.
  - A player's circle is carried through the city at 14 m/s: no vehicle within 450 m jumps farther than half a metre in a step, none appears or is lost.
- Done when: these pass, and a film from above of one crossing in 1900 and one in 2026 looks right to somebody who knows streets. If the rush does not clear, fewer drives are the way out, never cars that vanish.

**Step 2. Streets with vehicles in the game** (cars for drawing and `Fleet`, traffic for `shown`, buildings for the bays)
- J1, J2, J5, J6, J7. `standing_cars` goes out of `stands.rs`; `main.rs` gets about 25 lines, written by views from a list the cars lane gives them.
- Every moving vehicle also writes its place a picture ago, or the upscaler smears it.
- Tests: shapes closed, of the right size, wheels on the ground; shaders valid (`shader_check.rs`); standing vehicles in the picture = those in the traffic; no kind on the road before it was sold; bays
  painted = bays used.
- Done when: two pictures without people on the software renderer, a street of 1890 with carts and carriages and one of 2026, both with moving and standing vehicles, and one line that measures the cost
  with and without.

**Step 3. One drives. The smallest thing to play** (cars: `steer.rs`)
- The cart in front of the door first, then a car. E gets on and off; W, S, A, D, Space, H, L, C and the controller as in `traffic.md`, section 7. On the box W and S change the gait. Rumble through `Came.rumble`.
- Getting on: walk to the door or the wheel, 0.4 s, then seated by `Settle`, renewed each picture. Getting off beside the vehicle, where `Fleet::out` and `Town::out` find room, else on the other side. The
  people's agent brings the real movement later; nothing here waits for it.
- Two players: each their own vehicle; or both in one, the second as a passenger who may look round and get off.
- Tests, without a card: a script goes to its cart, drives 600 m by lanes, parks, gets off beside it; the same way within 2 % at 30 and at 144 pictures a second; the braking ways and times to 100 km/h of
  `traffic.md`, section 7, within 15 %; one minute at rest creeps under 1 cm.
- Done when: a new player drives a cart round the block within a minute of getting on, and a car of 1905 needs more than 20 m to stop from 40 km/h and one feels it.

**Step 4. The player's vehicle and the others** (cars and traffic together)
- `takes`, `gives`, crashes, `Hit`. Others brake for the player, pass a cart that stands, hoot by temper, and go round what blocks the lane after a while.
- Tests: a player drives against the traffic for ten minutes: nothing overlaps after a step is done; a vehicle that was hit and can still drive is back in the traffic within two minutes; one left in the
  middle of the road is passed and closes no street for good; the two players run into each other once.
- Done when: one can park across a lane at the rush, and the street sorts itself out.

**Step 5. The ones at the wheel are the ones who live there** (traffic: `Folk::of_books`; wealth and maker: work near home)
```rust
pub fn of_books(b: &Book, c: &City, year: i16, mine: &[(u32 /*who*/, u32 /*Thing.what*/)]) -> Folk;   // people of 18 and more, home by Unit.home, work by Book::works_at and Unit.firm, hours by trade as folk.rs has them
```
- Work near home: when a job is given out in the city, the choice weighs how far it is: full weight under 250 m, half at 400, a tenth at 900 m; for whoever has a horse, bicycle or car three times as far.
  If home and firm have no place in the city yet when jobs are given out, the city maker puts the homes of a firm's people near it instead, when flats are dealt out. **Maker and wealth settle which of the
  two; it is one of them, not both.**
- Whoever would still need more than two hours looks for work nearer, moves, or gets a bicycle or a horse. Until that works: they are at home and at work but not seen on the way, and the report counts them (`far`).
- At midnight `Folk` is worked out again if somebody moved, died or changed work; whoever is on the way finishes the way first.
- Tests: in 1890, 1950 and 2026 at least 90 % of those who work in the city need under two hours; the middle one on foot under 350 m; the baker's cart belongs to a baker of the books; follow any driver
  home and there is a home with their name.
- Done when: `far` is under 10 % and streets are not emptier than in step 2.

**Step 6. Hundreds on the pavements** (traffic: `walkers.rs/.wgsl`)

| ring | how many | how |
|---|---|---|
| A, to about 25 m | 34 | the people as now, with name, talk, body |
| B, 15 to 60 m | up to 90 | own body in the small meshes, `step_crowd_light` |
| C, 60 to 250 m | up to 400 | pictures: 32 look-alikes x 8 directions x 6 phases of a step; one draw for all |
| D, beyond | thousands | only the errand: where from, where to, when |

- Everybody in every ring is a soul of `Folk` on an errand. Colours, height and pace are their own. They keep right, look 3 s ahead at the six nearest, cross at green or where the next car can still stop,
  before 1900 wherever there is room.
- Nobody under 18 is in the street (rule of the project), so none is ever run over.
- Tests: 300 people for 10 minutes: nobody in a wall, a vehicle or on the road outside a crossing, overlaps under 2 % of the time; nobody steps before a car that cannot stop; the number in all rings stays
  the same when the player moves.
- Done when: a square of 1900 and a shopping street of 2026 are full, and the card pays under 1.3 ms for rings B and C **[E]**.

**Step 7. Being run into** (traffic and cars; line for `How::Road` and `By::Road`)
- Whoever is in the way of a player's vehicle and nearer than 25 m is in ring B or A before anything can happen. Hit: `world_shove` on chest and legs for 0.12 s (3 m/s 1,900 N, 14 m/s 8,700 N), then
  `beaten` with the harm of section 5. No blood **[D]**.
- What follows comes from what is there: help, police, a bill, work missed, grief. Whoever drives on is remembered differently from who stops.
- Tests: speed gives harm as in section 5; a dead one is dead in the books the next morning and their heir has what they had; the player who dies at the wheel goes on as the heir.

**Step 8. Taking a vehicle that is not one's own** (line: act `Steals`; wealth: case, police, receiver; traffic: `Missing`)
- Horses at the kerb can be led off, a cart with a coachman on the box not. Old cars start with a crank and no key; from about 1950 a lock takes time, from 1998 most cannot be taken without the key
  **[D]**. The game never shows how.
- Tests: a stolen cart is missed at the hour of its next errand; the owner has less by exactly its worth; found again it goes back; the heir of a thief who was never found keeps it.

**Step 9. More kinds and services** (cars and traffic): bicycles for the player, police and ambulance on their way to somebody, cabs one can call; then horse tram, tram and bus with stops. Until then few
drive and most walk, and that is right for 1890.

Steps 1 to 4 need nothing from the family line. 5 needs a `Book` of any year. 7 and 8 need step 6 of `FAMILY_LINE.md`.

## 7. What it may cost **[E]**
Nothing has been measured on the user's card. The budget: **2.5 ms of the card, 0.6 ms of the main thread**, for vehicles and pavements together, at 1080 lines and one view.

| | the card, ms | main thread, ms |
|---|---|---|
| vehicles: 20 near, 60 middle, 300 far; and their shadows | 1.0 | 0.1 |
| ring B (90 bodies), ring C (one draw) | 1.2 | 0.1 |
| 200 vehicles near a player, ten times a second; queues | - | 0.1 to 0.2 |
| what a player drives | - | 0.05 to 0.15 |

First to go: shadows of vehicles beyond 130 m, then ring B down to 50. Memory under 160 MB. Two views cost about 3.5 ms on the card. `speed.bat` measures it on the user's PC after steps 2, 4 and 6, with and without.

## 8. What is needed from whom
| lane | what |
|---|---|
| buildings | J1 and J2: no cars in `stands.rs`, bays from the net; J7: a city that can be exchanged; `Under.what`: which surface lies at a place, by year (`drive::Road`: asphalt, slabs, setts, earth, gravel, grass, mud, snow) |
| maker | streets that vehicles cannot reach or leave: `Net::faults` lists them. In the plans of 2026 they were 31 of 943 in land 4711, **117 in 101**, 32 in 202 **[M, traffic.md]**. Waiting places for carts in 1890. Garage from about 1905. Work near home, with wealth |
| wealth | work near home in `work.rs`; prices of vehicles go through the ledger; case and receiver for stolen ones |
| line | `Steals`, `How::Road`, `By::Road`, `Thing.what` as in section 5; the vehicles of played people for `Folk` |
| views | `ride.rs` merged before step 3; the lines in `main.rs`; lamps of six vehicles as real light |
| life | `way()` through J3; errands with the hour of leaving, when it can give them, as `day::Trip` |
| the user's people agent, in this order; nothing waits for it | a person fixed to a moving seat; hands and feet on wheel, reins, pedals; getting in and up; riding; being pulled out or thrown off; being hit from any side; walking behind a hand cart |

## 9. Thrown out, and why
- **Vehicles whose place is a function of the hour**, as distant people have it: two stand in each other, nobody waits, no jam is ever there. Queues cost next to nothing.
- **Shorter ways out of sight**, or people who walk faster when nobody looks: whoever meets a player would be punished for it.
- **A day of two hours**: everything that is played, prices, needs and work are tuned to one hour a day.
- **A third physics world for vehicles**: the rules of `drive.rs` do it, and can be tested without the engine.
- **The vehicle controller of the physics library**: a kerb is one jolt, no handbrake under gas, no tyre that slides.
- **Parked cars by dice**: nobody owns them, so nobody misses them, inherits them or can be robbed of them.
- **A row in the books for each of 14,000 vehicles**: 300 years of buying and scrapping for something a pure function says as well. Later, when the ledger needs it.
- **Blood; children in traffic; a race or a chase as a mission.** A chase can come about by itself.
- **Trams first**: most would ride them in 1900, but they are worth nothing before streets and vehicles are good.

## 10. What can go wrong
1. Buildings, cars and traffic change `downtown.rs`, `main.rs` and `stands.rs` at the same time. J1 and J2 go first, in one small pull request of the cars lane that buildings agrees to.
2. Work near home is the one demand on 300 years of history here. If it moves the balance of the city, dealing out flats by work is the gentler way.
3. The rush clears in a sketch without people crossing; the real thing bears somewhat less.
4. A second vehicle list (`Fleet`) beside the traffic can get out of step. Test in every step: each vehicle is exactly once in standing, moving or steered.
5. Old vehicles made by code can look poor. Look at them early, one at a time, before a whole street of them.
6. The person in the seat does not lean with the vehicle until the people's agent delivers. In closed cars nobody sees it; on the box of a cart one does.
