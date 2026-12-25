# Physical people: the active ragdoll plan

Written 2026-12-19. Goal: people whose bodies are real physical things. They walk as they do now, but they bump, get pushed, stumble,
catch themselves, fall, protect their heads, lie as bodies lie and get up again, and everything they touch is touched back.

## What was studied
`PVCPC/delirium-physics` is a port of Euphoria (NaturalMotion's engine in GTA IV), taken from the game's program code. It needs the
game's files, is GPL-3, and comes out of somebody else's program, so **none of its code or numbers are used here**. Only its guide
(`docs/how-it-works.md`) was read, for the technique, which is public knowledge:

1. **The body** is about 21 capsules and 20 joints (ball joints with cone and twist limits, hinges at knees and elbows).
2. **Every joint has a muscle**: a spring and damper that turns it towards a wished angle. Three numbers: strength, damping, and a
   passive stiffness that makes limp limbs heavy.
3. **Behaviours never move a part.** Many times a second each one reads the body (centre of mass, feet, speed, contacts) and writes
   wished angles and strengths into the muscles of the parts it owns (masks: legs, an arm, spine, neck). Physics does the rest.
4. **Balance is the central behaviour**: keep the centre of mass over the feet, step to where a push carries it, give up when no
   step can save it. Giving up is an event that starts a fall behaviour (catch the fall, roll up, high fall, stairs), then relax,
   then get up.
5. **A hit is two things**: a push on the body, and a behaviour that knows where it was hit (flinch, reach for it, buckle).
6. Fixed step of 1/60 s; the muscles' orders from one step drive the next.

## What we have (ENGINE.md "People")
Everything is drawn from poses, nothing is simulated. `Mover` finds recorded movement (motion matching), `Limbs` bends a pose
(whole-body IK), `Act` plans reaching, doors, climbing and jumping, `Soft` fades between sources carrying each bone's speed. The room
(`Stage`) is boxes answered by `ground`, `out`, `ahead`, `ray`; its things fall by a few lines of their own. A person is a circle of
0.24 m for walls. No physics library.

This is a better start than GTA IV had: the recorded pose is a wish for every joint at every moment. The muscles follow it, so the
person looks recorded while nothing disturbs them and physical the moment something does.

## The design
- **One body, always simulated.** No switch from "animated" to "ragdoll". What changes is how strong the muscles are and how much
  unseen help the hips get.
- **The pose is the wish.** `Mover` + `Limbs` + `Act` go on making a pose as today. `Body::wish(pose)` turns it into joint angles
  and speeds; the muscles pull there. The skin is drawn from the simulated body.
- **Help with a limit.** A force and a turning force on the hips pull towards the recorded hips, capped (about a third of body
  weight to start). Small bumps are absorbed, a real shove exceeds the cap and the person is on their own: balance takes over.
- **Behaviours** in `src/react/`, one file each, each owning a mask, with one place that decides who owns what (as `Act::owns`).
- **Physics library: Rapier** (as PLAN.md Milestone 2 names it) for bodies, shapes, contacts and joint limits. Muscles are our own
  turning forces (a damped spring solved with the step, 4 small steps per 1/60 s), not Rapier's motors, which are weak for ball
  joints. All of it sits behind `phys.rs`, so the solver can be changed without the behaviours knowing.
- Budget: PLAN.md leaves 1 ms for characters. One body is about 20 parts and should cost under 0.1 ms.

## Steps
Each ends in a film and numbers from a script in `out/bark`, like the moves before it.

### Where it stands (2026-12-19)
**Leash between animation and body (same day, 21:05).** Standing and awake, the walking animation was only drawn towards the body
softly, and not at all during catch steps, so with the body held up it walked on alone (3.5 m in a 1.2 s hold, 7.7 m at a run)
and the body was flung after it when it came free or went back to following. Now in `State::Up` the walker is never more than
0.28 m from the hips (`LEASH` in `after`): held back the same way, the gap stays at 0.34 to 0.48 m and she steadies where she is.
Tried only with a held push (`BODY_PUSH` with a duration), not with a limb caught on a thing, and not in the open window.

**After the other session's change (same day, 20:55).** It builds again with their `phys.rs`/`body.rs` (forearms touch the trunk
when fallen, new fall and catch rules) and the recorded get-ups play on top: shoves of 1800 N from front, back and side all end
"stands again (as recorded)". Both filmed shoves now leave her on her back, so only `move_getup_sit` was seen; the face-down way
(push onto hands and knees, then `move_getup_hands`) with its two late fixes is still unseen on this build. Seen and open: she
gets up where she lies without looking for room (under the door frame she stands up into its beam); with their rules a run into
the wall or a crate now ends on the feet or in catch steps, not in a fall; walking back through the door did not take the handle
a second time in one run. 13 room scripts: no fall, no wake.

