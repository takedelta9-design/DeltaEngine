# The family line, and the ways to get rich in it

One plan out of `line_a.md`, `line_b.md` and `wealth.md`. Where they say something else, this one counts; for numbers and examples it points to them. Its sister is `CARS_AND_TRAFFIC.md`.
**[F]** read in the code on 2026-12-25, about 05:20 UTC, much of it not committed yet. **[E]** an estimate. **[D]** decided here, the user can overturn it (section 11).
I compiled nothing and ran nothing of the game for this. What is called "there" below is there as text; whether it builds and passes its tests is for its builder to say.
Money in the books is counted in years' pay: 1.0 = 6,000 crowns, a day's work 24, a usual house 2.4 (14,400). Paths without a folder are in `worldsim/src/`.

## 1. In short
1. The books decide, the player feels. Proposal B is the base (one world, one set of rules, the player is one row in it), proposal A is what one lives through on top of it.
2. **Most of B's machine is there already** in the workspace `line` (1,888 lines). Do not build it again. What is missing first is not new code but **making three branches one** (section 5).
3. Four faults found by reading would make the game wrong in the user's eyes: without a will the heir gets only a share; a new business is paid for twice; whoever takes a job earns nothing for it until New
   Year; the first day of the game is not the first day of the played life.
4. The smallest thing that can be played comes next: **the whole idea as text**, `worldsim line <folder> play`. Then the same calls go into the game.
5. The game begins in 1890. That is one number: `people::TODAY`.

## 2. The user's words, and what does them
| the user's words | what does it |
|---|---|
| start a lineage with a basic home, spawn at home, in olden times | a real person of 21 in the city of 1890 with next to nothing, who has a small home of their own to live in. The game begins inside it |
| get rich by any means, legal or illegal | every crown has a giver. Work, houses, business, trade, marriage; theft, burglary, smuggling, fraud. The same cards for everybody in the city |
| a child or someone you can change to inherits everything | whoever one goes on as gets **all** of it: money, houses, businesses, things, debts, enemies, half the name |
| nobody there: you lose everything, are born as a child, 21 years pass | nothing is carried over. A child really born in the year after the death; the years are worked out; one goes on as them |
| the world goes on and remembers | graves, houses, firms with the name, grudges that children take over, what people tell |

## 3. A against B
| | A, the player first | B, the world first |
|---|---|---|
| The user's words | very close: death, loss and rebirth are thought through to the last picture | very close, stricter on "everything" and on what is saved |
| Fun | **better**: the clock, the stops, "After you: nobody", the door post, one's own burial | thin on what one sees; one could live through whole years with nothing to do |
| How sure it works | leaves the hardest part open: how a deed in April gets into a year that is worked out in phases | **better**: solves exactly that, and names each place in the code |
| Effort | small on top of B, impossible without it | large, but most of it is written now |

**Base: B. Taken from A:** 1890; the four speeds of time; the player starts it and the world stops it; "How I live"; the line "After you"; pencil marks on the door post instead of a child on the screen;
the burial seen as the heir; the names of those who carry one's things away; prison that costs years; the check that traces of the old life are really found; and playing it as text before anything is drawn.
**Dropped from A:** choosing between three cradles. B picks a child that really lived to 21 *afterwards*. So nobody has to be protected and nobody is born and buried again; it is built already (`born_again`).
**Dropped from B:** 1850, and a newcomer from over the sea. A real person has a street, a family name and somebody who knows them, and `beginner()` is built.

## 4. One contract for all lanes
### 4.1 Who owns what (from BRIEF.md; new rows marked +)
| lane | files |
|---|---|
| line | `lineage/`, `people/{fallen,lives}.rs`; + `src/today.rs`, `src/saves.rs` (what the family line needs), new `src/family.rs` (book of the family, "After you", death, the years). Nobody owned these three |
| wealth | `people/{work,homes,ledger}.rs`, `ways/`, `worldsim/ways/*.json` |
| maker | `people.rs`, `people/{keep,living,book,...}.rs`, `city/`, `main.rs` of worldsim |
| life | `household/`, `worldsim/life/*.json` |

