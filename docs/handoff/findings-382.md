# Findings for pull request #382, checked by a second reader

### On real land the city lies about 1.45 m over the ground, so whoever walks in from the land walks underneath it
src/streets.rs:124 (blocks, yes)
What goes wrong: Level::new lifts the whole city by one number: the worst hummock anywhere, at most 1.2 m, plus 0.08 m. With every real city I tried the lift reaches or nearly reaches that limit. Somebody on the bare land beside a pavement can step up 0.5 m at most (Stage::ground, stair_y), and the pavement is 1.45 m up, so they get the land as their floor and walk on under the streets. Nothing at the edge stops them. Stepping off a pavement onto unpaved ground is a drop of the same height with no way back on foot. The skirt meant to close the edge reaches only 1.03 m below street level, so it hangs in the air.
Sceptic: I tried to refute it by building the plan with this commit's streets.rs on real land and copying the rule of `world_surface` (0.5 m step). It holds. Middle step at open edges: 1.43 m (seed 4711 in 1800), 1.44 m (4711 in 2026), 1.43 m (101), 1.45 m (202). More than 0.5 m at 98.8 to 99.8 % of the open edges I sampled. Walks from 6 m outside to inside ended under the street in 97 to 99 % of cases, and the skirt hangs in the air at 72 to 82 % of the places. One bad hummock anywhere lifts everything, and the cap of 1.2 m is practically always reached. Nothing stops the walker, because `towns::out` knows only things, not the skirt. 33 to 52 % of the places within 40 m beside a street are unpaved, so this also happens inside the city. Worlds without a city.bin are untouched, but no real city can be walked properly.
Fix: Two parts; the first alone is not enough. (1) In `Level::new` raise each point of the grid only by what is missing in its own neighbourhood (the 4 x 4 points the spline uses) instead of by one number for the whole city. I tried this: the middle step falls only to 1.06 m (4711 in 1800) and 0.81 m (101), and 88 to 95 % of edges stay over 0.5 m. (2) So also give `plan` the height of the bare land and turn the vertical skirt into a bank: its lower edge some metres further out and lying on the real land, and let these pieces count as floor in the net for feet. Test it on uneven land, walking in and out over open edges.

### Pavement and kerb run across the roadway at real crossings with narrow angles or short streets between them
src/streets.rs:275 (should fix, yes)
What goes wrong: ends() gives a crossing at most 42 % of each street. If two crossings lie closer than they need, or two streets leave at about 30 degrees, the corner runs past its end. A tongue of pavement 15 cm high then lies over the lanes, and pieces of pavement lie face down over one another.
Sceptic: Confirmed with the plan of this commit. Seed 4711 in 2026: 21 streets have at least 1 m2 of pavement or kerb over their roadway, 7 of them 5 m2 or more; the worst is street 374 near the middle with about 79 m2. The newest cities have 12 to 19 such streets each, 5 to 10 of them with 5 m2 or more; 1900 has 4 small ones and 1800 none. The cause is the cap in `ends()`: a crossing may take at most 42 % of a street, whatever its corner needs. The test uses single crossings with arms of 80 and 90 m and skips angles under 35 degrees, so it cannot see this. It is plainly visible, but only in a few places of each city.
Fix: Before `ends()`, treat crossings whose needs do not fit on the street between them as one crossing. Where that is not possible, clip the corner (kerb and far edge) at the neighbouring arm. Add a test with pairs of crossings 9 to 40 m apart and angles down to 28 degrees which asks that no pavement lies over a roadway.