**Recorded get-ups in (same day, 20:45).** The two Mixamo takes are packed by `tools/moves.py` (`mix:` source; a bone's parent is
taken from the model links, since a bone hangs on its skin too) as `move_getup_sit` (sitting with the legs out, to standing) and
`move_getup_hands` (crouched over the hands, to standing). `Body::getup` plays them on the body as on a puppet, blended in from
however they lie: on the back the first from its start at 1.5 times its speed (2.5 s); face down the made-up push onto hands and
knees for 1.3 s, then the second from frame 21 (1 s). Then "stands again (as recorded)". Filmed and working in the build of 20:35.
Written after that and NOT built: hands to the floor beside the head before the push (they folded onto the back), and the facing
of a take from where the hips' left is. Not built because somebody else was changing `phys.rs` (new `part`/`flex`/`lead`
arguments, TORSO and FOREARM groups, `self_hit`), `stage.rs` and `creator.rs` at 20:42 and `body.rs` did not fit it yet; I only
corrected `g.filters` to `g.filter` there. Snapshot of that moment: `backup/getup-2026-12-19-2045/`.

**Snapping, and recorded get-ups (same day, evening).** The user saw her snap in and out of the ragdoll when arms move fast or
she climbs. Found: the chest jolt rule read the animation's own starts and stops as blows (now only of an awake body); handed back
by act.rs after a climb or reach the body is put to sleep (`busy`); an arm is not let loose while the animation swings it faster
than 2 m/s, nor within 1.5 s of being taken back (`armrest`). The user put two Mixamo takes, `Standing Up.fbx` (1.65 s) and
`Standing Up (1).fbx` (6.07 s), into `../animations`; they were gone again from there minutes later (not by me). `tools/moves.py`
has a `mix:` source for such files now (untested: no file to run it on); still to do with them: pack as `move_getup_*`, play
through `rig.still` in `State::Rise` in place of the made-up poses. Open as well: the user finds the arms bend oddly in a fall;
not looked into, no picture of it yet.

**Getting up, and waking less easily (same day, last of all).** Getting up is a sequence of poses now, the helping hand carrying
hips and chest along it while arms and legs do their part on the floor (`State::Rise` in `before`): face down, hands beside the
shoulders, up onto hands and knees, rocked back over the feet into a squat; on the back, sat up with the knees drawn in and the
hands behind, then forward over the feet into the same squat; then straightened into the pose. 3.4 s, and the animation has them
again at once. It is still helped (not their own strength: that try stays behind `RISE_OWN`); the squat place is taken once, or
they slide after their own feet. The user found waking and falling too easy and the triggers buggy. Now: wake at 320 N (was 120)
and only from loose things (`phys::struck`: a wall does not strike); crash only at a run (pose over 3 m/s) and head on (walker
stopped by more than 0.45 of its speed) or 900 N from a loose thing; a fall only past 46 degrees of lean (was 36); an arm goes
loose only when pressed with 30 N; the animation's own jolts do not wake a sleeping body; one second after standing up or coming
steady nothing counts as a blow (she woke and fell again against the wall she had crashed into). Shoves of 500 and 800 N are
held from all four sides, 1200 N fells. Films `up0`, `up180`.