Whoever merges last may touch a line in somebody else's file to make both fit, and names it in the pull request.
### 4.2 One calendar
- Days count from New Year 1727 (`FIRST`), 365 a year. The first day of the game is `today::date(0)`; the year is `Living::year()`; New Year is `Living::new_year()` **[F]**. Nobody keeps a calendar of their own.
- One hour is 150 seconds. The number moves into `lanes.rs` (`HOUR`, `FOOT` = 1.3 m/s); `folk.rs`, `traffic.rs` and `household` read it there.
- A year that is over never changes. The running year is worked out again from New Year with all acts so far. Days already seen stay as they were.
### 4.3 One money
- **Only `ledger.rs` moves money.** `pays(from, to, much)` and `puts`, with `Where { Purse, Till, Chest, Bank, Shops, Outside }`. Everything together is always 0 **[F]**.
- `lineage` keeps its small `Side { Person, Firm, Place }` in the acts (it is what a saved game holds) and turns it into `Where` in one place. It goes on writing down **on which day** money came or went
  (`paid`): that is what makes a purse right in the middle of a year.
- Nothing is found and nothing is lost: the other side of a find or of a day's shopping is `Shops`, of anything from beyond the land `Outside`.
### 4.4 One way in: acts
- Whatever a player does is one `Act { day, late, who, what }`. The game never writes into the books in any other way. `Deed` and `Fall` stay for what the game already does with them.
- **One thing done by hand is one act, and nothing else counts it again.** A burglary by hand is that act; the card "burglary" does not also throw its dice for that player on that day.
- Text form in the saved game, first line `line 2`: raise `RULES` once, when all changes of section 5 are in. No saved family exists yet, so nothing has to be read from form 1.
### 4.5 One saved state
- A folder for each family: `living.bin` as of the last New Year (`Living::write`, `Living::of` **[F]**), the one before it as a reserve, and the text of `Line`. Written every morning and at the moment of a death.
- What is played for 100 years is **not** worked out again on loading. Only the running year is.
### 4.6 What the game may call (all on `lineage::Played`; + is new)
```rust
pub fn begins(living: Living, many: usize, day: i32) -> Option<Played>;          // + day: the first morning of the game
pub fn does(&mut self, a: Act);   pub fn would(&self, a: Act) -> Result<(), &'static str>;   // there
pub fn morning(&mut self, today: i32) -> Option<(Book, Morning)>;                // there
pub fn after(&self, who: u32, day: i32) -> Vec<Heir>;                            // + for "After you: ..." and for the evening of a death
pub fn goes_on_as(&mut self, player: usize, heir: u32);                          // + the choice: written as a will, in front of the death
pub fn next_stop(&self, from: i32) -> Option<Stop>;                              // + the next day on which something happens that counts
pub fn waits(&mut self, player: usize, seen: ..) -> Option<bool>;                // there: the years until somebody can be played
pub struct Heir { pub who: u32, pub by: Goes, pub years: f32, pub gets: f32 }    // +
pub struct Stop { pub day: i32, pub who: u32, pub text: String, pub loud: bool } // +
```

## 5. Mend first: making the branches one
Order of merging: `city-maker-3`, then `city-wealth`, then `city-line`. Line comes last and fits itself to the ledger. **M1 to M7 are one piece of work for the line builder, before anything new.**

