# Miller's hand (years 1 to 129)

## 1. The job
Carries the sacks up to the hopper and the flour down again, and re-cuts the millstones when they wear smooth. The old English sack of flour was 280 pounds (127 kg). Early it is all backs, ladders and a rope hoist. It ends when the mill becomes a bakery in year 130. Without the hand the miller carries alone, grain stands wet in the yard, the meal is coarse, a frozen wheel stays frozen and the old drag their own sacks home.

## 2. What turns up
All rates are guesses. I found no count of hurt or killed mill men.
- **sacks to carry** (mill, about 4 a year, more after a good harvest): the daily work, one case for a load of carting.
- **millstone to dress** (mill, 2 a year, and when the miller asks): furrows wear and need cutting. Real intervals depend on how much was ground.
- **wheel frozen fast** (mill, hard winters, cold places with a river): the hand breaks the ice off.
- **flour to the door** (home, rare, mostly old or lame people): the sack they cannot fetch.
- **Dangers:** the back gives way; a rupture; a fall on the mill ladder; the miller's itch (flour mites); caught taking flour (poor, many children, failed harvest, never the master).

## 3. What it does to people
- **Helped:** flour arrives. The old get a talk and grieve a little less. Somebody at the door may find them ill and send for help.
- **Not helped:** coarse meal, grit that breaks a tooth, no bread, a sack dragged home and a week in bed.
- **The hand:** the back first. Then shame at being told to leave full sacks to the young, or a truss and fear of work. Pride for a sack-lifting feat (only under 45, and it can cost the back), for keen stones, for the blue specks of steel under the skin that marked a dresser. Stone grit in the lungs after years of dressing. People are met at the mill door.
- **Others:** now and then a sack falls from the hoist on somebody below. The hand does not forget it.

## 4. Threads
- **Asks:** miller/dust fire and stonecutter/mill stone (badly cut stones), baker/no bread, smith/gate and hinges (wheel iron), bonesetter or doctor (ladder, runner stone), healer or doctor (chill, cough, the old found ill), head physician (rupture), apothecary (itch), storekeeper/credit (laid up), police/brawl (the robbed customer), innkeeper.
- **Asked by:** the miller, who dozed while the stones ran empty, asks for a new dressing. The miller also takes the hand as second best for grinding.

## 5. Measured
`try_job.py` passes: "nothing that has to be changed".
- People: 21 in years 1 to 50, 58 in 51 to 100, 63 in 101 to 150. That last figure and the yearly counts average 50 years, but the job lasts 29 of them: while it exists there are about 110.
- Busy 55 % of their days (61 % beside the other finished cards). Sacks 262 a year (93 % well, 2 % not done), stones 79, door 14, wheel 5.
- A year, of 100 hands: back 5.5, itch 5.9, ladder 0.9, caught with flour 0.9, rupture 0.7. About 14 dead in 129 years, some of them customers under the hoist.
- Two "to look at" lines remain (`person.lame`, `person.weary`). Alone, nobody is lame or tired. Beside the other cards both lines are gone.

Lives it printed:
- "Johanna Lund, 56: was told to leave the full sacks to younger ones. Behind it: felt the back give way under a sack."
- "Jack Gale, 68: heard what had been coming home in Luke Gale's pockets. Behind it: Luke Gale, was caught with flour scooped out of other people's sacks."
- With the other cards: "Zora Stanek, 16: weeks in a chair waiting for a bone to knit. Behind it: broke a bone; and behind that: went down the mill ladder with a sack on top."

## 6. In the game
From five the hoist creaks and carts queue at the mill. All day a white figure climbs the ladder bent under a sack. After harvest the lamp burns late. On dressing days the stones are up and one hears the tap of the steel bill. In the evening the hand takes a sack on a barrow to an old woman's door. Once the dead walk: a strong carrier who knows every store loft, what grain weighs, and can keep a mill turning. Nothing of this is built.

## 7. What the rules cannot do yet
1. Nobody under 16 is hired (`work.rs`). "Carries sacks from childhood on" cannot be told. A higher rate for backs under 22 stands in.
2. A `need` raised for a third person from a business's case makes the leader the `other`. A flour theft inside "sacks to carry" would have made the miller the thief, so it is a danger. A `need` should be able to say who the other is.
3. When a third person dies (under the hoist), nothing reaches their family: no anger at the mill.
4. No fact for how much somebody carried this year. The back should go after a heavy one.
5. A card cannot move somebody to lighter work, let them be let go, or send a journeyman on to the next mill.