### The railway alone becomes up to 861,670 triangles, and more than half of the ground of a city
src/streets.rs:588 (should fix, yes)
What goes wrong: The railway is one strip about 12 m wide and some kilometres long. `triangles` cuts it into slivers hundreds of metres long, and `split` halves each until no side is longer than 16 m. That gives hundreds of thousands of needles that cost memory, drawing time and time for feet.
Sceptic: I got exactly the same numbers with this commit's code. Seed 101: 861,670 of 1,649,344 triangles and 110.6 MB of ground mesh; 1,141 squares of the foot net hold more than 1,000 pieces, the fullest 3,907. Seed 4711: 250,386 of 931,813; seed 202: 154,328 of 990,235. `triangles` makes slivers as long as the strip, and `split` halves only the longest side, so slivers stay slivers. It costs memory and time in every modern city, but nothing breaks.
Fix: In `area`, cut the outline into rows or squares of about 16 m first (clip it to a grid along its `frame`) and make triangles only inside each cell. Add a test that a strip of 5 km by 12 m stays under a few thousand triangles.

### The city's river is a solid sheet above the real water
src/downtown.rs:92 (should fix, yes)
What goes wrong: Water areas are laid 0.6 m under the street level, not at the height of the water, and go into the net for feet like pavement. In a city with a river one sees a second water surface above the real one and walks on it.
Sceptic: Confirmed for seed 101, the only newest city with Water areas. Of 12,363 pieces, 11,157 lie over real water, 0.54 m above it in the middle case and 1.28 m at the 95 % mark; 1,206 lie over dry land. The filter for the foot net leaves out only EDGE, so water carries feet like pavement. Everybody would see two surfaces and could walk over the river. It affects only cities with a river.
Fix: Leave AREA pieces of `Ground::Water` out of the `ground` net in `Town::new`, and do not draw them where the land has water of its own (the water comes with `world::land_abs`). The banks then need the same edge as other open edges.

### More than 1,160 names in a city end the game when it starts
src/downtown.rs:254 (small, yes)
What goes wrong: The picture with the street names grows by 56 points for every eight names. From 1,161 names on (with the eight posters) it is higher than 8,192 points, the limit the game asks the card for. Creating it is then an error, and the handler in main.rs ends the program. Only the loop that writes the letters is limited, not the size of the picture.
Sceptic: The arithmetic is right: with the 8 posters, 1,161 names give 1,169 entries, 147 rows and 8,256 points, over the 8,192 that `Limits::default()` allows; main.rs raises no limit for textures and panics on any wgpu error. But no city that can be made today comes near it: the nine files have 23 to 400 names for about 45,000 people, so it would take roughly three times as large a city. It is a trap for later, not a fault of today, so I put it lower than the reviewer.
Fix: One line: `let rows = l.len().div_ceil(8).clamp(1, 8192 / NAME.1);`. Then the picture never grows past the limit; the loop is already limited in the same way.

### An odd city.bin that City::read accepts ends the program instead of leaving the city out
src/streets.rs:413 (small, yes)
What goes wrong: The PR handles errors of City::read, but three kinds of city pass the reader and `faults` and then panic while the plan is made: a street shorter than about 0.6 m between two crossings, an area without any edge points, and a city with a name but no crossings.
Sceptic: I ran all three: `City::read` and `faults` say nothing, then it panics at streets.rs:413 (a street of 0.5 m between two crossings), streets.rs:566 (an area without points) and streets.rs:115 (no crossings). But today's maker writes none of them: the shortest street in the cities I ran is 9.0 m and every city has crossings. So it needs a faulty file or a later change of the maker. Lower than the reviewer says, though cheap to close.
Fix: In `street()` return early when `l.to - l.from` is less than about 0.1 m; in `area()` return when there are fewer than 3 points; in `downtown::load` treat a city without nodes as no city, with a message. Best also let `City::faults` name all three, so that lane 1 sees them.