| | what is wrong **[F]** | what it has to be |
|---|---|---|
| M1 | Both raised the number of the saved state to the same `0x354E_564C` (`keep.rs:171`) with different contents | `0x364E_564C`, contents `... town ledger line`. From now on whoever merges second raises it |
| M2 | `Sim::pays` exists twice (`ledger.rs:70`, `acts.rs:425`), `Sim::money` too (`ledger.rs:104`, `homes.rs:332`) | the ledger's stay. In acts: `hands_over(from, to, much, day) -> Done` checks and calls `moves_money`, which calls `puts` twice and writes `paid` for purses |
| M3 | A new business costs the player 0.5 in `acts.rs:222` and up to 0.5 again in the new `open_firm` | only `open_firm` takes it. `Opens` notes the difference of the purse in `paid`, so that it falls on that day. Refused under 0.3 in the purse |
| M4 | `die()` in `people.rs` is changed by both | line's warning (`looms`) stays the first thing in it; then `if self.ours(p) { bequeaths } else { hands_down; leaves_money; leaves }` |
| M5 | **Against the user's words:** without a will children share alike, and one goes on as one of them with a part (`will.rs:36`, `Goes::Children`) | who was played: all of it goes to the **one** whom one goes on as. Purse, houses, things, firms. Same for `Goes::Partner` when the partner cannot be gone on as but a child can |
| M6 | **A job taken on 3 January earns nothing that year**, and one given up on 3 January is paid to December: wages are worked out in `work()` (`work.rs:335`), acts come later, in `lives()` | on `Works`, `Quits`, `Opens`, `BuysFirm`, `SellsFirm`, `Leads`, `Dies`: the rest of the year is settled by days, with `day_of` (section 8, step 2; wealth writes it first, it is `earns()` by days): old job back, new job in |
| M7 | `wrong()` allows a fault of `0.01 + money x 0.000001`; with the ledger `money` is always about 0 | the ledger's own measure: `0.02 + outside x 0.000002` |
| M8 | Two prices for a business: `acts.rs:462` (till + 0.5 a head) and wealth's design | one function in `work.rs`: till + 3.5 x the mean gain of the last three years + its house - what it owes, at least 0.3. Until it is there line's formula stays |
| M9 | `begins()` starts the life at New Year, but the game's first day is `start_day()`, some months later; the player would have been "nobody's" for that long | `begins(.., day)`: the act `Plays` carries the first day; the person is picked from the book of that morning, still alone and still with next to nothing |
| M10 | A saved state is refused as soon as any job card changes (`Lives::form()`, `keep.rs:196`). Every update would end every family | (maker) cards, marks and texts are written by name and looked up on loading. A card that is gone drops out |

**Done when**: `worldsim line` runs on the merged branch over an 1890 world, 60 years, four ways of playing, `wrong()` finds nothing, the ledger adds up in all years, and tests exist that fail without M3,
M5, M6 and M9.

## 6. What the player lives through
### The first hour
Winter or spring 1890, one small home: bed, stove, table, chest, candle; the pump is in the yard. 48 crowns. The landlord, who is a real person, wants the rent on Saturday. Outside: earth and cobbles,
carts, a train behind the roofs.
Two or three places within 250 m take somebody on. A carter lets one hold the reins. In the evening a coal yard stands open and dark. Both ways to money lie side by side; neither is praised or scolded.
Then bed, and the question:
*until tomorrow, until Saturday, or until something happens?* Summer goes by at the window and stops: *14 August. Your brother was hurt at work.* The family book opens: **3,204th richest of 6,100. After
you: nobody.**
### Four speeds of time
| speed | how fast | when |
|---|---|---|
| **Living** | an hour = 150 s | always, unless somebody asks for another |
| **Quick** | 3 or 10 times that | while the player holds a button: working, sitting, waiting. Drops back when somebody speaks to them or danger is near |
| **Passing** | a year = 36 s | from bed, chair or calendar. One sees one's own street from one's own window |
| **Years** | a year = 3.5 s, or as long as it takes to work it out | after a death without a grown heir, and in prison |

- The player starts it, the world stops it, any button stops it. Default is "until something happens". Nobody watches longer than 72 s at a time: after two empty years it stops on a birthday.
- **What stops it always:** birth, death, an illness that can kill, a wedding offer, a child turning 18, one's heir dying or turning away, police, fire, being robbed, losing or being offered work, one's
  business near its end, a debt called in; and the firsts of the city: car, electric light, tower.
  Ticks to choose: houses for sale one can afford, late rent, a friend in trouble, invitations. Everything else stands in the paper.
- No death while time passes without a warning day before it. The books give one already: age 60 days, heart and hunger 21, fever 6, accident 2 (`lead()`, `lineage/mod.rs`) **[F]**. What one does oneself
  kills at once.
