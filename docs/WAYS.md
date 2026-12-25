# Ways to money: how to write a card

A way to money that is not a job is one file, `worldsim/ways/<way>.json`. No code. The program picks up every card in the folder. Who has a job, a business, a house to let or something
to inherit needs no card: that is worked out in `people/work.rs`, `people/homes.rs`, `people/ledger.rs` and `ways/firms.rs`. A card is for everything beside it, allowed or not.
`worldsim/ways/burglary.json` is the example of what is taken from somebody, `worldsim/ways/speculating.json` of what is put in and comes back as more or less.

## What a card says
1. **in which years** there is such a thing, and who comes upon it (`years`, `age`, `rate`, `more`),
2. **what it needs** (`stake`, `hands`),
3. **what it brings and from whom** (`from`, and what belongs to it),
4. **how it can go wrong** (`loses`, `leaves`).

The rest is the same for all: who has learnt it does it better and leaves less behind, whoever is taken to court loses the work and years, and so on.

**Only causes, never a story.** "Poor and bold makes it likelier" is a cause. "The miller's son goes to the bad" is a story and has no place in a card.
**Nothing out of nothing.** What somebody gains, somebody has less: the home or business it was taken from, the chest of the place, those who buy (they have spent it: it comes out of what
is sold), or the rest of the country. Every year the ledger adds up all the money there is.
**What a card never holds:** how such a thing is really done (the game needs to know what it brings and what it leaves, not how a lock is opened), harm to children, anything sexual, hard
drugs. Nobody under 18 does it, helps with it, has it done to them or goes to prison.

## The words
Money is counted in years' pay: 1 is what somebody earns in a year on average. A burglary that brings 0.05 has brought twelve days' pay.

| word | what it means |
|---|---|
| `way` | the name; the file has the same one, with - for spaces. Cases remember it by the name, so do not change it later |
| `about` | one or two sentences about whoever does it |
| `law` | what it is before a court: `petty theft`, `theft`, `robbery`, `fraud`, `forgery`, `smuggling`, `bribery`, `gambling`, `extortion`. Left out: it is allowed. What each costs is in `ways/law.rs` |
| `kin` | those with the same word are learnt together, and people who know each other draw each other into them: `theft` for burglary and stolen cars |
| `years` | `[from, until]`, year 1 is 1727: 1890 is 164, 1950 is 224, 2026 is 300. 999: until today |
| `age` | who begins with it, from 18 |
| `rate` | the chance that a grown-up begins with it in a year, before `more`. 0.0005 means one in two thousand |
| `more` | what makes it likelier: `{ "if": "person.purse", "from": 0.5, "to": 0.05, "times": 4 }`. Exactly as in `docs/JOBS.md`, for everything that begins with `person.`, `home.`, `place.` or `firm.` (their work), and `year`. All of it together makes nothing more than twenty times as likely |
| `company` | so many times as likely for whoever has a friend in the same `kin` |
| `stays` | the chance to go on for another year. Two years in a row that brought nothing end it anyway |
| `enough` | whoever has about that much stops, the bold later |
| `learns` | how much of what there still is to learn one year teaches, 0 to 1. Who knows it brings home more and leaves less |
| `stake` | `[least, most]`: what has to be there to begin. It is spent, unless there is `on_stake` |
| `hands` | how many do it together. With `[2, 5]` whoever finds no friend for it does not begin |
| `from` | whose money it is: `home`, `person`, `firm`, `work` (the business they work at), `chest` (of the place), `buyers`, `abroad` (the rest of the country) |

**When it is taken from somebody** (`home`, `person`, `firm`, `work`):

| word | what it means |
|---|---|
| `often` | how many times a year, `[least, most]` |
| `picks` | whom it hits rather than others, written like `more`; `person.` is the victim or whoever leads the business. Whoever has more is sooner picked in any case |
| `takes`, `most` | the share of what is in the purse or the till, `[least, most]`, and never more than `most` |
| `sells` | what is left of it once somebody has bought it. Money: 1; things: about a half |
| `says`, `feels` | what whoever it was done to remembers, and what that leaves: `{ "feel": "fear", "by": 0.3, "of": "house" }`, words as in `docs/JOBS.md` |