**Always on, doors, walls (same day, after that).** The user: the body is to be there at all times, not a mode. `stage.bodies` is on
by default (`--body 0` or `BODY=0` turns it off; T still toggles). Doors are never solid for a person: the leaf touches loose things
only, swings both ways (limits -1.75..1.75), and nobody presses E: walking towards it within 1.15 m the hand on that side takes the
handle (act.rs `auto`), presses it, the leaf swings away ahead of the body, and the hand lets go at 60 degrees or when the arm is
stretched. From either side, walking or running. E on the door still does the old push/pull. Walls: the walker was stopped by them
already; now `stage.bump` tells the body how fast it went in. Above 2 m/s (a run) that is a crash: every part keeps the speed the
walker lost (feet 35%, head all of it), the body hits the wall and falls, then gets up; slower it is stopped and at most wakes.
Films `door`, `wall`. 13 room scripts with the body on: no fall. Open: shins and feet of the animation still go through walls
(they do not tread while it runs); a run (pose over 2.05 m/s) into a loose thing that presses back with more than 260 N (a crate, not a can or the ball) is a crash as well: the body is let go with the speed of the pose and falls over it (film `crash`); the walker is kept 0.25 m out of crates now (act.rs, after the walls): walking, the crate is pushed along ahead at up to 1.1 m/s, at a run it sets `stage.bump` like a wall and she crashes; so the pose no longer stands in one. Cans and the ball do not keep the walker out; not tried in the open window.

**Physics only where it is needed (same day, last).** The user's wish, as in GTA: left alone the person is the animation and nothing
else (parts set to the pose every step, legs not treading). Physics takes over only what something happens to. An arm that touches
something is let go alone: it hangs on the shoulder, its muscles pull for the pose, half a second after the last touch it is blended
back. A shove (`BODY_PUSH`, N key) or more than 120 N pressing on trunk, head or legs wakes the whole body: then all of the balance
pass below applies (ankles, catch steps, fall, get-up). Standing slow for 0.6 s it is blended back into the animation over 0.4 s
("follows the animation again"). What act.rs handles (door, things in the hands, 1 s after) does not count as a touch. The re-homing
of feet by weight shift from the balance pass is gone again: the blend back does that now. Films: `balance`, `crates`, `arm`
(`bash out/bark/body.sh`). 13 room scripts: identical with the body off; with it on no fall, arms go loose at the door and on the
stairs. Not there yet: only arms go loose alone (not head, one leg or the upper body); the arm film was not checked picture by
picture; getting up from the floor by arms and legs was tried (`RISE_OWN`, face down: hands under the shoulders, push up, knees
under) and does not work yet: the arms slide out sideways and the chest is not lifted, so it is off and the hand still lifts them
into the crouch.

**Balance pass (same day, later).** Standing and walking the legs now carry all of the weight: the lift of the helping hand is off, a
foot the pose has set down grips, one it swings slides. Balance is the capture point (middle of the weight carried on by its speed)
against the ground the soles span: the ankles lean the body back while the point is over the soles; beyond that, after a blow, the body
takes its own catch steps (leg by two-bone reach, landing where the point will be, in line with the motion), stands on the feet as they
really are with hips and knees solved onto them, shifts its weight over one foot and brings the other back, then says "stands steady
again". Getting up, once crouched over both feet the hand lets go and the legs push the body up. Film: `out/phys/balance.mp4`
(`bash out/bark/body.sh balance`). Shoves of 150/300/500/800 N from four sides: 150 held by the ankles, 300 and 500 caught with steps
(one fall in eight), 800 caught three times of four. All 13 room scripts: identical with the body off, no unprovoked fall with it on.

What is still helped, plainly: a sideways hand on the hips (at most 0.16 of the weight after a blow, four times that undisturbed) and
an upright torque on hips and chest (`A_SIDE`, `A_TURN`, env, 0 switches them off: then it stands and takes catch steps but shuffles on
and usually goes down within some seconds). Running, sprinting and stairs are as before: weight carried, legs through the ground the
pose treads on (`A_UP`). From lying into the crouch the hand still lifts and rights the body; only the last part, crouch to standing,
is the legs' own. A sprint turned on the spot still throws it. Not tried in the open creator window.

