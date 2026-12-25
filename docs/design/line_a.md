# The family line, proposal A: the player first

What somebody lives through in the first hour, the first life, the first death and the third generation. How it is worked out inside is only here where it decides what one sees.

**[F]** a fact, from the code or measured. **[P]** my proposal. **[U]** only the user can decide.
Files are those of `claude/city-maker-2` under `worldsim/`, all others those of `claude/wizardly-bell-sn1vab`. *Test world*: lane 1's `d1-4711`, 300 years, 1727 to 2025, 54,665 alive at
the end, counted for this document out of its `people.bin` and `city.bin`. One world is one world: other seeds will differ. Hours of play are my reckoning, nobody has played it yet.

## 1. In short
| | |
|---|---|
| Begin | April **1890**, 21 years old, one room, 48 crowns (two days' pay), nobody to come after you |
| A life at the screen | about **7 hours** if one grows old: some 25 days one lives through oneself, and the years between them pass in 36 seconds each |
| Who lets time run | **the player**, always. **The world stops it** when something happens that matters |
| First car | about 1903, after 2 to 3 hours, in the first life. It can be yours |
| First tower | 1969 in the test world, after about 13 hours, in the second or third life. It can carry your name |
| Death with a grown heir | one wakes up as the heir and goes to one's own burial |
| Death without | one watches strangers carry out one's things, is born again in the same week, 21 years pass in 75 seconds |
| 2026 | after some 23 hours, in the fourth life. It goes on past it |

The one line that carries the game stands in the family book, in the pause menu, and on the screen before every danger:
> **After you: nobody.** The house in Mill Lane, 14,300 crowns and the smithy would go to the town.

## 2. The first hour [P]
The history before 1890 is made in advance. By the time the test world took (214 s for all 300 years **[F]**, `work-maker/d1.log`) that part is about half a minute; the land takes the time it takes now.

**Who one is.** Not somebody out of nowhere. 266 people of the test world were 21 at New Year 1890 **[F]**. The game takes one of them who has next to nothing, lives alone and has no partner. The player gives them a
face and a first name; the rest is true: a brother at the tannery, a dead mother with a stone in the graveyard, an aunt in a village, the family name.

| minute | what happens | what one learns without being told |
|---|---|---|
| 0 to 3 | Face, name, clothes. Then black, a cock, a cart on stones | |
| 3 to 8 | One wakes in **one room**: bed, stove, table, chest, candle, a bucket. The pump is in the yard. Cold, hungry | needs, and that things do things |
| 8 to 10 | Knocking: the landlord, a real person who owns the house. 7 crowns a week, on Saturday. There are 48 in the drawer | rent, money, that people are somebody |
| 10 to 20 | Out of the door. Earth and cobbles, carts, a train whistling beyond the roofs. Three places nearby really look for somebody. A cart stands there with the horse in front, the carter wants help and lets one hold the reins | the street, driving (a cart first), work |
| 20 to 28 | Work: the first hour oneself, then "let the shift pass" (15 seconds). 24 crowns | a shift can pass, or be worked |
| 28 to 40 | Evening. The coal yard is open and dark: a sack of coal is worth 9 crowns **[F]** (`trades.rs`, WARES). Or the inn, where one meets the first three people who may matter for thirty years. Somebody there pays well for one night at the river | both ways to money, side by side, neither praised nor scolded |
| 40 to 43 | Bed. The first time one is asked: **until tomorrow, until Saturday, or let time go until something happens?** | time belongs to me |
| 43 to 57 | Summer goes by at the window in some seconds. It stops: *14 August. Your brother has had an accident at work.* A day one did not choose, and what one does with it | the world stops time, people can be lost |
| 57 to 60 | The family book opens for the first time. **3,204th richest of 6,100 grown-ups. After you: nobody.** (example) | the goal, and what is missing |

After an hour one has a room, work, two or three names one cares about, a first saving or a first theft, and an empty line in a book that wants to be filled.

**A home close to everything.** Somebody walks 1.3 m a second and an hour of the game lasts 150 seconds **[F]** (`src/folk.rs:24-25`): 500 m on foot cost 2 h 34 of the game's day. The city of 1900 is
1.2 by 1.4 km (`plans/4711-1900`) **[F]**. So the first room is chosen with work, shop and inn within 250 m. Later that is what a cart, a bicycle, a cab and at last a car are *for*: they give back hours of the day.

## 3. How days and years fit together
**The problem [F].** A day is an hour of play. A year of 365 of them would be nine weeks of playing eight hours a day, five days a week; a life of 42 years over 15,000 hours. So nearly all days have to pass unseen, and those that are seen have to be worth it.

### The clock has four gears [P]
| gear | how fast | when | what one sees |
|---|---|---|---|
| **Living** | 1 hour = 150 s, as now | always, unless somebody asks for another | one walks, talks, drives, steals |
| **Quick** | 3 or 10 times that | the player holds a button: sitting, working, waiting. Drops back when somebody speaks to them or danger is near | the same picture |
| **Passing** | 1 month = 3 s, 1 year = 36 s | the player asks for it: bed, armchair, bench, calendar | one's own street from one's own window: sun, snow, leaves, a house going up opposite, the date |
| **Years** | 1 year = 3.5 s, 21 years = 75 s | only after a death (or in prison) | see 6 |

Sleep takes 8 s and a shift one does not want to work 15 s. A working day is then **15 to 20 minutes** (six hours of one's own), a free day up to 40.

### Who decides [P]
1. **The player starts it.** Nothing ever runs faster by itself. Whoever wants to live every day of a year may do so; the city simply changes more slowly for them.
2. **The player says how far**: tomorrow, Saturday, next season, until I have 2,000 crowns, until the child is 18, until something happens. The last is the default.
3. **The world stops it**, on the day itself, with one sentence and never more than one question at a time.
4. **Any button stops it** at once.

### What stops it
Somebody who was 21 in 1890 had 0.54 things a year happen in their closest circle: illness of their own 0.24, a change of work 0.09, a birth 0.07, weddings, deaths and moves together 0.14 **[F]** (test world, 266
people, 37 years each). That is one stop in two years by itself. What the player has begun adds more, so nobody has to invent anything.

| always stops | stops if the player wants it (a list with ticks) | never stops, stands in the paper |
|---|---|---|
| a birth, a death, an illness that can kill | a house or a business for sale that one can afford | weddings of strangers, prices, elections |
| somebody wants to marry you; your child wants to marry | the rent is late, a debt is due | new buildings elsewhere |
| your child is 18; your heir dies or falls out with you | somebody at work steals, leaves, asks for more | |
| the police, a fire, a robbery at yours | a friend asks for help (the troubles people already wait with, `Open` in `lives.rs`) | |
| you lose or are offered work; your business is close to broke | an invitation | |
| the first car, the first electric light, the first tower | | |

If nothing has come for two years, the clock stops on a birthday: a quiet day one may live or wave through. Nobody watches for longer than 72 seconds at a time.

### What the years do with what one did
A day one lives **counts as itself**: one theft is one theft. It is not multiplied. What goes on in between follows **"How I live"**, four lines in the family book that one can change on any day:

| line | for example | what the year makes of it |
|---|---|---|
| Work | at the smithy, hard; or: lead my own | pay, skill, weariness, what is said about one |
| Money | save what I can, buy a house when there is 14,000 | purse, rent, houses |
| Evenings | with Ada; with the children; at the inn; learn to read plans | who comes close, who drifts away, what the children learn |
| On the quiet | nothing; a little; whatever there is | money nobody is to know of, and every year the chance of a stop with the police at the door |

They fill themselves in from what one did on the days one lived: three evenings with Ada, and the line says Ada. So nobody has to open a menu to live. The rule for the building of it: **the years may only do what the player
has begun.** They do not marry them off, move them, hire them or sell their house.

### How long a life is
| age | days lived | at the screen | what fills it |
|---|---|---|---|
| 21 to 22 | 3 | 60 min | the first hour |
| 22 to 30 | 8 | 2 h 05 | work, love, a first house, the first big risk, a child |
| 30 to 45 | 8 | 2 h 10 | a business of one's own or a street that pays; enemies; the first car |
| 45 to 60 | 5 | 1 h 25 | children who want something else than you; who gets it all? |
| the end | 1 | 20 min | the last day, the burial, the heir |
| **42 years** | **25** | **7 h** | **about ten minutes of play for a year** |

For comparison: Of 100 who were 21 in 1890, 93 reached 31, 75 reached 41, 64 reached 51, 53 reached 61, 38 reached 71; half were dead at 63 **[F]** (test world). So many first lives are shorter than 7 hours.
**[U]** Half as long (3 to 4 hours) or twice as long (15). It only changes how far "until something happens" runs, so it can be a choice at the start of a game.

## 4. The year it begins, and what comes when
At ten minutes for a year:

| begin | the city **[F]** | first car (about 1903) | first tower (1969) | 2026 |
|---|---|---|---|---|
| 1800 | 1,268 people (1802), 373 houses, 0.7 km across | 17 h, third life | 28 h | 38 h |
| 1850 | 4,057 people (1852), the railway since 1842 | 9 h, second life | 20 h | 29 h |
| **1890** | **about 10,000 (8,003 in 1877, 11,724 in 1902), over 1,000 houses, factories, banks, station** | **2 to 3 h, first life** | **13 h** | **23 h** |
| 1900 | about 11,500, 1,331 houses, 1.2 by 1.4 km | under 1 h | 11 h | 21 h |

**My proposal: 1890.** The old days are old: carts, gas and oil lamps, a pump in the yard, earth at the edge of town. But it is already a *city*, with streets full of people and enough strangers to rob, marry and
compete with. And the greatest change of all, from horse to car, falls into the first life, so that one has *lived* it and does not only find it there. It is also the cheapest to build: lane 2 already splits its looks at
1850, 1918, 1945, 1965, 1985 and 2005 (`src/facades.rs:203` on `claude/city-buildings-2`) **[F]**, and 1890 needs mostly one of these for the old days. **[U]** Whoever wants the village of 1800 can have it as a second
beginning later: any year can be today (plan, lane 1).

| year | what one sees for the first time | where from |
|---|---|---|
| 1895 | the university, students looking for rooms | `grows.rs`, needs 11,000 people; test world 1895 **[F]** |
| 1901 to 1905 | **the first car.** Somebody rich and curious buys it, everybody comes to look, it is in the paper by name. 4 years' pay. If one is rich enough, it is one's own: "the first in the city" stays in the books for ever | **[P]** cause: money and curiosity, nobody before 1898 |
| 1910 to 1925 | a car in every street, then the first who is run over | **[P]** about 1 year's pay by 1925 |
| 1918 | electric light: one evening the windows are white and not yellow | power station from year 192 = 1918 (`trades.rs:137`) **[F]** |
| 1924 | the first garage; the smith's son learns something else | from year 198 = 1924 (`trades.rs:136`) **[F]** |
| 1946 | the first house of ten storeys | the oldest that still stands in the test world **[F]** |
| 1960 to 1978 | tall blocks of flats, 11 to 17 storeys | `city/build.rs:67, 486` **[F]** |
| 1961 | the motorway | test world **[F]** |
| 1969 | **the first office tower**, 25 storeys | not before 1967 (`city/rooms.rs:38`, `renew.rs:30`), test world 1969 **[F]** |
| 1979 | the first mall | test world **[F]** |

Each of these stops the clock once, wherever one stands. That is how somebody notices that their time has gone by.

## 5. Why one wants an heir
**What the player wants** is to keep what they built. **What the world does** is to threaten it. In the test world, of those who were 21 in 1890, 48 of 100 left a grown child when they died, 25 only children under 21, and
25 no child at all. And of 100 born around 1890 only 63 lived to be 21, of 100 born around 1950 it was 93 **[F]**. One child is not safe. That is history, not difficulty we made up, and it gets easier with the decades.

### Who can be one [P]
| | how | what it takes |
|---|---|---|
| a child of one's own | by being born. As it is now, children come only to a man and a woman who are married (`people.rs:1042`) **[F]** | time |
| husband or wife | by the wedding | |
| anybody one has chosen: brother, sister, friend, the clever one at the workshop, a child taken in | a will: up to three names in order | they have to trust one and say yes; a day at the scribe's, 24 crowns |

At death the player goes on as the first on the list who is alive and **grown**; only if nobody is, as the first who is not yet 21. So a wife of 30 comes before a son of 4, and the son after her. Whoever is not on the list
is not an heir: then it is all lost to us, and the law gives it to parents, brothers and sisters, or the town (that order is there: `homes.rs:260`; of adults who died between 1905 and 1920 8 of 100 had nobody at all) **[F]**.
Money has a hole today: a dead person's purse goes on with a tenth missing, and where there is neither partner nor child it goes to nobody (`people.rs:468-476`) **[F]**. It has to go to the heir, or to the town.
The heir gets **everything**: house, money, businesses, debts, enemies, the good or bad name. Grown children who get nothing may hold it against them for life. That is the price of deciding, and it is good for stories.

### What makes it matter, step by step
1. **The line "After you"** stands in the book from the first hour, with sums and names. Before a robbery, a duel of words with the wrong man, a drive in the rain at night it is on the screen for three seconds.
2. **Children are people one makes.** They have something of both parents and something of their own; who spends evenings with them passes on what they can (up to half of one's skill) and what they are afraid of.
3. **One sees them grow without a child on the screen.** Nobody under eighteen has a body in the game (`src/folk.rs:6`) **[F]**. So in the kitchen there is **the door post**: a pencil mark with a date for every birthday, higher each time.
   A small coat on the hook, a slate, shoes by the stove. If the user later wants children to be seen (plan, section 8), nothing here changes.
4. **The eighteenth birthday stops the clock.** The door opens, and there stands somebody one has never seen, with one's own nose. From then on they are seen every day, work beside one, argue. From 21 on one can switch to them.
5. **One can hand over while alive.** Any day one may go on as the grown heir. The old one stays in the house, grumbles, and dies in their own time. Many will like that better than dying.

### Dying is never a coin thrown behind one's back [P]
- The player has the same chances as everybody. But **no death while time passes**: an illness that can kill stops the clock on the day it begins (the books know that day already, `Case` in `ills.rs`), and one lives it: fetch the doctor, write the will, send for the brother.
- An accident at work in the years between hurts, stops the clock, and only then can kill.
- What one does oneself kills at once: a crash, a knife, the river.
- From about 60 on the body says so: slower, out of breath on the stairs, the doctor shakes his head. One always gets **one last day** when it is age.

## 6. The first death
### With a grown heir (about 4 minutes)
1. The picture stays where it is, the sound goes. A date, a place, a cause. No blood.
2. **Your life on one page**, out of the books and not written by us: *Came to nothing in 1890. Smith, then master of eleven. Built three houses. Buried two children. Took 900 crowns from Karl Dahl, who never learnt who it was.*
3. The list: what there is, and to whom it goes. One name lights up. **You are Jonas Holt, 34.**
4. **Three days later.** One stands as Jonas at one's own grave. The burial is there already: people gather at the house, walk to the graveyard in black, somebody has dug it in the morning (`docs/LIVES.md:420`) **[F]**. One hears what they
   really thought of one. Whoever does not come is worth noticing.
5. One goes home, to the same house, now as him: his face, his wife, his character, his friends, what he can and cannot do. Your desk. Your debts.

### With an heir who is not yet 21
A grown relative or whoever one has named runs things, as well or badly as they really are; one can choose who in the will. **The years run until the heir is 21** (75 s for a newborn, 35 s for one of 11), at the door post at home. If the child dies on
the way, the next on the list; if there is nobody, see below.

### With nobody: everything is lost (about 5 minutes)
What makes it hurt is not a red screen but **names**:
1. The door of one's own house, from the street. A clerk with a list. Neighbours carry out the table, the bed, the clock. Each thing has a new owner: *the clock: Rosa Vidal, 40 crowns.*
2. The smithy: *closed on 3 May. Four people out of work.* The three houses: *to the town.* The money: *to the town.* The savings under the floor are found too. **Nothing is kept, and there is no trick.**
3. The key turns. Somebody paints another name beside the door.

Then the same week, two streets on: **a child is born.** The player chooses between three cradles, real births of that week or month from the poorer half of the city (425 children were born in the land in 1912, test world **[F]**): name, street, what the parents do.
Choosing makes it theirs. Then the 21 years.

### What one sees of the 21 years: 75 seconds
**One picture that stands still, and time that goes through it**: the kitchen of the new home with the door post; through the window the street.
- **The post:** 21 pencil marks, one every 3.5 seconds.
- **The window:** summers and winters, a lamp exchanged, cobbles where there was earth, a house growing storey by storey, a car where there were only carts, then ten of them.
- **Beside it, one line at a time**, about twelve in all: half about the family one grows up in, half about **what was yours**: *(died 1912)* *1914 Rosa Vidal sells your house to a baker. 1919 the man who let you die has a son. 1926 Holt's Smithy is torn down; the stone with the name goes to the new corner.*
- **Three short questions** at 7, 12 and 16: *whom does he spend his afternoons with? The school, the workshop next door, the street.* They shape what one can do at 21. Whoever does not answer in ten seconds gets what the child would choose.

The computer needs that time anyway. By the pace of the test world (214 s for some five million years of life) 21 years cost about 18 s around 1912, 33 s around 1960 and 45 s around 2005 (my reckoning); then the city has to be loaded as it stands now.

At 21: a morning, one room of one's own, a little money, whatever work one had found. Basic home, second time. **One knows this city, and nobody knows one.**

### Why one goes on
- **There is a first aim already**: *that is my house, and Rosa Vidal's baker lives in it.* One can knock, talk, buy it back, marry into it, rob it.
- The new time is new to play: whoever died in 1912 with a cart wakes up in 1933 with electric light and traffic.
- One knows more than before: which street gets dear, who can be bought. That is the only thing one brings along, and no rule can take it.
- The family book keeps the lost line as a finished chapter: *The Holts, 1890 to 1912. 11 houses at the most. 112th richest of 7,900.* The next one is measured against it.
- It takes five minutes, not an hour, until one can act again.

## 7. How the world shows that it remembers
Every row is something one finds by walking about, not a list in a menu.

| what is left | who shows it | there today? |
|---|---|---|
| **The grave**, with name and years, and fresh flowers if somebody still comes | the graveyard | graves with names yes, but only the last ones that fit in (`src/doings.rs:541`) **[F]**. Those of the family lines have to stay for ever |
| **The house**: "built 1896 by M. Holt", who had it since, who lives there now | a plate at the door, anybody who lives there | every owner is in the books (`deals`, `homes.rs`) **[F]**. 843 of the 3,198 buildings of 2025 are from before 1890, 1,321 from before 1919 (test world) **[F]** |
| **The business** that still carries the name | the sign over the door | yes, names come from the family. 546 of the businesses open in 2025 were founded before 1900 (test world) **[F]** |
| **A street** with the name | the street sign | yes, already so for everybody: families of businesses with 12 people or more (`settled.rs:183`, `quarter.rs:328`) **[F]** |
| **People who knew you** | an old man on a bench: "Holt? He put my father out in the winter of 04." | 66 of 100 grown-ups of 1912 were still alive in 1933, 28 in 1956 (test world) **[F]** |
| **Your own blood** | a niece with your nose who does not know you | of 100 grown-ups who died between 1905 and 1920, 67 have descendants alive today, half have more than 20 (test world) **[F]** |
| **A grudge or a debt of thanks** handed down | somebody refuses to sell to a Holt, and says why | **no.** See below |
| **The paper of that day** | the library, later the net | news is there **[F]** |
| **What people tell**, right or wrong | at the inn: your life as a story, with mistakes | **no**, word that gets round is not built (LIVES.md, rule 11) **[F]** |
| **A thing** with a past: the clock | in a pawnshop, 40 years on | **no**, things have no owners yet |

**The hardest finding.** As it is, the world *forgets*. A memory fades to a third in 2.2 years if it is anger, 3 if pride, 9 if fear (`FADES`, `lives.rs:21`), a person has eight at most (`lives.rs:24`), all of it dies with them, and what nobody
remembers is swept out of the books (`sweep`, `lives.rs:329`) **[F]**. After 21 years nothing would be left of the angriest enemy. So **[P]**:
1. What a player did is **never swept**. It is a few hundred lines in a whole life.
2. When somebody dies who had something strong with one of the lines, the closest child gets it as **something told**: half as strong, does not fade, may be wrong in one point. The grandchild gets a quarter. Then it is only a story.
3. A told grudge changes what somebody does: sells or does not, votes, marries, testifies.

The proof of it: **three meetings in the first two lived days after being born again** that go back to an earlier life. Not placed there; the game only leads one past what is really there (work and home near one's old places), and a check in the tests counts them.

## 8. Rich, by any means
**How far one has come** is one number: *the 3,204th richest of 6,100*. Everybody on that list is real, and the one above has a name and an address. For the measure: in 2025 the test world has 41,136 grown-ups. Number 1,000 has 316,000 crowns put aside, number 100
1.16 million, number 10 2.9 million, the richest 5.5 million; the largest landlord has 74 houses **[F]**. (6,000 crowns are a year's pay, `book.rs:170`.)

| way | what a player feels | in numbers |
|---|---|---|
| wages | safe and too slow. After ten years it is enough for a small house | a day's pay is 24 crowns, a usual house 14,400 (`homes.rs:10`, **[F]**) |
| houses | quiet money, and tenants who know one's face | rent is 4.5 % of the worth a year (`homes.rs:12`): **ten houses bring in what somebody earns with their hands [F]** |
| a business | the real climb: people, debts, rivals | of 4,517 ever, 2,462 went broke **[F]** |
| marrying well | a decision with somebody attached | |
| on the quiet: goods over the river at night, stolen things sold, false papers, a loan that is not a kind one | fast, exciting, and somebody else knows | **[P]** a night brings about 5 days' pay, and one in 20 goes wrong |
| robbery | a till has in it what it really has in it | **[P]** the owner is poorer by exactly that, and may have seen a face |

**What is missing for the dark half [F]:** a theft today is an event at somebody's home with no thief behind it: nothing leaves the purse, and "caught" falls to some other grown-up of the place (`jobs/police-officer.json`, `theft`). There is no thief, no prison and no
judge among the 118 jobs. It needs its own piece of work: who did it, what is gone, who saw it, who tells.

**Prison costs years, not minutes [P].** Caught and sentenced, the years run as in 6, at 3.5 s each: a thief loses 1 year, a robber 5, a killer 15 or more, and comes out older into a business that others have run and children who know one from letters. No waiting at the screen, but the dearest thing there is in
this game. **[U]** The courts of today can also hang somebody who is accused (`jobs/lawyer.json:198`, 2 % and less) **[F]**. I would keep that away from the player and let long prison be the worst.

## 9. The third generation [P]
Every life has to be another game, or the second one is a repetition.

| life | years, about | one wakes up with | what it is about | what is new to see |
|---|---|---|---|---|
| 1. Who builds | 1890 to 1932 | a room, 48 crowns | get out of poverty; find somebody to come after | first car, electric light |
| 2. Who inherits | 1932 to 1970 | a house, a business, the enemies | to be measured by the first one. The workers of one's father do not trust one yet | cars everywhere, tall blocks, the first tower |
| 3. Who was born rich | 1970 to 2000 | a name | **to keep it.** Brothers, sisters and cousins want their share, the business is of yesterday, the house is too large. One can become the city: build the tower, own the paper, buy the mayor | motorway, computers |
| 4. Whoever it is | 2000 to 2026 and on | what the three before them left | find out what of it was worth it | the city of today; one's grandfather's street sign |

**So that wealth does not simply grow for ever**, without a rule against the rich; all of it from causes: a business needs somebody who can lead it, and an heir who cannot loses it; grief drags a leader down (0.69 % of businesses go broke in a year against 0.31 %, `LIVES.md:37` **[F]**);
houses wear out; trades die (cooper, groom, mill); the rich are stolen from more often (`theft`, up to twice **[F]**); children who were left out go to court; envy.

What the third generation meets of the first: the shop where a grandmother stole her first sack of coal still has that family over the door. If they were told, they know.

## 10. Two players in split screen
**One clock for both** is settled (plan, lane 4). So the question is only who may turn it.

| | one family | two families |
|---|---|---|
| Who they are | two of a household: a couple, brother and sister, two friends, later parent and grown child | two strangers with a room each, in one street or at opposite ends |
| Money | a common drawer and a purse each | each their own; they can lend, trade, rob, marry their children to each other |
| The goal | the family's place on the list | two places on the same list: "Your sister-in-law is 41 places ahead" |
| Heirs | one list; whoever is being played cannot be taken by the other | a list each. The other family may be on it |

**Rules for the clock [P]**
1. **The slower one always wins.** Living speed needs nobody's leave, everything faster needs both. One goes to bed, the other sees *"Ada would let time go until spring. Hold to agree."*
2. Whoever waits is not idle: they can play on as **any other grown-up of their household**, or walk on themselves.
3. A stop for one is a stop for both. The other one gets a day as well, on their side of the city.
4. Either can stop at any time.

**When one of them dies while the other is in the middle of life**

| the dead player has | what happens |
|---|---|
| a grown heir | they go on at once. Nothing changes for the other, who can come to the burial |
| only an heir under 21, or nobody | the 21 years are as real as ever, but they would take 21 years out of the other's life. So the other is asked. **Yes:** the years run for both, 36 s each and with the other's stops; both are 21 years older. **Not yet:** the dead one lives meanwhile as the grown person who brings the child up (guardian, or a parent of the reborn one), a real person with a home and work, until the years have gone by in the normal way and the child is 21 |
| nobody, but the other player is of the same family | the family has not lost anything: they are born as the next child in it, or among its kin |
| both dead, no heirs | both born again in the same year; the 21 years run straight through |

A second player who joins later comes as a grown member of the first one's household, or by train with one suitcase (the city takes in people every year, `grows.rs:103`) **[F]**.

## 11. What is saved, and whether one can go back
- As it is, a saved game holds only the deeds, and everything after is worked out again **[F]** (`src/today.rs:6`). That worked for days. After 130 years it means **some three minutes of working out at every start** (my reckoning from the same pace), and worse: *an update that changes a card changes what came of old deeds* (`LIVES.md:412`). A grandmother's life must not be different after an update.
  So each game has to keep **the state of its last New Year** (the program has it in memory already, `kept` in `living.rs:29`; 65 MB in 2025, `living.bin` of the test world, less in the early years), and that state has to be readable after cards have changed. Today it is refused then (`keep.rs:189`, `form` in `lives.rs:213`) **[F]**.
- **[U] Going back.** If one can load yesterday, no loss is a loss. My proposal: one running save for each family, written every morning, at New Year and **at the moment of death**; the older copies are only for a broken file. For those who do not want that, a choice at the start: "with going back". It cannot be switched later.

## 12. In which order, and how one knows that it is right
1. **On paper, before anything is drawn:** `worldsim line <world>`, the whole of it as text in a console: one life in 20 minutes with stops, "How I live", will, death, heir, 21 years, traces. The user can play that long before the city stands. It answers what I can only guess: are 25 days enough, are there too many stops, does one want the heir?
2. The player as a person in the books whom the years do not push about; passing time and stops; the family book.
3. Death with a grown heir, one's own burial, the same city goes on.
4. Nobody left: the loss, the cradles, the 21 years, the city loaded anew.
5. Told memories, graves that stay, plates and street names.
6. Crime with a culprit, police, prison.
7. Two players.

| it is right when | checked by |
|---|---|
| simple rules play 200 years in ten worlds (plan, lane 7), and there are between 15 and 40 lived days in a life, never more than 72 s of watching between two stops | program |
| nobody dies without having read "After you: ..." on the same or the day before | program |
| after every rebirth at least 5 traces of the earlier life can be found within 600 m of the old home, 3 of them in the first two lived days | program |
| of ten players who lose everything, eight go on at once | people |
| from the last breath to acting again: 4 minutes with an heir, 5 without | clock |

## 13. What I am not sure of
- **25 lived days in a life** may feel like too few: one may not grow fond of people one sees that rarely. Then more of the days come in twos and threes (a whole weekend), not more years.
- "How I live" can become a menu one plays instead of the city. It has to fill itself in.
- A child that is only a mark on a door post may not be loved. The eighteenth birthday has to carry a lot.
- The wealth of 1890 is not known; the ranks in this document are examples until lane 1 reports them.
- Reloading the whole city after 21 years has never been tried; if it takes longer than the 75 s, the lines about what was yours have to fill the time.

## 14. What only the user can decide [U]
| | my proposal | else |
|---|---|---|
| 1. In which year it begins | 1890: carts and gaslight, and the first car in the first life | 1850; 1800 (a village; the first car after some 17 hours); 1900; several to choose from |
| 2. How long a life is at the screen | about 7 hours if one grows old | 3 to 4; 15; a choice for each game |
| 3. Whether one can go back after a death | no, the game writes itself down; "with going back" as a choice at the start | always; never |
| 4. How hard the punishment is | prison that costs years of life, no gallows for the player | gallows too; only fines and short prison |
| 5. Split screen: one dies without a grown heir while the other lives | the other is asked; until then one plays whoever brings the child up | the 21 years run at once for both |
