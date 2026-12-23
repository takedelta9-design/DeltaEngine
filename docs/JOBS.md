# Jobs: how to write a card

A job is one file, `worldsim/jobs/<job>.json`, and one plan, `docs/jobs/<job>.md`. No code. The program picks up every card in the folder. `docs/jobs/roster.json` lists all 118 jobs that
stand behind the 144 titles of the game: the file name, the titles, the first year, what others may ask of it (`works`), and what it is about. `worldsim/jobs/plumber.json` is the example.

## What a card is for
Without a plumber a pipe still bursts. It is the world that has the problem, and the job is whoever can help. So a card says:
1. **what turns up** in the world, to whom, and what makes it likelier (`works`),
2. **what comes of it** when it is done well (`done`), badly (`bad`) or not at all (`undone`),
3. **what can happen to whoever does it** (`dangers`).

The rest is done by the rules everybody shares (`worldsim/src/people/lives.rs`). They find a real person nearby who knows how and has time, they take the money, they make people better at what
they do, and they keep what was strong enough as a memory that changes how somebody leads, works, marries and chooses.

**One trouble belongs to one card.** Before anything else, look in the roster for who else could have the same trouble.
- The one who does it in the old days has it until the year the other begins (`year` in the roster), then the other: fevers are the healer's until 90 and the doctor's from 90 on, set with
  `years` or `more`. `until` in the roster is the last year somebody still has the title. So your works begin with your own `year`, unless nobody in the roster had them before.
- What follows from yours and is another's work, you ask for with `need`, and leave to them what comes of it. **Whoever is hurt and sent to the doctor or the bonesetter gets no `hurt` from you**:
  the days in bed and what stays come from there, or they count twice. `hurt` is for what needs nobody. `kill` in your card is for who dies on the spot.

**Never a story, only causes.** "Whoever falls from a roof fears heights" is a cause. "The roofer's wife leaves him after the fall" is a story, and has no place in a card. Stories come from
the cards meeting each other.

## The card
```json
{
  "job": "roofer",                      the name in the roster; the file has the same one, with - for spaces
  "titles": ["thatcher", "roofer"],     exactly as in the roster, with " at Hospital" and the like where it says so
  "about": "Keeps the rain out.",
  "years": 3,                           until somebody has mostly learnt it, 0.1 to 12
  "age": 0,                             nobody younger is taken on (18 for a watchman); [12, 16]: nobody older either. Leaders are heirs and can be younger
  "grows": ["smith", 4],                left out for most. After four years they do that job at the same business: for whoever is only learning
  "taught": false,                      true: hardly to be learnt without somebody who can
  "near": ["carpenter"],                who does it, half as well, when there is nobody
  "draw": { "bold": 0.5, "hard": 0.3 }, who likes it, -1 to 1 each: bold, warm, hard, curious, hot
  "hours": [7, 17],                     up to 36, for nights: [22, 30]
  "of": ["height", "tools"],            what it has to do with. Whoever fears that stays away from the job
  "works": [ ... ],
  "dangers": [ ... ]
}
```
(The words behind the lines are only here; a card is plain JSON without comments.)

