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

**Never a story, only causes.** "Whoever falls from a roof fears heights" is a cause. "The roofer's wife leaves him after the fall" is a story, and has no place in a card. Stories come from
the cards meeting each other.

## The card
```json
{
  "job": "roofer",                      the name in the roster; the file has the same one, with - for spaces
  "titles": ["thatcher", "roofer"],     exactly as in the roster, with " at Hospital" and the like where it says so
  "about": "Keeps the rain out.",
  "years": 3,                           until somebody has mostly learnt it, 0.1 to 12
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
| `rate` | how often in a year, for each of them |
| `years` | `[from, until]`, 1 to 999; left out: always |
| `season` | `winter`, `spring`, `summer`, `autumn`; left out: any time |
| `more` | what makes it likelier or less likely, see below |
| `days`, `hands` | so many days' work for so many people (`hands` left out: 1) |
| `wait` | so many days until it is too late |
| `costs` | what it takes besides the work, in days' pay |
| `dues` | `true`: the place pays, nobody is too poor for it |
| `risk` | how often somebody of middling skill does it badly, 0 to 0.6. Skill, grief and weariness change it by themselves |
| `alone` | how likely people manage by themselves when nobody comes, 0 to 0.9 |
| `of` | what it has to do with; whoever fears that does not send for help |
| `says` | what it is in memory: "a pipe burst at home" |
| `done`, `bad`, `undone` | what comes of it |

### What can go wrong: `dangers`
`id`, `rate` (a year, for each who does the job), `years`, `season`, `more`, `says` ("fell from a roof") and `then`, what comes of it.

### What makes it likelier: `more`
`{ "if": "home.age", "from": 10, "to": 60, "times": 2.5 }`: at 10 years or less as often as `rate` says, at 60 or more 2.5 times as often, between them between. `from` may be the larger one.
Less than 1 makes it rarer; 0 makes it impossible, which is how one says "only for". Several are multiplied.

| facts | |
|---|---|
| `year` | 1 to 300 |
| `person.` | `age`, `woman` (0, 1), `purse` (in years' earnings; 3 is rich), `kids`, `alone` (0, 1), `lame` (0 to 1), `works` (0, 1), the traits `bold warm hard curious hot` (0 to 1), the feelings `grief joy fear anger pride shame weary` (0 to 1) |
| `home.` | `age` (years), `wear` (0 new to 1 a ruin), `people`, `children` |
| `place.` | `people`, `coast`, `river` (0, 1), `warm` (degrees, the mean of the year), `rain` (mm), `sick` (share who fell ill this year), `idle` (share without work), `hills`, `woods` (0 to 1) |
| `firm.` | `people`, `money`, `age` |
| `worker.` | `skill` (0 to 1), `years`; only in `dangers` and in what comes of something |

For a home `person` is who speaks for it, for a business who leads it. A place has no person.

### What comes of it
Each is one `{ }` with exactly one of these, and `who` it reaches: `client` (who had the problem), `family` (all at that home), `street` (up to six others of the place), `worker`, `kin`
(the worker's family), `mates` (up to six who work there), `boss`.

| | |
|---|---|
| `"feel": "fear", "by": 0.3, "of": "height"` | a feeling (`grief joy fear anger pride shame weary`), how strong (0.02 to 1), about what |
| `"hurt": [5, 30], "lasting": 0.1` | so many days without work; `lasting` stays for good (all of them added up, 0.5 is a cripple) |
| `"kill": "in a fall from a roof", "p": 0.05` | dies; the words go after "dies". `p` is needed, at most 0.6 |
| `"wear": 0.1` | on the home: worse, or better when less than 0. No `who` |
| `"pay": 3` | days' pay from the business of whoever did it; less than 0: to it. The usual price is paid anyway |
| `"tie": -0.3` | what the two think of each other, -1 to 1 |
| `"need": "doctor/broken bone"` | something for another job turns up, for that person. **This is how stories get long.** Only names from the roster. A card that is not there yet does no harm |
| `"learn": 0.05` | the job of that person, a step better |
| `"name": 0.04` | what is said about the worker: who is well spoken of is sent for first. No `who` |
| `"news": "The bell of {place} cracks.", "weight": 0.9` | for the history of the land: once in twelve years at most, only for what everybody would talk of. `{who}`, `{by}` (the worker), `{place}` |

All of them can have `p` (how likely), `more`, and `says` (how it is remembered, if not as the work says; `{by}` is the other one's name).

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
It checks the card, lives the 300 years with it in a folder of its own (about half a minute), says what is off, and prints what people went through because of the job. **Read those**, and believe
them or change the card. `worldsim tell <folder> stories` prints the longest chains.

## The plan: `docs/jobs/<job>.md`
One page, plain short sentences:
1. **The job**: what it is, early and late. What the world is like without it.
2. **What turns up**: each work, why, how often, and where the number comes from.
3. **What it does to people**: to those who are helped, to those who are not, to whoever does it.
4. **Threads**: which jobs it asks for, which ask for it, and why.
5. **Measured**: the numbers of `try_job.py`, and three of the lives it printed.
6. **In the game**: what one would see and hear on the street, by the hour, and what the job is good for once the dead walk. For later, nothing of it is built.
7. **What the rules cannot do yet**: what this job would need and a card cannot say. This decides what is built next, so be exact.