**When nobody in particular pays** (`buyers`, `chest`, `abroad`):

| word | what it means |
|---|---|
| `earns` | what a year of it brings, `[least, most]` |
| `on_stake`, `spread` | what the money that is put in brings in a year, and how far it swings: `0.05` and `0.26` is a good year of 40 of 100 and a bad one of less than nothing |
| `room` | so many among a thousand people can live from it. More than that share what there is |
| `loses`, `lost` | the chance in a year that it goes wrong by itself, and the share of the stake that is gone then |
| `works` | the chance that it is one that works at all, settled before it begins and seen only afterwards: most of what is invented nobody wants. 1 if it is not there |
| `dues` | the share that the place should have had of it, and has not |
| `good`, `bad` | what whoever did it remembers of a very good year, and of one that cost them |

### What is left behind: `leaves`
`{ "piece": "face", "p": 0.1 }`: each time, with this chance. It needs at least one, or nobody would ever be asked about it.

| piece | what it is | since | proves |
|---|---|---|---|
| `face` | somebody saw who it was | ever | much |
| `stranger` | somebody saw a stranger | ever | little |
| `goods` | the things were found with them. What is proven goes back to whom it belongs | ever | some |
| `paper` | something with their hand on it | ever | some |
| `talk` | one who was in it talked | ever | much |
| `money` | money nobody can explain | ever | little |
| `smell` | people noticed something | ever | little |
| `hand` | the print of a hand | 1905 | some, and for ever |
| `blood` | a trace of blood | 1990 | much |
| `camera` | a camera saw it, for some weeks | 1995 | some |
| `wire` | where their telephone was | 2005 | some |

A piece that nobody can read yet does no harm: the same burglary leaves the same hand in 1890, only nobody asks for it.

## What becomes of it
Each time makes a case (`ways/cases.rs`): what was done, to whom, when, how much, and what was left behind. Nobody in the land knows who it was, that is only written down for the game. In
the years after, whoever keeps the order in that place asks around (`ways/law.rs`). How likely that leads anywhere is what can be shown times what they can do: how many there are for a
thousand people (watchmen until 1855, police from 1856), what the times can read, and in a small place that everybody knows everybody. After four years nobody asks any more.
- They ask whoever people would believe it of. That is mostly the right one, but somebody with a record, who is new or lives from nobody knows what can be asked instead, and now and then
  is found to have done what somebody else did.
- Some of those who wear the cap look away for money, if there is some.
- A court wants to be shown something. If it is not, the case goes on, and people remember that somebody was asked.
- A sentence is a fine or years. Whoever is locked up has no work, marries nobody and has no children in that time; the business gets another head. Those at home remember it, and for
  fifteen years it counts against them: it is harder to believe them, and the next time costs more.

## Trying a card
```
WAYS=worldsim/ways WEALTH=1 ./worldsim people <folder of a world>
```
`WAYS` reads the cards from that folder, so nothing has to be built. Of each card the report says how many began, what a year brought, how many years were for nothing, how often it was before a
court. `WEALTH=1` adds who is rich in 1890, 1950 and at the end, and through what, and some lives to read. **Read them.** Look at:
- a way that is best for everybody, always: more `spread`, more `loses`, less `room`,
- a way nobody goes, or that brings less than a day's work: `rate`, `more`, `earns`,
- lives that are all the same: the rules want mending then, not the single card,
- how many live from what is not allowed (about one in a hundred, beside or instead of their work) and how much is stolen (2 to 20 times a year among a thousand people).

What is wrong in a card, down to a word nobody knows, is said when the program starts and in `cargo test way`.

## From the outside
Whoever does one of these things by hand is the same as anybody else to the law:
- `sim.case(way, by, of, much, what, left, day)`: something was done. `way` is `cards::key("burglary")`, `of` whose money it was (`Where`), `left` a bit for each piece in the order of
  `cards::PIECES`. The money has to be moved with `sim.pays` beforehand; the case only remembers it.
- `sim.can_try(p, way)` and `sim.knack(p, way)`: whether somebody could begin with it now, and how well they know it.
- `sim.locked(p, day)`: until when somebody is locked up. `sim.thought_of(p, place)`: what people there would believe of them. `sim.has_record(p, day)`.