- A life is then about 25 days lived and seven hours at the screen **[E, D]**.
### How I live
Four lines in the family book, filled in from what one did on the days one lived, changed by hand when one likes: **Work** (at the smithy, hard), **Money** (save; a house when there is 14,000),
**Evenings** (with Ada), **On the quiet** (nothing; a little; whatever there is).
While time passes they make the acts. The years may only go on with what the player has begun: they never marry them off, move them, hire them, sell their house or take a large risk.
`auto.rs` does this today for its simple players (`means_to(p, ways)`): turn its `Ways` into `Habits { work, money, evenings: [u32; 2], quiet }` and both use the same function.
### Who comes after
- In order: the names in the will (up to three), then husband or wife, then the children, the eldest grown one first. Brothers, sisters and friends only if named **[D]**. Whoever cannot stand one says no
  (below -0.2 **[F]**), and the book says so **on the day it happens**.
- **"After you: nobody. The house in Mill Lane, 14,300 crowns and the smithy would go to the town."** Stands in the family book from the first hour, and on the screen for three seconds before every danger.
- Children under 18 are not on the screen (rule of the project). In the kitchen there is the door post: a pencil mark with a date for every birthday; a coat on the hook, a slate. On the eighteenth birthday
  time stops and somebody stands in the door.
- One can hand over while alive: any day one may go on as any grown person of the household (`Leaves`, `Plays`).
### Dying with somebody there
Sound goes; a date, a place, a cause; no blood. One's life on one page, out of the books. The list of what there is, and one name that lights up; if there are several, one chooses. Three days later one
stands as the heir at one's own grave (burials exist, `src/doings.rs` **[F]**) and goes home.
If the heir is not 21: somebody real brings them up, what is theirs is left alone (`wait` **[F]**), the years run until they are.
### Dying with nobody there
One's own door, from the street. A clerk with a list. Neighbours carry out table, bed, clock, each with a new owner by name. The smithy: closed on 3 May, four people out of work. The houses, the money: to
the town. **Nothing is kept, and there is no trick.** Somebody paints another name beside the door.
Then the years, about 75 s, one picture that stands still: a kitchen with a door post, a window with the street. About twelve lines, half of a childhood, half of **what was yours**: *1919: your house is
sold to a baker. 1926: Holt's Smithy is torn down.* `tells`, `grew_up` and `tales` find them **[F]**.
At 21 to 22 one wakes in a home of one's own or at one's parents', with whatever work those years gave. Nobody knows who one was.
### What stays
| what | state |
|---|---|
| Grave with name and years | graves exist, but only the last ones that fit. Those of played lives and of whoever buried them stay for good (`src/doings.rs`, `src/works.rs`: a few lines) |
| House with a plate "built 1896 by M. Holt", firm with the name, street with the name | in the books and on signs already; the plate is new |
| Grudges and thanks | built: children take half of a strong tie to a played person or to whoever stands for them now (`hands_down` **[F]**) |
| Tales | built: weight halves in 30 years, 300 at most **[F]**. New: people say them, and the tie at a first meeting shifts by up to 0.15 |
| A thing with a past (the clock) | `Thing` knows its owner for played people only; the rest in step 7 |
| What the player did | must never be swept out of the books (`Lives::sweep`): keep every happening with a played person in it |

The proof is a count, not a script: after a rebirth at least **5 traces of the earlier life within 600 m of the new home**, 3 of them on the ways of the first two lived days. The test counts what is there.
If there are too few, more is remembered; nothing is placed.
### Two players
One clock; the slower one wins: living speed needs nobody's leave, everything faster needs both. A stop for one is a stop for both. If one dies without a grown heir while the other lives, the other is
asked. "Not yet": the dead one plays a grown person of a household meanwhile, whose years go by like
everybody's, until the child is 21. Nobody goes on as somebody who is being played; if everything went to the other player's person, the next in line goes on with what the household has.

## 7. Getting rich
The full tables with years, sums and odds are in `wealth.md`, sections 5, 6 and 9. They stand, with these changes and in this order.

**What every way has to be:** the money comes from somebody who then has less. It says who may notice. It brakes itself: only so much can be taken, victims buy locks, rivals come, helpers talk. Honest work
alone buys a house in a lifetime; rich means that others work for one, or a risk, or a father who left something.

| wave | legal | outside the law |
|---|---|---|
| **first** (acts are there or nearly) | work for pay, a business of one's own, buying one, houses and rent, marrying, inheriting, lending | theft from yards and shops, burglary, selling to a receiver |
| **second** | trade between places with a cart | smuggling past the dues, untaxed spirits, stolen vehicles, bribes |
| **third** | shares | fraud, forging, protection money and gangs, one large robbery |

