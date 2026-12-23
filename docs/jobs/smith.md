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
- **wheel to bind**: firms with carts, 0.2 a year, until 199. Three shrink a red-hot tyre on.
- **gate and hinges**: each home, 0.06 a year, more if worn, less after 119.
- **tooth to draw**: each grown-up, 0.02 a year, more with age, until 119. Old prints show smiths doing this.

## 3. What it does to people
- **Done well:** a good name. Clients become friends waiting at the forge. The street watches a tyre go on.
- **Done badly:** the share breaks in the first furrow. A nail lames a horse. The tyre comes off on a hill.
  A tooth breaks in the jaw: fear of blood, fever, sometimes death.
- **Not done:** late sowing, credit at the store, a lame horse, pigs in a neighbour's beans, nights awake with a tooth.
- **The smith:** burns, a kick, a spark in the eye, an arm that gives out, a fire that takes roofs, waiting for harvest
  to be paid, shame over a lamed horse, now and then pride in a gate that holds.

## 4. Threads
Asks for: groom/sick horse, carter/wreck on the road, storekeeper/credit until payday, herdsman/stray cattle,
watchman/fire seen in time, mason/chimney to build, roofer/leaking roof. Until 90 healer/herb drink and
bonesetter/bone to set, from 90 doctor/high fever, burn and broken bone.
Asked by others for plough to mend, horse to shoe, gate and hinges.

## 5. Measured
`try_job.py`: nothing that has to be changed. Its two notes are meant: nobody does it in years 251 to 300, and
"person.age 16 to 12" keeps children from the pincers (the check only looks at grown-ups).
The tool gives shares only for years 251 to 300. For years 51 to 100 I counted with extra works in a throwaway copy:
- 22 smiths, 378 cases a year: plough 49, horse 177, wheel 37, gate 52, tooth 64.
- Well / badly / not: plough 81/9/10 %, horse 81/7/12, wheel 77/9/14, gate 87/7/6, tooth 80/10/10.
- Busy about 32 % of their days (my sum). About 0.1 dead a year, mostly of teeth.
- Per 100 smiths a year: 5 burns, 2 kicks, 2 sparks, 6 worn arms, 1 fire.

One smith to 130 to 150 people here. From memory, not checked: Britain about 1850 had one to some 200. A London table
has smiths a little above the average death rate (23 against 20 per 1000 men; seen in a search result only).
Here burns and kicks kill 1 or 2 in 1000 smiths a year.

- Yuri Zima: smith's mate at 16, takes over at 32, lames a horse at 43, dies of a kick at 48, leaves six children.
- Agneta Larsen: striker at 16, takes over when her father dies. Within three years she is kicked, drops the hammer
  in front of the whole forge and lames Aksel Haugen's horse.
- Alberto Torres: his own smithy for 28 years, one of the best. At 52 he cannot swing the hammer.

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