### Something that turns up: `works`
| word | what it means |
|---|---|
| `id` | what it is called, from the side of whoever has it: "burst pipe". Those in the roster have to be there, others may be added |
| `to` | whom it happens to: `person`, `home`, `firm` (a business of any kind) or `place` (the whole town or village) |
| `rate` | how often in a year, for each of them. 0: only when a `need` asks for it |
| `when` | **what really happens and starts it**: `birth`, `wedding`, `death`, `violent death` (accident, drowning, fire), `new home` (a house was built), `moving in`, `new business`, `broke`, `out of work` (let go, sent away or closed down, and nothing new found by the new year), `illness` (somebody caught what is going round). `rate` is then the chance that it does (1: each time), and there is no `season`. Use this instead of guessing from joy or grief. See below |
| `years` | `[from, until]`, 1 to 999; left out: always. Holds for a `need` too: who asks before or after gets nothing, so nobody has to know the years of others |
| `season` | `winter`, `spring`, `summer`, `autumn`; left out: any time |
| `more` | what makes it likelier or less likely, see below |
| `risk_more`, `days_more`, `costs_more` | the same for `risk`, `days` and `costs`: `"risk_more": [{ "if": "worker.age", "from": 55, "to": 70, "times": 2 }]`. `risk_more` knows `worker.`, the other two do not |
| `days`, `hands` | so many days' work for so many people (`hands` left out: 1) |
| `wait` | so many days until it is too late |
| `costs` | what it takes besides the work, in days' pay |
| `dues` | `true`: the place pays, nobody is too poor for it. What happens to a `firm` needs no `dues`: its own people see to it first, whoever leads it among them, the business pays out of what it runs on, and only one that is nearly broke goes without |
| `urgent` | `true`: whoever can comes at once and leaves everything else, even orders they have. For life and death only |
| `near` | who else can do this one, half as well (left out: as the card says) |
| `at` | `["Mine"]` (also for who asks with `need`): only where there is such a business, and for `firm` only in those; the kinds are below |
| `around` | `true`: `at` is good for the places around as well, within a day's way: a village without a hospital has the one in town |
| `risk` | how often somebody of middling skill does it badly, 0 to 0.6. Skill, grief and weariness change it by themselves |
| `alone` | how likely people manage by themselves when nobody comes, 0 to 0.9 |
| `of` | what it has to do with; whoever fears that does not send for help |
| `says` | what it is in memory: "a pipe burst at home" |
| `done`, `bad`, `undone` | what comes of it |

The kinds of business for `at` (old and new name of the same one, either will do): Farm, Herds/Stock farm, Fishing boats/Fishery, Woodcutters/Forestry, Quarry, Mine, Coal pit/Colliery, Mill and bakery/Bakery, Weavers/Cloth mill, Smithy/Ironworks, Joinery/Furniture works, Brewery, Engine works/Machine works, Apothecary/Pharmacy, Store/Shop, Inn/Restaurant, Healer's house/Doctor's practice, Hospital, School, Builders, Carters/Haulage, Counting house/Office, Garage, Power station, Village hall/Town hall.

**What starts it, and who is who:**

| `when` | client | `other`, and `{other}` in `says` |
|---|---|---|
| `birth` | the mother, or the father if she died | the child |
| `wedding` | one of the two | the other one |
| `death`, `violent death` | who was closest and is alive | the dead: "needed a coffin for {other}". Nothing can reach them any more |
| `new home`, `moving in` | who speaks for the home | |
| `new business`, `broke` | who leads it or led it | |
| `out of work` | who has none | |
| `illness` | who is ill. Whether they die is settled already, a card cannot save them | |

Of all that happens, at the end of the 300 years: 730 births, 430 deaths, 40 of them violent, 310 weddings, 520 new homes, 40 new businesses, 15 that go broke, 400 to 2,500 ill in a year.

### What can go wrong: `dangers`
`id`, `rate` (a year, for each who does the job), `years`, `season`, `more`, `of` (left out: the first one of the card; a death by dust should not leave a family afraid of heights), `says` ("fell from a roof") and `then`, what comes of it.

### What makes it likelier: `more`
`{ "if": "home.age", "from": 10, "to": 60, "times": 2.5 }`: at 10 years or less as often as `rate` says, at 60 or more 2.5 times as often, between them between. `from` may be the larger one.
Less than 1 makes it rarer; 0 makes it impossible, which is how one says "only for". Several are multiplied.
Only before the year 90: `{ "if": "year", "from": 89, "to": 91, "times": 0 }`. Only from then on: `{ "if": "year", "from": 91, "to": 89, "times": 0 }`.