**A way is a card** (`worldsim/ways/<name>.json`), read by the reader of the job cards, with the words `way, law, asks, picks, takes, leaves, caught, hand` (`wealth.md`, section 4). Once a year every grown
person looks at the few that are open to them. The player uses the same card, by hand or as a habit.
What a card needs and brings is worked out in one place, so odds are the same for all. The cards that exist ("theft" of the police officer and others) stay, but the thief in them becomes the person who did it.

**What one leaves behind.** Suspicion is what people think (one number for each person and place, falls by a third a year). Proof is pieces somebody holds: a face that was known 0.50 (at night 0.25), a
stranger seen 0.12, the thing found with one 0.35, a paper 0.35, a helper who talks 0.50, money nobody can explain 0.15, and by year prints
(1905), blood (1990), cameras (1995), phones (2005). They add up as 1 - (1-a)(1-b). From 0.2 questions are asked, from 0.4 the house is searched, from 0.6 one is taken up. Until talk gets round as a thing
of its own, "same home, same street, same work" stands for it.

**Law by year:** the six rows of `wealth.md`, section 8, but what counts first is 1856 to 1904 (an officer, a court, prison) and 1905 to 1959. The earlier rows are only read by history.

**Prison costs years, not minutes [D].** A thief loses 1, a robber 5, a killer 15 or more, at the speed "Years", with the house, the firm and the children outside going on without one. Or one plays a grown
person of the household meanwhile. No gallows for whoever is played; others by the cards that exist. The record stays 15 years: less pay, no office, no credit.

**What proven theft does to an heir [D]:** a thing or sum that is proven to be stolen goes back to whoever it was taken from. Nothing else is taken from an heir, no punishment is inherited.

**Balance to aim at** (a test, ten worlds, from step 8 on): one grown person in ten or fewer counts as rich (3.0 and more, with other houses); 0.5 to 1.5 % live partly from crime; 2 to 20 thefts a year for
1,000 people; the best way is not the same in more than 4 of 10 worlds; best legal and best illegal way within a factor of 2 at 61;
a line that only plays safe is not above 100 after 200 years. Marks on the way: 3, 10, 50, 300. There is no end to win **[D]**.