### The year of the city is ignored: cars, hydrants and electric street lamps in 1800
src/stands.rs:60 (should fix, yes)
What goes wrong: A city of the year 1800 gets asphalt, modern lamps, bus shelters, hydrants, taxis and vans. The plan for this lane now asks for earth, cobbles and setts, oil and gas lamps, carts and carriages by City::year, and the game is to begin in the old days.
Sceptic: Nothing in streets.rs, stands.rs, downtown.rs, kit.rs or the shaders reads `City::year`; only `Lot::year` is read, for the ground of terraces. For 1800 I counted 19 parked cars (2 taxis), 88 hydrants, 48 cabinets, 7 bus shelters and 419 lamps. The user wants the game to begin in the old days, so this has to come. The line of the plan is a day younger than this pull request, though, and the builder already has it in work: his next branch, not yet committed, uses `c.year` for lamps, stripes, lights, bays and yards. So it need not hold up this pull request.
Fix: For this pull request: name it under 'Not there yet' as the next step (surfaces, lamps, signs and vehicles by `City::year`). The code belongs in claude/city-buildings-2, where it is being made; do not build it twice.

### With ray tracing on, nothing that stands in the city casts a sun shadow
src/city.wgsl:150 (should fix, yes)
What goes wrong: With rays on, sun_vis asks only the scene for rays and no shadow maps, and the things of the city are not in that scene. Cars, trees, lamps and shelters then throw no shadow of the sun on the street. The PR text says they 'have mapped shadows only', which holds only with rays off.
Sceptic: Confirmed by reading. With rays on, `shader_text` puts rays.wgsl in front of the city's shaders, whose `sun_vis` asks only the ray scene. `towns::rayed` holds only the old houses, and the shadow cascades are drawn only when rays are off. Rays are on by default wherever a Vulkan card can do them. So there cars, lamps, trees and shelters throw no shadow on the street. The text does admit that the city is not in the ray scene, but its conclusion ('mapped shadows only') is wrong for that case. All pictures were made with rays off. Not seen on a card.
Fix: Now: correct the sentence to 'with ray tracing on, the things of the city cast no sun shadow yet'. Then add boxes to the ray scene in `towns::rayed` for cars, shelters and tree crowns near the camera, within its limit RAYED. When the buildings come they need the same, or a whole city is without shadow.

### Dropped things, falling bodies and the camera do not know the street
src/stage.rs:1166 (should fix, yes)
What goes wrong: The physics still gets only the bare land and the old houses, and the camera ray only the bare land and what towns::hit finds. On a street that lies 1.28 m over the land, a dropped bag or somebody who falls sinks through the asphalt and through parked cars. The camera can go under the pavement at open edges.
Sceptic: Confirmed by reading stage.rs. Both `set_terrain` calls (1166, 1236) take only `terrain_h`, `set_walls` takes only `towns::near` (the old houses), and the camera ray marches against `terrain_h`. `Town::hit` looks only into the 8 m square where the ray begins. With the street about 1.3 m over the land, a dropped bag or somebody who falls sinks through the asphalt to the land below. The text says that streets carry feet and does not say that they carry nothing else. Mending the height of the city makes it smaller but does not remove it.
Fix: Add one function to downtown.rs (the higher of `terrain_h` and `Town::floor`) and use it in the three places of stage.rs, hand cars and posts near the player to `set_walls`, and let `Town::hit` go through all squares along the ray. stage.rs belongs to the agents for people, so keep it to those few lines and name them in the pull request. Until then list it under 'Not there yet'.

### The railway bed lies across every street that crosses it
src/streets.rs:557 (small, yes)
What goes wrong: Rail areas lie at the height of the pavement (0.17 m) and are drawn over the roadway, so at each level crossing the asphalt ends in a step and gravel lies across the lanes.
Sceptic: Confirmed: Rail areas are laid at the height of the pavement (0.17 m), while a roadway lies between 0 and 0.12 m. I found the bed over 12 to 14 streets (seed 4711), 20 (101) and 23 (202) of the modern cities, about 190 to 360 m of street in each, by up to 0.17 to 0.19 m. One can step over it, so for now it is only how it looks. It becomes a real bump when cars drive (lane 5).
Fix: In `area()` lay `Ground::Rail` a little under the gutter (for example -0.02 m), so that streets, kerbs and pavements that cross it lie on top. Rails and planks across the street can be added later.

