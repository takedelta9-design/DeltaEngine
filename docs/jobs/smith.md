# Smith

## 1. The job
The smith mends what a place works with: ploughs, shoes, cart wheels, gates. With his pincers he also draws teeth.
There are smiths from year 1 to 119. Then the smithy is an ironworks and nobody is called smith, but things still break:
a metalworker, groom, joiner or mechanic helps, or nobody. Without a smith the plough stays broken, the horse goes lame,
the cart stands and a bad tooth poisons the blood.

## 2. What turns up
All rates are guesses. A smith also does the work of a mate or striker.
- **plough to mend**: each farm, 0.7 a year, spring, until 189. Four days for two.
- **horse to shoe**: farms, herds, carters, inns, 0.8 a year, until 209, rarer from 150. One case is a season's shoeing.
- **wheel to bind**: all who keep carts (farms, carters, mills, woodcutters, quarries, breweries, builders, stores), 0.2 a
  year, until 199. Three shrink a red-hot tyre on. The cart wheel is on this card alone; the striker helps at it.
- **gate and hinges**: each home, 0.06 a year, more if worn, less after 119.
- **tooth to draw**: each grown-up, 0.02 a year, more with age, until 119. Old prints show smiths doing this.

## 3. What it does to people
- **Done well:** a good name. Clients become friends waiting at the forge. The street watches a tyre go on.
- **Done badly:** the share breaks in the first furrow. A nail lames a horse. The tyre comes off on a hill.
  A tooth breaks in the jaw: fear of blood, fever, sometimes death.
- **Not done:** late sowing, credit at the store, a lame horse, pigs in a neighbour's beans, nights awake with a tooth.
- **The smith:** burns, a kick, a spark in the eye (one in five spoils the eye for good), an arm that gives out, a fire
  that takes roofs, waiting for harvest to be paid, shame over a lamed horse, now and then pride in a gate that holds.

## 4. Threads
Asks for: groom/sick horse, carter/wreck on the road, storekeeper/credit until payday, herdsman/stray cattle,
watchman/fire seen in time, mason/chimney to build, roofer/leaking roof. Until 90 healer/herb drink and
bonesetter/bone to set, from 90 doctor/high fever, burn and broken bone.
Asked by others for plough to mend, horse to shoe, gate and hinges (farmer, ploughman, herdsman, miller).

## 5. Measured
`try_job.py` with the smith's mate, striker, metalworker and plumber beside it: nothing that has to be changed. Its two
notes are meant: nobody does it in years 251 to 300, and "person.age 16 to 12" keeps children from the pincers (the
check only looks at grown-ups). The tool gives shares only for years 251 to 300. The numbers for other years come from a
copy of the program that prints every 50 years; it lives the same world.
- Years 51 to 100: 22 smiths, 368 cases a year: plough 45, horse 163, wheel 54, gate 47, tooth 59.
- Well / badly / by themselves or not: plough 88/9/4 %, horse 89/7/4, wheel 88/8/4, gate 91/7/2, tooth 85/10/5.
- Busy 32 % of their days. About 0.06 dead a year over years 1 to 119, mostly of teeth.
- Per 100 smiths a year: 5 burns, 2 kicks, 2 sparks, 1 or 2 worn arms, 1 fire.
- Lame (0.3 or more) among smiths over fifty, years 40 to 110: 28 in 100, badly (0.5) 3; of all that age 1. The sample is
  small. It was 71 and 36 before the arm and the eye were made gentler: nearly every smith also does the striker's or the
  mate's work and has their mishaps too.
- Years 151 to 200, no smith left: 56 ploughs, 380 horses, 107 wheels and 139 gates a year, nearly all done by a
  metalworker, 11 to 15 in 100 badly.

One smith to about 130 people here. From memory, not checked: Britain about 1850 had one to some 200. A London table
has smiths a little above the average death rate (23 against 20 per 1000 men; seen in a search result only).
Here burns and kicks kill about 1 in 1000 smiths a year.

- Walter Marsh, 62: working a horse on broken hooves.
- Amelia Soto, 13: watched Gaspar Santoro shrink a red-hot tyre onto a wheel.
- Callum Munro, 42: the pincers that broke the tooth off in the jaw.

## 6. In the game
At five the bellows, then the anvil. Forenoon: horses tied in the yard, owners talking. On tyre day an iron ring glows
outside, three drop it on the wheel, steam, children. Evening: sharpening, counting who owes. Night: the fire banked;
on a dry night, a spark. When the dead walk: spear points, door bars, hinges, shoes for the horses that get people away.
But the hammer is heard far off. A group must choose between iron and quiet, and someone has to fetch charcoal.

## 7. What the rules cannot do yet
1. **A job ends with its title.** Horses stay until 200, smiths end at 119. Needed: a late village smithy beside the
   ironworks, or a hand word `smith` there.
2. **No open bill.** A smith was paid after harvest or never. `pay` moves money at once, apart from the memory.
3. **No fact for the kind of firm.** A carter and an inn need shoeing equally often.
4. **Nothing reaches the harvest.** An unmended plough cannot make a farm earn less or a field bear less.
5. **Fire stays at home.** `wear` hits only the client's or worker's own home, or `all`, not the neighbour's.
6. **Tools do not travel.** A badly forged axe cannot raise the woodcutter's danger.
7. **`done` also runs when people managed alone.** Then `{by}` reads "somebody"; `worker.skill` in `more` hides it.
8. **Teeth after 119** belong to nobody in the roster.
9. **Two cards, one man.** A smith who also strikes or is mate gets both cards' mishaps: two kinds of worn arm, two
   kicks, two sparks. Needed: a fact `worker.boss`, or dangers for the first card only.