## 8. Steps
Every step is one pull request that leaves the game working. Test worlds: make one 1890 world once (`TODAY` = 1890, about a minute by maker's notes) and copy it.

**Step 0. One branch** (line; section 5, M1 to M7 and M9). Done when: as said there.

**Step 1. The whole idea, playable as text. The smallest thing that can be played** (line, about 300 lines)
- Files: `lineage/play.rs` (new), one line in `mod.rs`. `worldsim line <folder> play [player's name]` reads one line at a time from the keyboard or a file.
- Words: `day`, `week`, `until something`, `book`, `after me`, `look for work`, `for sale`, `who is near`, and every act in the text form it has (`works 312`, `weds 99`, `takes ...`). Each answer is at
  most eight lines: date, purse, what happened, "After you", and why something was refused.
- `after`, `goes_on_as`, `next_stop` from 4.6. Stops come from what is there: `events`, `omens`, `warned`, `ends`, `debts`.
- Tests: a file of lines is played twice and gives the same text; one that names an heir and dies; one that has nobody; the heir has every crown and every house the dead one had, less debts paid; after a
  rebirth the purse and houses of the old life are nowhere near the new one.
- Done when: somebody at a keyboard gets from 1890 over a death with an heir and one without to 1960 in under fifteen minutes, and nothing in it needs a graphics card.

**Step 2. Money is right in every month** (wealth)
- Files: `work.rs`, `ledger.rs`, `homes.rs`. `pub fn day_of(&self, p: u32, job: u32) -> Day { pay, left }`: what a day in that job pays, and what of it is left after dues, rent and living. Used by M6, by
  step 3 for the household, and by lending.
- `pub fn price_of(&self, f: u32) -> f32` (M8). `Firm` keeps its gain of three years. `Book::purse(p)` exact, not rounded (one function in `book.rs`, maker agrees).
- Tests: whoever works half a year has half the pay; sum of all is 0 in every year of a history, also with a player; wages by job: doctor above clerk above hand in 1800, 1890, 2000.
- Done when: a history until 1890 and one until 2026 add up in all years, no more than one in ten is rich, and not more businesses go broke than before (4,578 ever, 2,523 broke in maker's last full run of
  land 4711 **[F]**).

**Step 3. The game knows whom one plays** (line; `src/today.rs`, `src/saves.rs`)
- `LIFE: Option<Living>` becomes `Option<Played>`; `did`, `fell` go on working; new `today::does(Act)`, `today::would`, `today::me(player) -> u32`. A new game puts the player into the home of that person,
  with the face they have in the books or one made at the start.
- Saves: section 4.5. Old saves without a family load as before.
- The money of a lived day: act `Day(f32)`: what the household had left over today, less what `day_of` says is usual. Other side: `Shops`. So whoever lives like everybody ends the year with what the books give.
- Tests: save, load and go on gives the same morning; a year of days lived like everybody ends within 5 % of the year that was let pass; a killed player is dead in the books.
- Done when: new game, one wakes in the home of a real person of 1890, works a day, sleeps, saves, loads, and the books agree.

**Step 4. Time that passes** (line for `Habits`, `next_stop` and `src/family.rs`; views for the lines in `main.rs`)
- The clock gets a pace: `family::pace() -> Pace { Living, Quick(3 | 10), Passing, Years }`. Walkers, traffic and weather read it. Above `Quick(10)` nobody walks: the street is shown, vehicles and people
  are begun anew at the stop.
- The year is worked out ahead on a thread while it is shown; the picture never runs past what is known.
- Tests: a year let pass has every stop on its day; no wait over 72 s; habits never make an act of the kinds marrying, moving, selling, killing.
- Done when: ten years pass at the window with stops, and what stands in the family book fits the books.

**Step 5. Death, heir, nobody, 21 years** (line, `src/family.rs`; buildings: the city can be exchanged)
- Screens: the life on one page, the choice of the heir, the list of one's things with names, the kitchen with the door post. The burial uses what `doings.rs` has.
- After the years `Living::city()` is loaded as it stands then: `downtown::TOWN` is a `OnceLock` **[F]**, so today a second city can never be loaded.
- Tests without a card: the order of the screens for all cases of section 6; the wait is shown for each year; loading a second city frees the first.
- Done when: from the last breath to acting again it takes under 4 minutes with an heir and under 5 without, on the user's PC.

**Step 6. Theft, burglary, receiver, police, prison** (wealth: `ways/{mod,cards,cases,law}.rs`; line: the acts)
```rust
pub struct Case { pub id: u32, pub way: u32, pub by: u32, pub of: Side, pub day: i32, pub much: f32, pub what: u32, pub left: Vec<Left>, pub ends: Ends }
pub struct Left { pub piece: Piece, pub who: u32, pub until: i32 }                 // who holds this piece of proof, and how long it lasts
pub enum Ends { Open, Never, Fined(f32), Locked(i32) }
impl Sim { pub fn case(&mut self, way: u32, by: u32, of: Side, much: f32, what: u32, left: u16, day: i32) -> u32; pub fn locked(&self, p: u32, day: i32) -> Option<i32>; pub fn thought_of(&self, p: u32, place: u32) -> f32; }
```
- Acts, with `RULES` 2: `Takes { way, of, much, left: u16 }` instead of a yes or no for "seen"; new `Steals { way, what, worth, of, left }` for a thing or a vehicle (**today nobody can take a thing, only
  money [F]**); new `Does { way, stake, went: u8, left }` for ways without a victim by name (trade, smuggling); `Kills(who, How, left)`; `How` gets `Road`.
  `way` is the key of the card's *name*, not its place in a list, so that a new card changes no old game.
- Whoever is locked up: no work, no wedding, no child; may write a will, pay, be visited.
- Tests: a burglary by hand and the same by card end alike over 1,000 dice; each theft leaves the victim exactly as much poorer; a known face in 1890 leads to a court more often than an unknown one; nobody
  under 18 is ever a victim, helper or prisoner; an accused who did nothing can be convicted, seldom.
- Done when: a week of a real case can be read in the books, from the deed over the search to the sentence or to nothing.

**Step 7. The world remembers, where one can see it** (line; a few lines in `src/doings.rs`, `src/works.rs`)
- Graves that stay, the plate at the house, tales people tell, `Thing` for the clock and the like when it goes to somebody who is not played (list of at most 2,000, the oldest worthless ones drop out).
- Test: the count of traces of section 6, over 20 rebirths in 3 worlds.

**Step 8. The second and third wave of ways, and the balance in ten worlds** (wealth). Trade needs a cart; stolen vehicles need step 8 of `CARS_AND_TRAFFIC.md`.

**Step 9. Two players** (line and views). Tests: both in one home, both in two; one dies in each of the cases of section 6; both in one night.

**All along:** `worldsim line` with its simple players over 200 years in ten worlds, poor and rich, with and without heirs. Each builder runs the shortest one that shows their point; the ten worlds only
before a pull request of steps 0, 2, 6 and 8.

## 9. What is needed from whom
| lane | what |
|---|---|
| maker | merge `city-maker-3` first and soon: everything waits for it. M10. `Book::purse`. Agree to the lines in `people.rs` and `keep.rs` (M1, M4). Say what a year costs with the city in it, for 1890, 1950 and 2020. Work near home (see the traffic document) |
| wealth | `day_of`, `price_of`, `open_firm` as in M3. `ways/`. Leave `die()` and `keep.rs` to line at the merge |
| life | the household gets its money from the purse and its day's difference goes back as one act. Things of 1890 (stove, pump, chamber pot, lamp): the 47 cards are all of today **[F]** |
| buildings | `TOWN` that can be exchanged; homes of 1890 inside |
| views | the hook for the pace of the clock; the screens of `family.rs` drawn in both halves |
| cars, traffic | the vehicle of whoever is played, taking a vehicle, death on the road (their document) |
| the user's people agents | nothing new; later a burial walk and carrying furniture |

## 10. Thrown out, and why
- **The three cradles** (A): either the child is protected or one in four players buries it. **Newcomer from the sea** (B): knows nobody, belongs nowhere, and ships have stopped long before 1890.
- **A second set of rules or prices for the player**: the first thing players find out. **Money for days played**: then playing would be the best trade; the act `Day` prevents it.
- **Working the whole past out again on loading**: minutes of waiting, and every update would change a grandmother's life.
- **Acts that count only from next New Year** (B's cheap way): the one you marry in April could marry somebody else in June.
- **A tenth lost at an heir's**: against "everything". For everybody else a tenth goes to the town, as wealth has it.
- **Hanging the player's person** (`wealth.md`): one die would end a life of seven hours. **Half of proven loot taken from the heir**: hard to understand; the thing itself goes back, that is enough.
- **A goal that ends the game; brakes by rule against the rich; drugs besides drink and tobacco; arson and bombs; any instruction that would work outside the game.**
- **Percentages on the screen.** One is told what one can see: "The lamp is out. Their dog is in the yard."

## 11. Decided here until the user says otherwise [D]
Husband, wife and children count as heirs without a will. The first home is one to live in, not one to sell. Up to three names in a will. Killing for gain is possible, but whoever gains is suspected first,
and a convicted heir gets nothing.
No blood. Nobody under 18 is robbed, threatened, locked up or seen. The years after 2026 have the law and the vehicles of 2026.

**For the user alone** (with my answer): in which year it begins (1890); how long a life takes at the screen (about 7 hours); whether one can go back after a death (no, but it can be chosen at the start);
how hard the law is (prison that costs years, no gallows).

## 12. What can go wrong
1. **Taking back the rest of a year for somebody who lives** (`fallen.rs`, `taken_back`) is the most delicate code in it. Its test is the one that matters: the book of a morning before and after an act of
   that day is the same up to that day.
2. The ledger changes 300 years of balance. Measure it alone, before the line comes on top.
3. 25 lived days may be too few to grow fond of anybody. Then more of them come in twos and threes. The text game of step 1 tells us before anything is drawn.
4. "How I live" can become a menu one plays instead of the city. It has to fill itself in.
5. Three branches that stand apart for days get harder to join every hour. Step 0 comes before everything.
6. Loading a second city may take longer than the 75 s. Then the lines about what was yours fill the time.