| facts | |
|---|---|
| `year` | 1 to 300 |
| `person.` | `age`, `woman` (0, 1), `purse` (in years' earnings; 3 is rich), `kids`, `alone` (0, 1), `lame` (0 to 1), `works` (0, 1), the traits `bold warm hard curious hot` (0 to 1), the feelings `grief joy fear anger pride shame weary` (0 to 1) |
| `home.` | `age` (years), `wear` (0 new to 1 a ruin), `people`, `children` |
| `place.` | `people`, `coast`, `river` (0, 1), `warm` (degrees, the mean of the year), `rain` (mm), `sick` (share who fell ill this year), `idle` (share without work), `hills`, `woods` (0 to 1) |
| `firm.` | `people`, `money`, `age` |
| `worker.` | `skill` (0 to 1), `years`; only in `dangers` and in what comes of something |
| `worker.boss`, `worker.name` | 1: leads the business; what is said about them, -1 to 1. Where `worker.` holds |
| `worker.age`, `worker.hot`, `other.age`, ... | **all that `person.` has can be asked of the worker and of the other one**: `other.woman`, `other.purse`, `worker.grief`. `other.` in what comes of something, and in the `more` of a work with `when` |
| `other.dead`, `other.violent` | 1: the other one is dead; and died by accident, drowning or fire |
| `other.tie`, `worker.tie` | what whoever has the problem thinks of the two, -1 to 1 |
| `person.is/miner`, `firm.is/Mine`, `place.has/Mine` | 1: does that job (also `who.is/`, `worker.is/`, `other.is/`); is that kind of business; has one |
| `case.came`, `case.hands` | 1: somebody came; how many did it together |
| `place.harvest` | of this year: 0.9 to 1.12, and 0.45 to 0.65 where it failed, about one year in thirty |
| `place.frost`, `place.gales` | how hard this winter was and how stormy this year, 0 to 1, evenly spread: above 0.9 is one year in ten. **The same for a whole region and for every card**, so a hard winter loads roofer, plumber and doctor together |
| `place.job/watchman` | how many of a job there are in the place: `{ "if": "place.job/watchman", "from": 0, "to": 2, "times": 0.5 }` is how a watch prevents thefts |
| `home.mark/water` | 1 while it is marked so, else 0. Also `person.mark/`, `who.mark/`, `who.home.mark/`, `worker.mark/`, `other.mark/`, `place.mark/`, `firm.mark/`. See `mark` |
| `who.` | all that `person.` has, of whoever this effect reaches, and `who.client`, `who.worker` (1: it is the one who had the problem; who did it); only in what comes of something |
| `case.dead` | how many have died in this very case, by the effects above this one: `{ "if": "case.dead", "from": 1, "to": 0, "times": 0 }` is "only if somebody died" |

For a home `person` is who speaks for it, for a business who leads it. A place has no person.

**Which values there really are.** A range nobody is in does nothing, and four of four first cards had one. Of 100, so many are at or below:

| | 1 | 10 | 50 | 90 | 99 |
|---|---|---|---|---|---|
| `person.age` | 19.3 | 23 | 43 | 71 | 87 |
| `person.purse` | 0.27 | 0.52 | 1.73 | 7.5 | 26 |
| `person.kids` | 0 | 0 | 2 | 4.0 | 6.0 |
| `person.lame` | 0 | 0 | 0 | 0.08 | 0.22 |
| `person.bold` | 0 | 0.13 | 0.45 | 0.77 | 1 |
| `person.warm` | 0 | 0.13 | 0.45 | 0.77 | 1 |
| `person.hard` | 0 | 0.13 | 0.45 | 0.77 | 0.97 |
| `person.curious` | 0 | 0.13 | 0.45 | 0.74 | 0.97 |
| `person.hot` | 0 | 0.13 | 0.45 | 0.74 | 0.97 |
| `person.grief` | 0 | 0 | 0 | 0.32 | 0.81 |
| `person.joy` | 0 | 0 | 0 | 0.38 | 0.61 |
| `person.fear` | 0 | 0 | 0 | 0.08 | 0.33 |
| `person.anger` | 0 | 0 | 0 | 0 | 0.22 |
| `person.pride` | 0 | 0 | 0 | 0 | 0.15 |
| `person.shame` | 0 | 0 | 0 | 0 | 0.17 |
| `person.weary` | 0 | 0 | 0 | 0 | 0.14 |
| `home.age` | 0.31 | 3.3 | 21 | 47 | 80 |
| `home.wear` | 0.01 | 0.02 | 0.11 | 0.3 | 0.63 |
| `home.people` | 1 | 2 | 3.0 | 6.0 | 15.0 |
| `home.children` | 0 | 0 | 0 | 3.0 | 5.0 |
| `place.people` | 20 | 36 | 74 | 360 | 1099 |
| `place.warm` | 4.2 | 10.8 | 23 | 26 | 27 |
| `place.rain` | 433 | 569 | 1240 | 3997 | 4466 |
| `place.idle` | 0 | 0 | 0 | 0.01 | 0.05 |
| `place.hills` | 0 | 0 | 0.05 | 0.14 | 0.16 |
| `place.woods` | 0 | 0 | 0.54 | 1 | 1 |
| `firm.people` | 1 | 1 | 3.0 | 10.0 | 35 |
| `firm.money` | -1.86 | -0.79 | 0.69 | 8.2 | 50 |
| `firm.age` | 0.57 | 8.1 | 59 | 160 | 255 |
| `worker.skill` | 0 | 0.3 | 0.61 | 0.96 | 1 |
| `worker.years` | 0 | 2 | 11.0 | 34 | 48 |

Of 100 places 93 have nobody ill in a year; in an outbreak it is a tenth to a half of them.

### What comes of it
Each is one `{ }` with exactly one of these, and `who` it reaches:

| `who` | |
|---|---|
| `client` | who had the problem. Not when it happens to a place |
| `family` | all at that home, the client too (`who.client` tells them apart). Not when it happens to a place |
| `other` | one other grown-up of the place, the same one through the whole case; every second time somebody there is something with already, good or bad. This is how quarrels go on and friends turn up. A `tie` with `who: "other"` is between them and the client |
| `street` | up to six others of the place, children too |
| `all` | everybody of the place, each with the chance `share` (needed, 0.0001 to 1). For a `wear` or a `need` that is a home's: every home. A gale: `"need": "roofer/storm took the roof", "who": "all", "share": 0.06` |
| `worker`, `kin`, `mates`, `boss` | who did it, their family, up to six who work there, who leads the business. Not in `undone`: nobody came. They are reached after the worker has died, too |
| `staff` | everybody at the business that has the problem, but for its leader, each with the chance `share` (left out: 1). Also in `undone`. For what happens to a `firm` |
| `relatives` | partner, children, parents, brothers and sisters of the client, **wherever they live** |
| `bereaved` | the same of everybody who has died in this very case, by a `kill` above this one: "never forgave {by}" |
| `crew` | those who did it together with the worker (`hands`); in a danger up to six who do the same job there: whoever is on the same boat, not whoever mends nets ashore |

| | |
|---|---|
| `"feel": "fear", "by": 0.3, "of": "height"` | a feeling (`grief joy fear anger pride shame weary`), how strong (0.02 to 1), about what |
| `"hurt": [5, 30], "lasting": 0.1` | so many days in bed; `lasting` stays for good (all of them added up, 0.5 is a cripple), less than 0 makes better, down to -0.5 |
| `"kill": "in a fall from a roof", "p": 0.05` | dies; the words go after "dies". `p` is needed, at most 0.6. **`"cause"`**: `accident`, `illness`, `childbed`, `heart`, `drowned`, `fire`, `hunger`. Left out, it goes by what the work or danger has to do with: `sickness`, `medicine`, `doctor`, `cold` or `food` is an illness, `birth` childbed, `fire`, `water`, else an accident. Only accident, drowned and fire are a `violent death` and bring the constable. A lung full of dust is an illness |
| `"wear": 0.1` | on the home: worse, or better when less than 0. No `who` |
| `"pay": 3` | days' pay from the business of whoever did it; less than 0: to it. The usual price is paid anyway |
| `"tie": -0.3` | what the two think of each other, -1 to 1: whoever it reaches and the worker. With `"to"` (`client`, `worker`, `other`, `boss`) between those it reaches and that one, which is how something in `undone` comes between client and other |
| `"purse": -5` | days' pay out of the own purse of whoever it reaches, or into it; never more than there is. With `"to": "other"` the other one gets it, or gives it: a theft, a bet, a tip |
| `"leave": "sacked"` | loses the work: `sacked` is sent away, not taken on there again for six years, and remembers it with `says`; `quits` goes of their own accord. The owner of a business cannot be sacked, whoever leads what belongs to all can |
| `"fewer": 0.3` | their business lets this share of its people go, the last who came first |
| `"shut": 20` | their business stands still for so many days: nobody there can be sent for, wages are lost and the till pays for it |
| `"need": "doctor/broken bone"` | something for another job turns up, for that person. **This is how stories get long.** Only names from the roster. A card that is not there yet does no harm. Without `who` it is for the place, and the place pays. `"after": [300, 900]` is how many days later (left out: 1 to 5, at most 14600, forty years): an old break that aches, a roof laid badly that leaks in the third winter. `other` goes along, so a quarrel stays between the same two; `"with": "worker"` takes the worker along as the other one instead (or `client`, `boss`; `nobody`). **`"same": true`: whoever did this one is sent for again**, if they still can: the roof that leaks comes back to the roofer who laid it |
| `"till": -40` | days' pay out of the till of their business, or into it; nobody gets it: a dead herd, a burnt store. Who loses more than they earn goes broke by the rules of the market. A business is given up when it is about 200 days' pay in debt, and 140 more for each who works there |
| `"ease": "grief", "by": 0.2` | a feeling gets weaker, all memories of that kind: somebody to listen |
| `"mark": "water", "on": "home", "for": 50` | stays true for so many years (left out: for good; 0: not any more). `on`: `home` (left out), `person`, `place`, `firm`. This is how something is done only once: `"more": [{ "if": "home.mark/water", "from": 0, "to": 1, "times": 0 }]` |
| `"learn": 0.05` | the job of that person, a step better |
| `"name": 0.04` | what is said about the worker: who is well spoken of is sent for first. No `who` |
| `"news": "The bell of {place} cracks.", "weight": 0.9` | for the history of the land: once in twelve years at most, only for what everybody would talk of. `{who}`, `{by}` (the worker), `{place}` |

All of them can have `p` (how likely), `more`, and `says` (how it is remembered, if not as the work says; `{by}` is the name of who did it, or of the client for who did it, `{other}` that of
the other one, `{client}` that of the client; two of them in one line at most). A memory with a name in it is left out where there is nobody to name: nobody came, or it would be one's own name.

**What belongs together.** `"so": true` goes on from the effect above: without `who` it reaches the very same people the one above did reach, with a `who` it reaches those, but only if the one above came
about. `"else": true` is the opposite: those it missed, or only if it did not come about. Several can follow one after the other, all go on from the last one that stands by itself.
**For more than one step**, give an effect a name with `"call": "hurt"`, and go on from it with `"so": "hurt"` or `"else": "hurt"` anywhere below; that one can have a name as well. A `need` that nobody can be
asked for in these years has not come about.
```json
{ "kill": "in a fall from a roof", "who": "worker", "p": 0.05 },
{ "feel": "shame", "by": 0.4, "of": "work", "who": "boss", "so": true, "says": "sent {by} up in the rain" },
{ "need": "doctor/broken bone", "else": true }
```
Either dead, and the master has it on his conscience, or alive and with a broken bone. Never both.
```json
{ "hurt": [10, 40], "who": "client", "p": 0.3, "call": "ill of it" },
{ "kill": "of bad meat", "cause": "illness", "who": "client", "p": 0.1, "so": "ill of it", "call": "dead of it" },
{ "leave": "sacked", "who": "worker", "p": 0.5, "so": "dead of it", "says": "was sent away after what {client} had eaten" },
{ "feel": "anger", "by": 0.4, "of": "food", "who": "bereaved", "so": "dead of it", "says": "never forgave {by} the death of {client}" }
```

**Marks others use too:** on a home `water`, `gas`, `power`, `telephone`; on a person `drinks`; on a place `bridge`, `street lights`. Any other word is your own.

**`p` and `more` are thrown for each who is reached**, not once for all: `mates` with `p` 0.03 is each of six with 3 in 100. They are gone through from top to bottom, so put `kill` first: who is
dead gets no crutches. Children under four remember nothing.

**Things** that can be feared, liked or worked with: water, fire, height, dark, machine, blade, animal, dog, horse, cattle, wolf, sea, river, storm, cold, sickness, blood, doctor, medicine, crowd,
stranger, night, road, mine, gas, power, drink, debt, law, school, faith, child, birth, grave, forest, gun, house, noise, food, money, work, family, tools, poison.

## How strong
Somebody keeps eight memories. What is small and frequent pushes out what matters, so most of what goes well leaves none: a `tie` or a `name` is enough.

| `by` | |
|---|---|
| none | everyday |
| 0.03 to 0.08 | talked about at supper |
| 0.1 to 0.2 | still known next year |
| 0.3 to 0.5 | changes what they do for years |
| 0.6 to 0.9 | a life before and one after it |

Losing a partner is 0.85, a child 0.9, getting married 0.55; the rules do these by themselves, also after a `kill`. Do not add grief for a death.

## What is right
Rates come from what is known about the real trade: how many homes or people one of them looked after, how often things broke, how many were hurt or killed a year, then and now. Give the numbers
and where they come from in the plan; say so where it is a guess. 50,000 people, 18,000 homes and 4,800 businesses live in the land at the end, 190 places.

- **It has to matter.** If the job were gone, something in the world has to be worse, and the plan says what.
- **Both sides.** Something for whoever is helped and something for whoever does it.
- **Early and late.** Many jobs change with the years: horses, then machines. Use `years` and `more` with `year`.
- **At least two threads to other jobs** by `need`, or because others ask for yours.
- At most 6 works and 5 dangers. At most 12,000 cases a year: what happens daily is one case for a week, a season or a year.
- No sexual content, no cruelty to children, no real people, no real brands. Violence only as a fact, never drawn out.
- `says` are a few plain words that go on from a name: "a pipe burst at home", "fell from a roof". No full stop.

## Trying it
```
cargo build --release --manifest-path worldsim/Cargo.toml
python3 worldsim/try_job.py roofer --world <folder of a world>
```
It checks the card, says which ranges hardly ever matter, lives the 300 years with it in a folder of its own (about half a minute), says what is off, and prints what people went through because of the job. **Read those**, and believe
them or change the card. The lines with `=` are the years from 1, 51, 101 ... on, for the early times. `worldsim tell <folder> stories` prints the longest chains.

## The plan: `docs/jobs/<job>.md`
One page, plain short sentences:
1. **The job**: what it is, early and late. What the world is like without it.
2. **What turns up**: each work, why, how often, and where the number comes from.
3. **What it does to people**: to those who are helped, to those who are not, to whoever does it.
4. **Threads**: which jobs it asks for, which ask for it, and why.
5. **Measured**: the numbers of `try_job.py`, and three of the lives it printed.
6. **In the game**: what one would see and hear on the street, by the hour, and what the job is good for once the dead walk. For later, nothing of it is built.
7. **What the rules cannot do yet**: what this job would need and a card cannot say. This decides what is built next, so be exact.
