# Daily life

The books (`docs/LIVES.md`) know what becomes of a person: birth, work, marriage, illness, death. This part knows what they do at 7:40 in the kitchen,
and why. Nobody follows a script. Everybody has needs, a character, habits, a home with things in it and a clock on the wall, and what they do next is
whatever is worth most to them right now. What a thing in the home is good for stands on a card, a small text file. A new card is a new thing people can
do, and needs no code.

    worldsim live <folder of a world> <person: number or name> [days] [all]     a week of somebody, told with reasons; `all`: of the whole household
    worldsim live <folder of a world> count [households] [days]                 how the days of many come out, in numbers

`LIFE=<folder with cards>` in front of it takes the cards from there instead of those built into the program: change a card, run it again, read the days.

## How somebody decides

There are eight needs, from 1 (all is well) to 0 (as bad as it gets): `food`, `sleep`, `toilet`, `wash`, `company`, `fun`, `comfort`, `quiet`. They fall
by themselves, each at its own pace and a little differently in everybody. The last third hurts far more than the first: a hole of 0.8 is not twice but
nearly five times as bad as one of 0.4. That is why people nibble when they feel like it and drop everything when they must.

Whenever somebody has finished with something, everything there is to do at home and in town is weighed:

    worth = what it does for their needs, as those will stand at the next chance to see to them
          + what it does for the home (a full sink bothers whoever is orderly, and more so whoever's turn it is)
          + how much they like doing it, less if they have just done it
          + whether it is due again, and whether they always do it at this hour
          + whether somebody is doing it already whom they could join
          - what it costs, and more so for the poor
    then times how well the hour suits, and all of it divided by the time it takes, with the way there and back

The highest wins, with a little luck in it. "At the next chance" is the look ahead: whoever has to leave in an hour judges hunger by how it will be at
the break, and whoever goes to bed soon judges the bladder by the morning. Nothing is begun that does not fit in before they have to go. Work, once it is
time, is not weighed at all. Bedtime comes from their own rhythm and from when they have to get up.

Whatever cannot wait interrupts: a full bladder in the middle of a film. Then the film goes on. Being called to dinner does the same.

Moods have causes. A cause is worth so much and fades: half of it is gone after so many hours. Whoever slept badly, burnt the dinner and then won at
cards is in the mood that is the sum of it, and can say why.

## A card

One file for each thing or place in `worldsim/life/`, called like the thing, with `-` for spaces. This is the whole of `kettle.json`:

```json
{
  "thing": "kettle", "looks": "kettle", "room": "kitchen", "about": "Tea, at any time of the day.",
  "price": 5, "lasts": 7, "breaks": 0.05,
  "offers": [
    {
      "id": "cup of tea", "says": "makes a cup of tea and sits down with it", "counts": "rest", "takes": [10, 20], "hours": [[5, 23]],
      "gives": { "comfort": 0.18, "toilet": -0.15 }, "joy": 0.3, "home": { "dishes": 0.3 }, "every": 16, "urge": 0.1, "join": 3,
      "more": [{ "if": "warm", "from": 22, "to": 5, "times": 1.6 }, { "if": "person.mood", "from": 0, "to": -0.3, "times": 1.5 }]
    }
  ]
}
```

### The thing

| word | meaning | if it is missing |
| --- | --- | --- |
| `thing` or `place` | what it is called. A thing stands in a home, a place is somewhere in town | one of the two is needed |
| `about` | a sentence for whoever reads the cards | needed |
| `looks` | which model it is drawn with | needed for a thing |
| `room` | `kitchen`, `bath`, `living`, `bedroom`, `nursery`, `hall`, `balcony`. No such room in a home: no such thing (what belongs in a bedroom goes into the one room there is) | needed for a thing |
| `each` | how many: one for the `home`, or one for each `bedroom`, `person`, `pair` (couple), `single` (person without one), `bath`, `child` | `home` |
| `shares` | which part of the homes has one, 0 to 1 | all |
| `from` | only homes that are at least so well off, 0 to 1. One in ten is below 0.2, half of all are below about 0.45, one in ten is above 0.65 | 0 |
| `love` | who has one more often: a character, see `draw` | nobody |
| `price`, `lasts`, `breaks` | crowns (a month's pay is about 500, a loaf 2); years; how often in a year it breaks | the first two are needed |
| `missed` | how much it is missed while it is broken. 0.5: whoever can does it themselves some time; 2.5 (a fridge): most have somebody come for 9 crowns; 3.5 (a toilet): everybody | 0.5 |
| `good` | how much more the best one gives than the cheapest | 0 |
| `at` | place: the kinds of business that are one, by their name in the books: `["Shop"]` | |
| `people` | place: every town has one for so many people | |
| `own` | place: it is wherever somebody works, for them alone | |
| `anywhere` | place: it needs no place | a place needs exactly one of these four |
| `shut` | place: the days it is closed, `["sunday"]` | never |

### What it offers

| word | meaning | if it is missing |
| --- | --- | --- |
| `id` | what it is called. Every offer of all cards needs its own | needed |
| `says` | what somebody does, as it goes on after their name: "takes a shower". No full stop. `their` and `themselves` turn into his or her. `{what}`, `{child}`, `{thing}`, `{place}` are filled in | needed |
| `counts` | what kind of time it is: `sleep`, `work`, `washing`, `eating`, `cooking`, `housework`, `shopping`, `children`, `screen`, `reading`, `hobby`, `sport`, `company`, `out`, `rest`, `way` | needed |
| `takes` | minutes, `[least, most]`. Everybody has their own pace in between | needed |
| `gives` | what it does for the needs, all of it together: `{ "fun": 0.35, "toilet": -0.1 }`. 0.1 is a little, 0.5 much, 0.8 puts right nearly everything | nothing |
| `joy` | how much people like doing it, for each hour: 0.2 is all right, 0.4 is a favourite of many, below 0 a chore | 0 |
| `home` | what it does to the home, in `groceries` and `lunch` (portions), `dishes` (plates), `laundry` and `wet` (days of clothes), `dirt` and `rubbish` (1 is as much as anybody can bear). `"all"` uses up whatever is there. Without the groceries it takes it is not done | nothing |
| `every`, `urge` | after how many hours it is due again, and how much that matters: 0.1 a nice habit, 0.4 it really should be. Before a third of the time is over nobody does it again | never |
| `once` | one of the household is enough | everybody for themselves |
| `hours` | the only times it can be done: `[[8, 12], [14, 26]]`. 26 is two at night | always |
| `usual` | the times at which one does it. At others it is worth a quarter | always |
| `draw` | who likes it: `bold`, `warm`, `hard` (hard-working), `curious`, `hot` (quick to flare up), each from -1 to 1. `"bold": -0.4` is for careful people | everybody alike |
| `skill`, `learns` | `cooking`, `repairs`, `cleaning`, `sport`, `music`, `art`, `knowledge`, `games`, `plants`: whoever is good at it likes it more and gets less wrong; and how much one learns in an hour, 0.01 is usual | |
| `join` | so many others can do it along | nobody |
| `costs` | crowns, each time | 0 |
| `strain` | how hard on the body, 0 to 1. Makes hungry, sweaty and tired | 0 |
| `noise` | how loud, 0 to 1. Nobody hears it yet | 0 |
| `shuts` | nobody else can use the room meanwhile | |
| `whole` | it cannot be broken off | |
| `runs` | the thing goes on by itself for so many minutes, and what it adds to the home comes only then | |
| `outside` | out of doors, also with a thing at home (the bin): small children cannot be left alone for it, and nobody takes one along who is asleep | |
| `kids` | small children can come along; at home: the children eat along; with `tends`: brothers and sisters get some of it too | |
| `age` | from which age to which, `[18, 120]` | every grown-up |
| `tends`, `ages` | what a child gets of it (`food`, `sleep`, `wash`, `company`), and how old the child may be. The card's `each` has to be `child` | |
| `then` | what it leads to: the `id` of another offer, which comes right after it. Not back to itself | |
| `what` | what it can be this time, a list: `{ "name": "a beef stew", "takes": 1.7, "hard": 0.4, "good": 0.8, "groceries": 1.3 }`. Only the name is needed. Everybody has favourites | |
| `feel` | a mood that comes of it: `{ "by": 0.09, "hours": 5, "says": "ran, and feels ten years younger" }`, and `p` if it does not come every time. 0.05 is a small pleasure, 0.2 the best of the week | |
| `wrong` | what can go wrong, a list: `p` how likely, `says` what happened ("burnt the food"), `feel` and `hours` the mood, `gives` and `home` as above, `breaks` the thing is broken now, `more` | |
| `more` | when it is worth more or less, a list. `{ "if": "warm", "from": 14, "to": 0, "times": 0.35 }`: at 14 degrees as it is, from there down less and less, at 0 only 0.35 of it. `times: 0` forbids it | |
| `as` | what the program itself has to know: `sleep`, `cook`, `eat`, `shop`, `mend`, `way`, `work`, `wait`, `idle`. New cards hardly ever need it | |

`if` can ask for: `hour`, `weekend`, `warm` (degrees), `wet` (it rains), `dark`; `person.age`, `person.woman`, `person.bold`, `.warm`, `.hard`, `.curious`,
`.hot`, `person.mood` (-1 to 1), `person.rich` (0 to 1), `person.works`, `person.ill`, `person.pair`, `person.home` (is at home), `person.food` and the
other needs; `skill.cooking` and the others; `home.people`, `home.children`, `home.others` (who is at home as well), `home.groceries` and the other stocks,
`home.meals` (portions of something cooked).

A mistake in a card is told in words as soon as the program or its tests run with it (not when it is built): which file, which word, what is allowed there.

## How to write a good one

1. Say what it is for in one sentence. If it is for the same thing as a card there is, at the same hour, for the same people, it will only take turns with
   it. Better something for an hour, a character or a day that has little: a rainy Sunday, somebody old and alone, somebody who cannot sleep.
2. Take the nearest card, copy it, change it. The numbers of the cards there are fit together: a card with twice the `joy` of its neighbours swallows every
   evening of the town.
3. Read days: `LIFE=worldsim/life worldsim live <world> <person> 7`. Then `count`: the last list says how often a person does it in a day. Once a week is
   0.14. Nobody at all: too little `joy`, a wrong hour, or a `more` that forbids it.
4. Tell something with `what`, `feel` and `wrong`. "Reads" is a number, "reads a history of the harbour" is a person.
5. `cargo test --release household` in `worldsim`: a month of 1,000 households. It says when people starve, stop sleeping, or when nobody or everybody uses
   the new card.

## Not there yet

- A year on a card: everything stands in a home of 1890 as it does today, and the working week is that of today. This comes next.
- Money by the month: the shopping, the café and the repair are paid, but no wages come in, no rent goes out, and nobody owes.
- Another day from the books: who lives where, works what and is ill is read once, for the first day. Illness ends when the books say so; nobody else falls
  ill, is born, marries or dies in the days after.
- Talking to one another, and noise.

## Beside real days

Hours a day of all grown-ups, all days of the week together: 1,000 households of a grown world over 30 days in January, and what surveys say in which people
wrote down their day (the American one and the European ones). The survey figures are rounded and written down from memory, not looked up; they are here so
that a wrong number is seen, not to be quoted.

| | here | surveys |
| --- | --- | --- |
| sleep | 7.9 (one in ten below 7.1, one in ten above 8.7) | 8.2 to 9, with lying awake and naps |
| work | 4.1, on a working day 7.8 | 3.2 to 3.6, on a working day 7.8 |
| washing and dressing | 1.2 | 0.75 |
| eating | 1.6 | 1.1 to 2 |
| cooking and housework | 1.3 | 1.8 to 2 |
| shopping | 0.2 | 0.4 to 0.7 |
| children | 0.3 | 0.5 |
| screens | 2.9 | 2.8 |
| reading, hobbies, sport, out and about | 3.4 | 1.5 |
| company | 0 | 0.6 |
| on the way | 0.5 | 1.1 to 1.2 |

What is off, and why: there is no talking to one another yet, so that hour goes into hobbies; the towns are small, so the ways are short; more people here
have work than in the surveys, which ask pensioners and students as well.

`cargo test --release household` holds the wide bounds of this: sleep, work, washing, hunger beside a full larder, being stuck, being late. The speed is
held there too: a day of 1,000 people takes 165 to 190 ms of one thread, more on a computer that is busy with other things; the test stops at 300. The aim is 100.