In the creator's room, switched on with `--body 1`, the env `BODY`, or the T key (N shoves them). `body.rs` is the person, `phys.rs` the
world, `stage::live` the one step of both. Films: `out/phys/push.mp4`, `stairs.mp4`, `crates.mp4`, `carry.mp4`.

What is real now: 20 parts on joints with limits, a muscle on every joint that pulls for the pose, one helping hand on hips and chest in
place of a sense of balance. The body walks, runs and takes the stairs as the recordings do; things it runs into shove it and are shoved;
a shove makes it sway, step (the walking is told how fast the body really goes and finds the steps) or fall; falling it puts its arms
out, keeps its head up, rolls up when it turns fast; it lies limp, then gets up where it lies and walks on. What it carries weighs on
the hand and is let go in a fall. All 13 room scripts run with the body on and nobody falls unasked; with it off they print what they
printed before.

What is shallow or missing, plainly:
- While `act.rs` has the body (reaching, doors, climbing, jumps) the parts are set where the pose is. They still push things, and a hard
  shove (500 N and more) ends it in a fall, but hands do not hold by joints and a climb is not done by muscles (step 3, third box).
- Balance is a helping hand with a limit, firm until something from outside touches them, not ankles, hips and a capture point (step 4).
  Upright, the legs pass through floor and blocks (not through things): the pose puts the feet down, not friction.
- Getting up is a curl, a lift over the feet and a straightening, helped; no recorded get-up is used and nothing is pushed off (step 6).
- Not begun: brace, flinch with a hand to the place, hurt, hang (5); throw, kick, sit, lean, a second person, skin that gives (7).
- Step 8 waits for people in the forest at all (PLAN.md Milestone 2 and 3). Nothing of this is in the forest world.
- A forearm does not turn about its length (the elbow is a hinge), and weight comes from the volume of the parts only.
- What cost time, for whoever goes on: motors are judged against the part's own inertia, so each muscle is scaled by what hangs on it
  (`gain`); parts under 1.5 kg or easy to spin were flung apart under the body's weight, hence the floors in `World::part`; the pose pops
  where a move hands the body back, hence the one picture of waiting in `Body::before`.

### 1. A world that pushes back (`phys.rs`)
- [x] Rapier in the room: blocks fixed, things (`Item`) real bodies instead of `Stage::step`'s own falling, the door a hinge
- [x] `ground`, `out`, `ahead`, `ray` keep working (still worked out from the blocks, which are the same boxes the world holds)
- [x] Fixed step of 1/60 s for the room's bodies, drawing in between. People still step with the picture; that moves in step 3

**Done when** crates stack, topple and slide, and every script in `out/bark/all.sh` gives the numbers it gave before.
Done 2026-12-19: all 13 scripts print the same lines with and without it (same source), the door swings within 0.004 rad of before;
`out/bark/pile.sh` films the stack. Not looked at in the open window yet, only in films and scripts.

### 2. The body (`body.rs`)
- [x] 19 parts from the person's own bones: pelvis, 3 of the back, neck, head, and per side shoulder blade, upper arm, forearm,
      hand, thigh, shin, foot. Capsules sized from the skin that hangs on each bone, so every build the sliders make fits