### Where a street crosses the motorway without a common crossing, both are drawn at one height
src/streets.rs:463 (small, yes)
What goes wrong: The kerbs and pavements of the city street lie across the lanes of the motorway, and the two road surfaces cut through each other. city.rs says of a motorway 'no crossings on the level'. The cause is partly the city maker, but neither City::faults nor this change notices it.
Sceptic: Confirmed at one place each in two of the newest cities: seed 4711 near (281, 1436) and seed 202 near (132, -1602), with about 430 and 550 m2 of the motorway's roadway under pavement or kerb of city streets. The plan of seed 101 and the older one of 4711 have none. The cause is the plan of the maker: city.rs itself says of a motorway 'no crossings on the level', and this pull request draws what it is given. So it is only partly its fault.
Fix: Give it to lane 1: no city street may cross a motorway's line without a bridge or a common node, and `City::faults` should report it. In streets.rs nothing is needed now, except a line under 'Not there yet' that there are no bridges.

### On streets just over 30 m the two crossings for walkers lie in one another
src/streets.rs:360 (small, yes)
What goes wrong: A zebra is placed at both ends as soon as the street is longer than 30 m, without asking what is left between the two crossings. The stripes and the waiting lines then overlap.
Sceptic: Confirmed: a zebra is given when the whole line is longer than 30 m, without looking at what the two crossings leave. Counting stripes that overlap or waiting lines that have passed one another, I found 4 streets (newest 4711), 1 (4711 in 2026), 6 (101) and 3 (202). Seed 202 has one of 31.4 m with stripes from 13.9 to 17.9 m and from 13.5 to 17.5 m. Cosmetic, on a handful of streets.
Fix: After both ends of all streets are known, go over `laid` once: if the waiting line of end 0 lies beyond that of end 1 (`stop(0) + 2 > stop(1)`), take away the zebra at the end that has no lights, or at end 1.

### The PR text and two test comments claim more than is checked
src/streets.rs:749 (small, yes)
What goes wrong: The text says nothing but cars stands on a roadway and no two things stand in one another, without saying that this was tested on the sample only. A comment says 'nothing lies twice', but the test only asks for an area above 0. Another says one 'meets ground once', but the test only asks for at least once. A third says 20 degrees where the code takes 35.
Sceptic: All of it is so in the code: 'nothing lies twice' is followed by `assert!(area > 0.0)`, 'one meets ground once' by `assert!(hit > 0)`, and '20 degrees apart at the least' by a filter of 35. The test of the things uses only the sample, and the text says so for the ground but not for the things. With the test's own measure I found 7 to 25 pairs standing in one another in the modern cities (mostly a tall lamp in the arm of a traffic light), and 2 lamps or signals on a roadway or crossing in each of the three newest cities. A few poles in one another harm nobody; the claim is just too wide.
Fix: Change the three comments to what is tested, and write 'on the sample' in the text. Better: ask for exactly one hit for what is not an edge, and in stands.rs look for the arm of a light before placing the lamp of the crossing.

### pow with a negative base in the street shader
src/streets.wgsl:118 (small, yes)
What goes wrong: pow((abs(l) - 0.78) / 0.30, 2.0) and pow(l / 0.34, 2.0) in line 120 get a negative base on about half of the lane. The result is undefined in WGSL, SPIR-V and HLSL. A driver that works out exp2(2 * log2(x)) gives NaN there, which shows as black or flickering tracks.
Sceptic: In streets.wgsl `l` runs from minus to plus half a lane, so `(abs(l) - 0.78) / 0.30` and `l / 0.34` are both negative on part of the lane. The shader standards leave pow with a negative base undefined. Many drivers turn a fixed power of 2 into x * x, and the pictures on the software driver look right, so it may never show. But a NaN here goes into the colour of the road and from there into bloom and the picture before.
Fix: `let w = (abs(l) - 0.78) / 0.30; let track = exp(-w * w);` and the same with `l / 0.34` for the drips.
