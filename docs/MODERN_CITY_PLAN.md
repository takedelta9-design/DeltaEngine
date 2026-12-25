# The new game: a living modern city

Decided by the user on 2026-12-24, and on 2026-12-25 made clearer: **"a sims style game, but more like gta 6 but sims"**. It takes the place of the zombie survival game and of everything in `PLAN.md`, `ROADMAP.md` and `docs/LIVING_WORLD_HANDOFF.md` that speaks of one.

> **Order from 2026-12-25 (the user): the groundwork first, ready and clean, so that the game is easy to build on it.** Groundwork: zombies out, the city that grows, its streets, its houses, its shops and stores, splitscreen, the core of the family line. That goes into `main`. The shops and stores the game has are good and are not removed; in the city one walks into them, sees the goods and takes them, as before (the player cannot pay for anything yet: that comes with money). Things fit their time: nothing is placed, in shops, homes, workplaces or streets, that did not exist yet in the year of the world, and what went out of use grows rare and disappears. The groundwork is in `main` since 2026-12-25, and on the same day the user had **vehicles and traffic** (lane 5) begun. Daily life, money and crime, and the game as a whole (section 5, lanes 4, 6 and the ways to get rich) are not begun until the user says so; what is written of them waits on its branches (pull requests #385, #386, #387, `claude/city-wealth`).

## 1. What it is
A life simulation in the present day, in a big city, for one or two people at one PC. In other games of this kind the household one plays is alive and the city is scenery. **Here everybody is real.** Some 50,000 people
have a family, a home, a job at a business that belongs to somebody, money, friends, feuds, an illness now and then, and a memory. Nothing is a script: somebody who learnt bricklaying can end up owning the construction
company that builds the tower at the corner, and it is seen going up.

**The city is the one of an open world game, the life in it is the one of a life simulation.**
- *Like an open world game:* one goes on foot in third person or drives, through a whole city without a loading screen, day and night, in any weather. Streets full of traffic and people. Any car can be driven, most doors open.
  It feels good in the hand: walking, driving, bumping into things.
- *Like a life simulation:* a home to furnish, needs, moods, work, money, friends, love, family. One lives there; there is no list of missions. What there is to do comes out of what people need and want.
- *Ours alone:* the people at the wheel and on the pavement are the same ones who live in the flats. Whoever is run into has a name, is late for work, and remembers it.
- It is a game of its own: no names, places, characters or looks taken from another one.

### The game itself: a family line
The user on 2026-12-25: *"you start a lineage with a basic home [...] in olds-time and your goal is to get rich by any means leagal or illegally and have a child or someone you can change to if youu die to inheriet everything and if you
dont have anyone you lose everything and spawn as a child time simulates until theyre an adult (21 years) and the world picks up and continues, remembering your previous lives."*
1. **One begins in the old days** with a basic home and little else, as somebody who is in the books like everybody.
2. **The goal is to get rich, by any means.** Work, trade, a business, houses, marriage; or theft, smuggling, fraud, robbery. Both come from the same rules everybody lives by: whoever is robbed has less, may have seen something,
   goes to the police. There are no missions.
3. **Whoever dies is dead.** An heir takes over: a child, or somebody one has chosen (husband or wife, brother, friend). The heir gets everything: house, money, businesses, debts, enemies and the good or bad name. One goes on as them.
   An heir who is still a child: the years run until they are 21.
4. **Without an heir everything is lost.** It goes to whom the law says, or to the town. One is born again as a child of some family in the same world, 21 years pass in a minute or so, and one goes on as a grown-up there.
5. **The world remembers.** The earlier lives are in the books: the grave, the house one built and who lives in it now, the business that still carries the name, the grudge of a grandson, what people tell.
6. **Time goes on, from the old days to today and past it.** Streets of earth become cobbles and asphalt, carts become cars, the village a city with towers. So the game can be played in every year, not in one only.

What follows for the building of it:
- The history before the first day is made in advance, as now. From then on the world is worked out while one plays, a year at a time, with the player in it as a person like others (`living.rs` does that already for the days of today).
- 21 years at one go have to take a minute or two, shown as years that pass, with what happens to those one knows.
- Everything that is seen or used knows its years: buildings, streets, lamps, vehicles, things in the house, jobs, clothes.
- Nobody plays a child: the years up to 21 pass by. (Whether children are seen in other families is still open, see 8.)

**Decided**
| | |
|---|---|
| Core of the game | The family line above. Getting rich by any means, crime included, with consequences that come from the world |
| Who one plays | One person, walked around directly. One can switch to anybody of the household. Everybody else lives on by themselves |
| Splitscreen | Two players on one PC, each with a person of their own, anywhere in the city, also at opposite ends of it |
| Zombies | Out. The last version with them is 0.12.9 |
| Models | Made by code and by the user's modelling agents, and free ones with a clear licence. Nothing is downloaded before the user has seen name, source, licence and size |
| People | The user's other agents do everything about characters: bodies, movement, falling, hair, and clothes (`src/atelier/`, in `main` since 2026-12-24). Nobody else touches that, see 6 |
| Stays as it was | Nothing is a script, only causes. The player changes what happens. No sexual content, no cruelty to children |

**Better than the others means** something one can check:
1. *Nobody disappears.* Follow any passer-by home: there is a flat with their name, a job they go to, people who know them. In inZOI players missed simulation and found its people lifeless.
2. *What happens has a cause and goes on.* A bankruptcy costs real people their jobs, and some move away.
3. *Work is a life, not a timer.* 118 jobs already have their own troubles, dangers and careers.
4. *The city changes.* Shops open and close, houses are built, sold and left empty.
5. *Two people can live in it together.* None of the big ones has that on one screen, as far as we know.
6. *Building a home and a person is as good as theirs.* That is where Paralives and The Sims are strong, and where we have the most to catch up on.

## 2. Where we stand
| Part | What is there | What it means for the city |
|---|---|---|
| Lives (`worldsim/src/people`) | 50,000 people through 300 years, families, 25 kinds of business, 118 job cards, sickness, memories, houses with owners, prices and rent; a new day every midnight | **The heart of the new game; stays.** The last years are already nearly modern: garages, power stations, offices, programmers |
| Towns | 165 places in 5 regions; the largest has 1,893 people and is 610 m wide; houses of 1 or 2 storeys | **Made anew:** one city that holds most of them, with districts, blocks and towers |
| Buildings | walls, windows, roofs, rooms, stairs, doors that open, 42 pieces of furniture, 95 things | The way they are made stays; shapes and furniture become modern |
| People on the street | 34 bodies at once at the most; daily rounds, talking, sitting, sleeping | **Far too few.** A city needs hundreds in view |
| Traffic | none; cars exist only in the stories | **New** |
| Speed | 44 ms a frame in the largest town on the user's RX 7700S (1080p, noon, from above, 2026-12-21). That is 23 pictures a second with one view | **The greatest risk.** A good third of it is for what a city hardly has (grass 9.2 ms) or can have cheaper (near shadows 7.2) |
| One view | `Renderer` in main.rs holds about 150 things for one camera; the player, too, exists once | Has to be taken apart into what belongs to the world and what to a view |
| Controllers | the program reads two already, on Windows | good |
| People, faces, hair, soft bodies, creator | new since 0.12.9 | stay |
| Forest, sea, weather, animals, birds, sound | there | stay, as the country round the city; farms and pets |
| Needs of the player | hunger only | **New:** the whole of daily life, see lane 4 |

## 3. What it has to reach
On the user's PC (RX 7700S, 8 GB, 16 threads), 1920 x 1080:
- **One view: 60 pictures a second** (16.6 ms) downtown at noon.
- **Two views: 45 at the least**, 60 is the aim. Two halves have as many pixels as one whole, so what counts is what is done once for each view: finding what is seen, shadows, the rebuild over time. Shared: the land,
  models, textures, bodies, the sun's far shadows.
- 300 people and 150 vehicles in view, of whom 30 drawn in full.
- Below 7 GB of the card's memory with two views.
- A new world in under 30 minutes, and a new day worked out without a stutter.

There is no graphics card where the agents work. **Times come from the user's PC only**; whoever changes the speed says how to measure it and what they expect.

## 4. The order
**A. Foundations** (now, four lanes at once, see 5).
**B. The first playable city.** `start.bat`, a new game, and one stands in one's own basic home in the old days. Out of the door, along a street with people and traffic, to work, to the shops, home to bed. Needs, money and the clock run.
   One can die and go on as the heir, or be born again; the years pass, and the same city stands there in 2026 with lifts, towers and cars to drive. One and two players, at the speed above.
   *The user plays it. What they do not like is mended before anything is made larger.*
**C. The whole city.** Every district as good as downtown, buses and trains, the motorway, streets that fill and empty with the hours, the land round it.
**D. A life to play.** Create a person or a family, move in, needs, work, friends, love, money, phone, buying and furnishing, building a home.
**E. What no other has.** Found a business and build it up, politics, news, crime and courts, a career that changes the city; telling a life afterwards.

Every step ends with something the user can start and judge.

## 5. The first round: four lanes
Each belongs to one agent and has files of its own. All of them agree on `worldsim/src/city.rs` (what a city is; `City::sample()` is there to work with until the real one is).

### Lane 1: the city maker (`worldsim`)
*Owns `worldsim/src/people.rs`, `worldsim/src/people/`, `worldsim/src/main.rs`, `worldsim/src/city/`.*
- A new kind of world: **one region, one city of about 45,000 people with some villages round it**, today is the year 2026, and year 1 of the 300 is 1727. The history stays: the old town has the oldest houses, and rings of
  later years lie round it. Growth has to have causes (work, railway, university, harbour), not a number that is set.
- **Any year can be today** (2026-12-25). A world is made up to a year that is given (say 1800, 1900 or 2026) and is whole there: people.bin, city.bin, books. From there it goes on year by year, with the player in it, and `city.bin` follows:
  what is built, torn down, paved, lit. 21 years in a minute or two.
- The city has a plan: main roads, blocks, districts (`Zone`), motorway, station, parks, a river or the sea where the land has them. Homes stand in buildings of many storeys; a household has a flat, a business has a floor or a house.
- Writes `city.bin` beside `people.bin`. Every home and business in the city has its `Unit`.
- The outbreak goes out of the program (`risen.rs`, its command, its words in the book).
- **Done when** `worldsim people <folder>` makes such a city for three different lands, `City::faults` is empty, the report says "everything fits together", the same seed gives the same bytes, it stays under 10 minutes on 4 threads,
  and a picture of the plan from above (drawn by a command of its own) looks like a city.

### Lane 2: buildings and streets (`src`)
*Owns `build.rs/.wgsl`, `houses.rs`, `homely.rs`, `inside.rs`, `rooms.rs/.wgsl`, `homes.wgsl`, `towns.rs`, `works.rs`, `yards.rs/.wgsl`, `country.rs/.wgsl`, `look.rs/.wgsl`, new `streets.rs/.wgsl`.*
- Draws a `City`: towers, offices, flats, shops under flats, terraces, villas and the rest of `Build`, by their year of building. Modern walls: glass, concrete, brick, render, balconies, shop windows with signs, flat roofs with what stands on them.
- **By the year of the city** (`City::year`, `Lot::year`): earth, cobbles, setts, asphalt; oil, gas and electric lamps; carts and carriages, then cars; timber, stone and brick before concrete and glass. An old street has to look as good as a new one.
- Streets: asphalt, kerbs, pavements, markings, crossings, traffic lights, lamps, signs, parked cars (made by code until there are models).
- Inside: a flat on any storey, with a corridor, stairs and a lift, made only when somebody is near. A tower costs nothing for the floors nobody sees.
- Old towns keep working until the city takes their place.
- **Done when** `treeworld look` has scenes `city` (street corner, avenue, flat on the 8th floor, from above) by day and night drawn from `City::sample()`, and a test walks from the street through the front door and the lift into a flat.

### Lane 3: two views, and speed (`src`)
*Owns `main.rs`, `front.rs`, `pause.rs`, `gamepad.rs`, `fsr.rs`, `taa.rs`, `near.rs`, `trail.rs`, `lamps.rs`, new `view.rs`.*
- First take `Renderer` apart: what belongs to the world, and `View` (camera, targets, history, what it sees, its near shadows). With one view the picture stays exactly the same.
- Then a player is something there can be two of: person, camera, input, what they hold, their own panel. The second joins with a controller at any time and leaves again. Screen side by side or one over the other.
- What is done once for both views is done once. In a city the program does no work for grass and forest that nobody sees.
- **Done when** two people walk about in one world in the tests, each with their own view, far apart too; one view gives the same bytes as before; and there is a one-line command that measures both on the user's PC.

### Lane 4: daily life (`worldsim/src/household/`)
*Owns that folder only. Everything in it is new; it reads the world and does not change `people/`.*
- What people do all day, the same rules for the player's household and everybody near them: needs (hunger, sleep, washing, toilet, company, fun, comfort, quiet), moods with causes, skills, and what they decide to do next.
- What can be done with things and with one another comes from **cards**, as with the jobs: `worldsim/life/*.json`. A stove says what it offers, whom it needs, how long it takes, what it changes and what can go wrong. New ones need no code. A card says from which year to which there is such a thing: hearth, range, cooker; well, pump, tap.
- Getting on with others: getting to know, friendship, attraction, quarrel, trust; from what was done, with their characters and memories. Adults only where it is about love.
- Money by the month: wages, rent, bills, debts. Time: pause and three speeds, one clock for both players.
- **Done when** `worldsim live <folder> <person> <days>` tells a week of a real household that a stranger would believe, two different people live clearly differently, nobody starves beside a full fridge in 1,000 households
  over 30 days, and a day of 1,000 people takes under 100 ms.

### Lane 5: cars and traffic (`src`, from 2026-12-25)
*Worked out in `docs/CARS_AND_TRAFFIC.md`.*
*Owns new files: `drive.rs`, `cars.rs/.wgsl`, `traffic.rs`, `walkers.rs`.*
- Cars one can get into and drive: weight, grip, suspension, gears worked out by physics, a camera that makes it a pleasure, damage that is seen, with keyboard and with a controller. Rain makes the road slippery.
- Traffic that keeps to lanes, lights and right of way, brakes for people, parks, and can be hit. Who drives is somebody out of the books on their way somewhere.
- Hundreds on the pavements, who walk round one another and wait at the lights.
- **Done when** in the tests 150 cars drive an hour through a real `city.bin` without a jam that does not dissolve and without a crash of their own, 300 people walk about, and a car driven by a script takes a corner, a kerb and a wall as a car does.

### Lane 6: the game itself (`src`, after lanes 3 and 4)
- A new game begins in a flat of one's own; `household` runs for the player and those near; what one can do with a thing is shown on the thing; the phone as the menu (people, work, money, map, news); shops where one buys.
- Then building and furnishing.

### Lane 7: the family line (`worldsim/src/lineage/`, after the city of lane 1 stands)
*Worked out in `docs/FAMILY_LINE.md` (with the ways to get rich); the proposals behind it are in `docs/design/`.*
- The player as a person in the books: home, money, work, marriage, children, property, businesses, debts, name. What they do by day goes into the year; what the year brings comes to them.
- Death, will, heirs, guardians; the 21 years; being born again; what the world remembers of the lives before.
- Ways to get rich, legal and not: what they need, what they bring, who loses by it, who notices, police, court, prison.
- **Done when** a player who is played by simple rules goes through 200 years in ten worlds, poor and rich, with and without heirs, and the books fit together all the way: no money out of nothing, no heir who is dead, no life that is forgotten.

## 6. Rules for everybody
1. One lane, one branch `claude/city-<lane>`, small pull requests against `claude/wizardly-bell-sn1vab`. Not against `main`. The user on 2026-12-25: *"once your done safely merge with main"*: when the lanes stand together, reviewed and tested with the newest `main`,
   the one who puts them together merges them there. No lane does it by itself.
2. Do not touch files of another lane. If there is no way round it: the smallest possible lines, named in the pull request.
3. Every state that is pushed compiles without new warnings and passes its tests. No test is switched off to get there.
4. `city.rs` is changed only with a new `MAGIC` and a word in the pull request.
5. **People belong to the user's other agents:** `src/atelier/`, `worn.rs`, `human*`, `creator*`, `groom.rs`, `sway.rs`, `rind.rs`, `touch.rs`, `body.rs`, `act.rs`, `moves.rs`, `motion.rs`, `bagmoves.rs`, `stage.rs`, `studio.rs`, `inhand.*`,
   `held.rs`, `limbs_shell.rs`, `tools/humanoit/`. They work on `main` and on `claude/movement` at the same time. Lane 3 has to reach into some of them for the second player: the fewest lines, and merge often.
   Nobody is ever shown undressed, in the game or in a picture.
6. No picture of people is opened that could show somebody undressed. Buildings, streets and plans are fine.
7. No downloads. Nothing about the user goes anywhere outside.
8. No model names, no private data in code, commits or pull requests beyond the usual lines at the end of a commit.

## 7. Models for the modelling agents
Real sizes in metres, y up, front to +z, standing on y = 0, two levels of detail, textures of colour, normal, roughness and metalness; one folder for each as `tools/things.py` reads them. The first forty, in this order:
- **Kitchen and bath:** fridge, cooker with oven, extractor hood, sink unit, kitchen cabinet (base, wall), dishwasher, washing machine, microwave, kettle, shower, bath, wash basin, toilet, radiator.
- **Living:** sofa, armchair, coffee table, television, bookcase, desk, office chair, computer with screen, dining table, chair, double bed, single bed, wardrobe, chest of drawers, floor lamp, ceiling lamp.
- **Street:** street lamp, traffic light, bench, bin, bus stop, hydrant, bicycle.
- **Vehicles, wheels as parts of their own:** small car, saloon, van, bus.

After that: shop shelves and tills, café counter, office desks, lift, gym machines, hospital bed, police car, ambulance, lorry, tram.

## 8. Still open
- **Children.** So far nobody under eighteen has a body in the game. A family life without children that are seen is hard to imagine. If they come: always dressed, with fixed builds, not in the body editor.
- **How large.** 45,000 people in one city first. Whether 100,000 or a second city follows depends on how fast it is.
- **The name**, and where the city lies (a made-up country, as so far).
- **How dark it may get:** accidents, crime, drink and death are in; more only if the user says so.
- **In which year one begins.** Taken for now: 1890 (carts, stoves, a pump in the yard; cars and electric light come in the first life). One number.
- **How long a life takes at the screen.** Taken for now: about 7 hours, some 25 days lived through and the years between them in seconds, until something happens.
- **Going back to an earlier save after a death.** Taken for now: no, unless it was allowed at the start of the game.
- **How hard the law hits.** Taken for now: prison that costs years of a life (thief 1, robber 5, killer 15 and more), nobody who is played is executed.

## 9. Where it stands
Paused on 2026-12-24, taken up again on 2026-12-25 with the branches in the last column. `main` gets it when it is done (section 6, rule 1); its clothes were merged in here on 2026-12-25.

| Lane | Pull request, ready to be looked at | Unfinished, saved on a branch of its own |
|---|---|---|
| 1 city maker | #381 the outbreak goes | `claude/city-maker-2`: one city of about 45,000 that grows from 1727 to 2026, its plan, city.bin. The outline is still too round and alike on every land; the ring road and motorway should follow river, slope and railway. Life after 2026 was being written |
| 2 buildings, streets | #382 streets | `claude/city-buildings-2`: the first buildings (`facades.rs`, `facade.wgsl`), not looked at yet. The trees of the streets look too simple |
| 3 two views | #383 the renderer taken apart | `claude/city-views-2`: two views in one picture. `claude/city-views-4`, on top of an earlier state of it: two players, and `speed.bat` that measures. Not built since the last change |
| 4 daily life | none yet | `claude/city-life`: needs, choices, cards, `worldsim live`. 172 ms for a day of 1,000 people when last measured, the goal is 100. `claude/city-life-2`: how people get on with one another, loose files in `wip/` |

The unfinished branches of lanes 1, 2 and 4 compile (`cargo check`); their tests were not run on that state.
