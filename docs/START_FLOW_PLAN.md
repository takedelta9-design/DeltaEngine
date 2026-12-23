# From the first picture to the first step: the starting loop

Written 2026-12-20. One window from the splash to the game, nothing that can leave a half-made save or a dead end behind.

```
DELTAWORX  ->  DELTAENGINE (version)  ->  start screen  ->  Continue ------------------------------> loading -> game
                                                    ->  New game -> person -> world (seed) -> the world is made -> game
                                                    ->  Settings
                                                    ->  Quit
```

## What is there already
| part | state |
|---|---|
| Making a world (plates, drift, erosion, ice ages, rivers, plants) | part of the game since 0.3.0. Before: worked, but as a program of its own (`worldsim/`), and it writes to files nobody watches. The game only loads its finished result, `assets/world/42`. That is why the loading screen shows none of it |
| Pictures of a world being made | `worldsim/src/film.rs` draws the block of the world with its crust for a film, not for a window |
| Character creator | full: 229 sliders, parts, hair, clothes, 20 + 15 skins, and **points on body and face that can be pulled** (`marks.rs`, `Data::grip`, `Data::pull`). It is a window of its own (`creator.bat`) |
| Settings | size, sharpness, upscaling, rays and full screen on the start screen and in the pause menu (`settings.txt`); every slider behind Debug in the pause menu (`params.txt`) |
| Saves | part of the game since 0.3.0 (`saves/<number>/now.txt`) |
| Version | shown since 0.2.0 |

## Step 1: splash, version, start screen
- [x] Version in one place (`Cargo.toml`), shown on the splash, the start screen and in `crash.log`; `CHANGELOG.md` says what each one brought
- [x] DELTAWORX, then DELTAENGINE with the version; any key skips. The world loads behind them, so they cost no time
- [x] Start screen: Play, Settings, Quit; mouse, keys and gamepad
- [x] Safe start: if the last start never got into the world, the start screen says so and offers one without ray tracing

**Done when** you get from a double click into the world without a console, and a crash while loading does not repeat itself for ever.

## Step 2: saves
Built on 2026-12-20, not played yet.
- [x] `saves/<number>/`: which world, where you stand, day and weather, your person, what you carry and wear, settings. One text file each, with the version that wrote it
- [x] Written beside the old one and then swapped, so a crash while saving never costs the save; the last three are kept
- [x] Saved every three minutes, on Quit and on request (F6, Save in the menu). **Continue** takes the newest, **Load game** lists the newest eight with the world, the time played and how long ago
- [ ] A picture and a name for each save, deleting one
- [x] A save from a later form is not touched. Bringing older ones up to date comes when the form changes for the first time

## Step 3: the world is made before your eyes
Done on 2026-12-20 as a flat map from above, as you asked ("a 2d slice of the world from above to keep it simple").
- [x] `worldsim` is part of the game, on threads of its own; it can be watched, stopped and gone on with
- [x] New world asks for a seed: typed, left and right, or the dice. The same seed gives the same world
- [x] The map shows it live: plates drift, collide (red seams) and tear (yellow seams), mountains and volcanoes rise, rivers cut in, ice comes and goes and the sea with it, then the woods
      come back. With the time and what is happening
- [x] A finished world is kept in `worlds/<seed>`, with about 120 pictures of its making that pass by whenever it is loaded
- [ ] **Like this land?** after the plates: go on, or throw the dice again without waiting for the rest
- [ ] Words as a seed, names for worlds, deleting a world
- [ ] Faster: rivers and ice on the finest ground take the longest

## Step 4: your person, inside the game
(Overtaken on 2026-12-23: the people now come from Humanoit, see ENGINE.md, "People".) Decided on 2026-12-20: **we stay with the MakeHuman body.** A bought woman and man with a framework of our own were considered and dropped. So the 229 sliders, clothes, hair, skins and movements stay as they are, and
the creator is built on them.
- [ ] One person has to be able to become many: **throw the dice** gives random people by rules (age, build, origin), also for zombies and strangers in the world
- [ ] The creator opens in the same window. First a row of ready people, then **Change**
- [ ] Stylised like a game: one control from lifelike to stylised (larger eyes, clearer planes, simpler skin and hair), as a layer over the shape, so every person can be turned either way
- [ ] Points first, sliders second: about 40 on the face and 30 on the body light up under the mouse, each shows which ways it goes, and both sides move together unless Alt is held
- [ ] Blend: drag a face between three others
- [ ] The sculpting and the long slider lists stay, under **Advanced**
- [ ] People are saved by name and can be used in any world

## Step 5: settings
- [ ] Graphics: Low, Medium, High, Ultra and Custom (resolution share, ray tracing, distance, grass, shadows, flocks), each with the frame rate measured on this machine
- [ ] View, mouse and stick speed, keys and buttons, sound when there is any, text size, colours
- [x] The same screen in the start menu and in the pause menu (`front::OPTIONS`, `pause.rs`)

## Order
1, then 3, because the making of the world is what you miss most; then 2, 4, 5. Saves come after worlds because a save has to name its world.

## For later
- Choosing a world in the start screen restarts the program with that world: the maps and the trees of a region are loaded once per start. It looks like one screen and frees all graphics memory.
- Two players: the person screen side by side.