- [x] Weight from volume and from the fat and muscle sliders; a heavy person is heavy
- [x] Joint limits in one table (measured ranges of people), cone and twist at balls, hinges at knee and elbow
- [x] Skin, soft tissue, hair and clothes drawn from the simulated bones (fingers, toes and face keep the pose's turns)

**Done when** a limp body thrown down the stairs comes to rest in a way no joint is broken, for 20 random builds.

### 3. Muscles: the recorded walk, physically
- [x] `Body::wish`: pose to joint angles and speeds; strength, damping and passive stiffness per joint
- [x] The capped help on the hips; feet get their grip from friction, not from being pinned
- [ ] `Act`'s reaching, doors and climbing run through the muscles; a hand holds a hold by a joint that breaks at a force

**Done when** walking, running and the whole of `all.sh` look as they do today, the person shoves crates aside by walking into
them, an arm is turned aside by a door frame, and a thrown crate makes them lurch.

### 4. Balance (`react/balance.rs`), the heart
- [ ] Centre of mass, its speed, the area the feet hold; where the body would come to rest (the capture point)
- [ ] Order of defence: ankles, then hips and arms swung against the fall, then a step to the capture point (leg by `Limbs::leg`),
      then several steps (a stagger)
- [x] Giving up: no step reaches, or the trunk is past about 50 degrees. Sends "fallen" with the way and speed
- [ ] The help on the hips fades to nothing while balance is fighting

**Done when** pushes of 100 to 600 N from 8 sides give, as they grow: a sway, one step, a stagger, a fall; and a push in the back
on the stairs ends at their foot.

### 5. Falling and being hit (`react/`)
- [x] `catch`: arms out to where the ground will be, elbows give, head kept off the floor
- [x] `roll`: chin in, knees up when turning fast; `high`: limbs wheel in the air, legs ready, roll on landing (joins the
      recorded roll when it lands on its feet)
- [ ] `brace`: hands up against a wall or a thing coming; `flinch`: away from a hit, hand to the place, eyes to the cause
- [x] `relax` when the body is still; hurt lowers strength per part (a hit leg limps and buckles)
- [ ] `hang`: a hand that has a ledge holds on while the body swings

**Done when** falls forward, back, sideways, off the 2 m ledge and down the stairs each look different twice in a row, the head
strikes the floor hard in fewer than 1 fall in 10, and no body ends in a knot.

### 6. Getting up
- [ ] Lying still for a moment: find the recorded get-up nearest to how they lie (the bank already marks `CLIP_GETUP`; more from
      the Quaternius library), muscles follow it with rising strength, `Soft` and `Mover::put` hand back to walking
- [ ] If it fails (a crate on the chest), try again, push the thing off, or crawl clear

**Done when** 50 falls in a row end with the person walking again without a visible jump.

### 7. Things with weight
- [ ] A carried thing hangs on the hand by a joint: a heavy crate bends the back, slows the walk and can pull them over
- [ ] Throw, kick, push and pull (the door by its lever, a crate by leaning), sit and lean on things, a hand on a rail
- [ ] Two people: bump shoulders, shove, hold, drag a limp body
- [ ] Skin answers touch: soft tissue pushed in by contacts (the "touch for soft tissue" of ENGINE.md)

**Done when** a film shows carrying, throwing, a shoving match and one person dragging another, with no hand through anything.

### 8. Into the world
- [ ] Land tiles, trunks, rocks and logs near each body as shapes (Milestone 2); far people go back to plain poses
- [ ] Slopes, mud and wet rock as friction; water as lift and drag; wind on a body in a storm

**Done when** somebody runs downhill, trips over a log, tumbles and gets up, at 60 fps.

### Done on 2026-12-24: the stumble
Films showed two things. Shoved sideways they ended in the splits: a standing leg aimed at wherever its foot had slid to, so nothing held the feet together. Now each foot has the place it came
down on (`stood`). And a body that is shoved takes the animation along with it, which was read as walking, so the feet were let go: `goes` asks the `Mover` instead.
At a jog or a run the legs went on as recorded, turned with the leaning body, and the feet trailed in the air. Now they stumble (`reel`, `lead`).
Shoves of 0.25 s on the chest (`moving_stumbles`): standing 400 N one step, 700 N up to four, 900 to 1100 N forward a fall; at a run 600 N a stumble of a second, 1000 N a fall.
Not done: tripping over something low (the foot does not catch yet), and no recorded stumble that may be sold was found (LAFAN1 has some, it may not).

### Later
- A small learned network for the hard cases (getting up from any knot, walking on rubble), trained in our own body and choosing
  among our behaviours, as Delirium's playroom does for getting up
- Muscles that tire; injuries that stay; animals on the same `Body`

## What "GTA level" takes
Steps 1 to 4 are engineering and give most of the feeling. Steps 5 to 7 are tuning: Rockstar's bodies look alive because each
behaviour was watched and adjusted for years. The technique is all here; the quality comes from filming every behaviour often and
fixing what looks wrong, which is how this project already works.
