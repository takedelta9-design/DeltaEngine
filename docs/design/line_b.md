# The family line, proposal B: the world first

**How to read it.** **[F]** is a fact from the code or a log. **[P]** is my proposal. **[U]** only the user can decide; the questions are at the end. File and line: `people.rs:439` is
`worldsim/src/people.rs` and the others lie in `worldsim/src/people/`, all as on the base branch (41bef27). **m457** after it is the line in lane 1's workspace (943cb83), where it moved.
Files of the game are written with `src/`. Money: the books count in years' pay; one year's pay is 6,000 crowns, a day's work 24 (`book.rs:172`, `lives.rs:23`: 250 working days).
Nothing was compiled or run for this. Speeds are from old logs, sums from the formulas in the code.

## 1. The idea in ten sentences
1. The player is one row among all the others in the books, with the same rules, the same prices and the same rent. There is no second set of rules.
2. The one difference is **who decides**. For everybody else the dice marry, move, change work, buy and retire. For whoever is played they do not; the player does.
3. What the player does is a line in one dated list, the **acts**. The running year is worked out again from New Year with that list, on the day each act happened. Days already seen stay as they were.
4. A played day brings what an ordinary day in the books brings, plus or minus what the player really did differently.
5. Death is an act like any other. What is left goes to somebody on that same evening, by will, else by law.
6. **The player follows the estate.** Whoever gets it is played next. If nobody the line can go to is there, the estate goes its lawful way and the player is born again.
7. If the heir is not 21 yet, the world runs on by its own rules until they are. They become what those years make of them.
8. Being born again picks a child that the books really had, and that lived to 21. Nobody is invented.
9. Earlier lives are not a list of trophies. They act: as graves, houses, firms with a name, debts, grudges that children take over, and tales that get weaker.
10. The state of the land at each New Year is saved, not worked out again, so that no update can rewrite a past that somebody has played.

## 2. What the user has settled, kept to the word
| the user's words | here |
|---|---|
| begin in the old days, with a basic home, spawn at home | a new arrival with one small house of their own and 600 crowns; the game begins inside it (section 4) |
| get rich by any means, legal or illegal | every coin comes out of somebody's purse or till, so every means works and has consequences (5, 6) |
| a child or somebody you can change to inherits everything | one heir gets 100 %, also the debts and the enemies (7) |
| nobody: you lose everything and are born again as a child | nothing is carried over, not even a coin (8) |
| 21 years are worked out, then the world picks up and goes on | about 5 seconds in 1850, about 50 today (8, 11) |
| the world remembers your previous lives | section 9 |

From the plan and still so: nobody plays a child, one can switch to anybody of the household, two players anywhere, no story is written anywhere, nobody under eighteen has a body.

## 3. How the books work, and what follows from it
| [F] | where | what it means for the family line |
|---|---|---|
| A year is worked out in **phases** (deaths, weddings, births, moves, houses, work ...), not day by day. Every event gets a day; `busy` keeps one person's events in order | `people.rs:778` m806, `day()` 336 m351 | Something a player does in April cannot simply be put into the phases: they would change what happened in February |
| Only the last phase runs in the order of days, and there a killing is put in **before anything of that day** | `lives.rs:469`, 536–543 | This is the one place to put every act of a player in |
| A killing first takes back all that the dead would still have done that year, then they die | `fallen.rs:42–146`, 148–181 | Half of what is needed is there. It has to work for the living, too |
| The living world keeps the state at the last New Year, works out the running year and shows it as of this morning | `living.rs:61–83`, 93–217 | Fits as it is. A year that is over never changes (`src/today.rs:46`) |
| Two inputs from outside: `Deed` (helped somebody) and `Fall` (killed somebody) | `lives.rs:77`, `fallen.rs:12`, `src/today.rs:44`, 57 | They become two of about two dozen kinds of act |
| Everybody's chance comes from a number of their own (`key`), the matter and the year | `dice` `people.rs:312`, `child` 534 | One person more changes nobody else's luck |
| A person's place in the list can shift if somebody else is born before them that year | `sane.rs:132` | Acts name people by `key`, not by place in the list |
| When somebody dies, the partner gets 90 % of the purse, else the children in equal parts. 10 % vanishes; **without partner or children all of it vanishes** | `people.rs:439–479` m457 | Not "everything", and money falls out of the world |
| Houses go to the partner, else the children in turn, else a parent, else brothers and sisters, else the parish | `homes.rs:238`, 252 m260, m274 | This is the law. It stays |
| A business goes to the fittest of children, partner and staff between 18 and 68; if there is nobody, it closes | `work.rs:187–230` m200 | A child of seven cannot get one, and who gets the house need not get the shop |
| Whoever owns a business leads it and has only that one job | `Firm.owner`, `work.rs:14–31`, 109 | Nobody can own two shops. That is the end of "get rich" until it is changed |
| Children left alone go to kin of 18 or more, else to somebody under 65 nearby | `guardian` `people.rs:497` m515 | Good for the heir of seven, as it is |
| A saved game holds the seed and the acts; everything since the end of history is worked out again on loading | `src/saves.rs:46`, 141, 145 | 176 years at every loading: far too long (11) |
| `YEARS` (300, m299) means "history is over, the game has begun" **and** "the land is full" | `people.rs:36` m39 | Two numbers from now on (12) |

## 4. The player in the books
**How a line begins [P].** A new arrival from over the sea, as the books already have them (`stranger` `people.rs:570` m588, `Kind::Came`), alone, 21 to 35 as chosen, with looks and name from the
character creator. One home of the smallest kind that they put up themselves (`raised` `homes.rs:81` m84: worn by 0.18 to 0.38 from the first day, so the roof is the first worry), 0.1 years' pay = 600
crowns, no work, no kin. So the first life has **no heir at all**, and the user's goal is there from the first evening without anybody having to say it.
Taking over somebody who already lives there would also work, but then strangers are your sisters and you own a past you never lived. Ships stop in 1866 (`people.rs:1093`: years 3 to 140), so this arrival
is an act of its own and does not depend on them. On which day: any; today it is a June morning (`src/main.rs:170`).

**A name [F/P].** Names are numbers into lists of the peoples (`called` `people.rs:327` m342, `family` m347, `book.rs:341`). For typed names the land gets its own short list; numbers from 0xFF00 on point
into it. The family name goes to children by itself (`child` 534), and a business keeps the family name of its founder (`work.rs:14–31`), so "Moreno's bakery" needs no further line of code.

**Who is played is "held" [P].** A list `held` in `Sim`, at most two people. For them the phases leave these decisions alone:

| nobody decides this for them any more | where |
|---|---|
| marrying, or being chosen | `single` in `weddings` `people.rs:930` m960 |
| having a child (unless they have said they want one) | `births` 1005 m1035 |
| moving away, founding a place | `moves` 1045 m1071, `settle` 1113 m1120 |
| looking for work, retiring, leaving out of fear | `work` `work.rs:236–257`, `hearts` `lives.rs:640` |
| taking over a business, taking in an orphan: they are **asked** | `heirs` look `work.rs:196`, `guardian` `people.rs:497` |
| buying, moving to something better, putting money into houses | `lived_in` `homes.rs:444`, 453 m474, m483, `investor` 130, `estate` 289 |

What **others** do to them goes on: the rent and what is owed, notice and being put out at New Year (`out_they_go` 504), being laid off (`work.rs:451`), a business going broke (448), illness, fire, theft,
being named an heir by somebody else. Troubles come as things that wait (`Open` `lives.rs:69`, 1112), which the game can already show.
Whoever is not played any more (switched away from) gets the ordinary rules back from the next New Year on.

**Switching within the household [P]** is the same thing as going on with an heir, only that nobody has died: `Plays` ends for one and begins for the other. From 21 on, like everything here.

**Marrying, children, somebody chosen [P].** To marry: they have to like you (a tie of 0.35 or more), be free and not kin; the act `Wed` then does what `wed` does today (`people.rs:972`). A child: the couple
says so, and from then on `births` throws the same dice as for everybody (0.40 a year below 30, less in later times and in a full land). **Adopting** an orphan (`Kind::Taken`) puts them into the will by itself,
so somebody alone or a couple of two women can have an heir as well. **Choosing** somebody: they must be alive, at least know you (a tie of 0.25) and say yes. Up to three names, in order.

## 5. A played day and a year that is worked out
**The acts [P].** One type instead of `Deed` and `Fall`: day, minute, who, what, whom or what it concerns, how much, who saw it.

| act | what the books do with it | whose rest of the year is taken back |
|---|---|---|
| Comes, Plays, Leaves | a new person; held from that day on; or not any more | their own plans after that day (the dice may have married them off for June) |
| Wed, Wants a child, Takes in | `wed`; a mark for `births`; `enter` and `Kind::Taken` | the other one's wedding, move and new work later that year |
| Moves, Buys, Sells, Lets | `shift` 420, `gets` `homes.rs:63`, `lets` 95, the deed in `deals` | what would still have happened to that house |
| Starts work, Leaves it, Opens, Buys or Sells a business, Puts somebody in charge | `start`/`stop` `work.rs:109`, 124, `open_firm` 602 | that person's new work later that year |
| Pays, Takes, Owes, Pays back | from one purse or till into another; `Takes` is theft, a bet, a bribe, a robbery | nobody's |
| Helps, Kills | as `Deed` and `Fall` do now | as now |
| Names (the will), Dies | section 7 | all of the dead one's |

**Taking back [P].** `fall()` is split: (a) take back the rest of the year of these people and houses (`fallen.rs:52–146`), (b) what the death does (148–181). That others stay where they live
when a move is off is there already (`stay` 207); new is that somebody *living* keeps the job, the home and the purse they had that day. Why not simply tell the phases beforehand? Because one wedding less in June changes how many live there, and with that who is laid off in February.
The phases must run as if nothing had happened, or days already seen would change. This is the largest single piece of work in this proposal.

**The day itself.** An act shows at once in the game (as a killing does today, `fallen` in `src/today.rs:40`), and in the books as soon as the year is worked out: 2 seconds with 51,500 people, a fraction with 5,000.

**Money: what the two say today does not fit [F].**
- In the books somebody with work puts aside 0.06 to 0.12 years' pay a year, **1 to 2 crowns a day**, whoever has none loses 0.33 a day, and 1.5 % of everything goes on living better (`work.rs:319–325` m337).
  Between two New Years the purse is a straight line (`living.rs:212–214`).
- In lane 4's homes a portion of food is 0.45 crowns (`household/choose.rs:464`), and the household's money only ever goes down (`household/run.rs:103`, 142): no wage comes in yet, no rent goes out.
  With 24 crowns of wages added and 3 or 4 spent, a played working day would bring **20 crowns, about 13 times** what the books give. Playing on quietly would be the best way to get rich, and a neighbour's year a lie.

**One rule for both [P].**
`booked today = ordinary day of the books + (what I had left over today - what people like me have left over on such a day)`
"People like me": works or not, no, one or more children. Lane 4 measures the second part over 2,000 households. Who lives like everybody gets exactly what the books give. Who skips the tavern keeps those
3 crowns; who works a double shift, sells a table, robs a till or loses at cards has the whole difference. On days that are not played only the ordinary day counts. So:

| a year of somebody with work, middling diligence, 600 crowns to begin with | crowns |
|---|---|
| nothing played: 365 ordinary days of 1.5, less 1.5 % of what there was | 600 + 540 - 9 = 1,131 |
| 20 of the days played like everybody | the same |
| 20 played, on 5 of them 12 crowns earned on the side, once 90 taken from a till | 1,131 + 60 + 90 = 1,281, and the shop has 90 less |

**Large sums are never "ordinary".** A house, a business, a gift, a theft, a fine: each is an act with a giver and a taker. "Out of nowhere" and "to nobody" are allowed only for the parish chest (`Place.chest`
`people.rs:211`). `gives` (`lives.rs:1550` m1552) already never gives more than there is; the bill for work does not (1078 lets somebody be up to 240 crowns short, 1151 pays the worker in full all the same). For
held people that has to be exact. An income of a year is spread over its days: rent and wages by the day, an owner's share not all at once as now (`work.rs:444` m463).

**How time goes by [P/U].** One day is an hour, so a year played through is 365 hours and a life of 45 years more than 16,000. Most of a life has to pass by itself. Three speeds: *play* (a day is an hour); *let it go by*
(about a day a second, stops when somebody is ill, a letter comes, the rent is due, a child is born, you are attacked); *years go by* (prison, the sea, waiting for a child to grow up). While it goes by the
held person goes to work and lives like everybody, but **decides nothing**. How much of a life one wants to play is the user's to say.

## 6. Property, businesses, debts
- **Houses [F]:** any number each (`owns`), each with price, rent, tenants and history. A middling house costs 2.4 years' pay = 14,400 crowns, rent is 4.5 % a year = 648 (`homes.rs:10–12`). In lane 1's city of 2025 43 %
  live in their own, 56 % rent. Whoever only works and saves needs 24 to 60 years for one, by the diligence they were born with. That is why a line, a business or a crime is needed.
- **How rich is rich [F]:** in the same world, of the grown-ups asked every 20 years from 1826 to 2006, half had 1,500 crowns or less put aside, one in ten more than 35,000, one in a hundred more than 468,000. The game can say "one of the
  richest 200 of the city" and it will be true.
- **Businesses [P]:** a new field `belongs` beside `owner`. Empty: whoever leads it owns it, as now, for all of history. Filled: the owner's share of a good year (25 % of the gain, `work.rs:444`) goes four fifths to
  whom it belongs to and one fifth to whoever leads it. Now one can own ten businesses, buy one, put a manager in who is good or steals, and a child can own a bakery that the old foreman runs.
  When a leader dies and it belongs to somebody, `heirs` looks for a new leader and does not close it.
- **Debts [F/P]:** there are only rent owed on a home (`Home.owed`) and a till below zero. New: a list of debts, from whom, to whom (a person or a bank; banks are businesses with hundreds of people), how much, how much a
  year, what stands for it. Whoever does not pay loses what stands for it, and good will.
- **Outside the law [F/P]:** the police have cards for theft, brawls and bribes, with "caught" and "police record" as marks (`jobs/police-officer.json:49`, 111, 359), but there the one who is caught is drawn by chance. The act
  `Takes` puts a real name in. If nobody saw it, nobody knows. If somebody did, the card runs with the player as the one looked for. Prison is "years go by" with the house and the children outside.

## 7. Dying, and who gets it
**An evening in March [P].** Somebody is shot on 14 March 1871 at 22:10.
1. The game knows at once. The act `Dies` goes on the list. The year 1871 is worked out again: 1 January to 14 March come out as they were, the dead do nothing after it, and nothing that hung on them happens.
2. On 14 March, in the same run, the estate goes to the heir, whole: houses, purse, businesses, debts, ties, name.
3. If the heir is 21 or older, `Plays` begins for them on 15 March. What the dice had planned for *them* from then on is taken back as well, for now the player decides. The game goes on that morning, in the heir's home.
4. The rest of 1871 is a year like any other. The dead lie where the place buries its people (`src/towns.rs:128`), the heir can stand at the grave, and those who come are those who had a tie to them.
5. If the heir is a child, or nobody is there, 1871 is finished, then the years run (8). Play begins on the 21st birthday, whatever day of the year that is, with that year worked out up to that morning (`living.rs:61–83`).

**The order [P].** One function for everybody in the land, `estate_of(person, day)`, instead of the two that now share it out (`people.rs:439–479` and `leaves` `homes.rs:252`). It knows only a will and the law.
What is special about a player is one question on the evening of the death, and the answer counts as a will:

| | who gets it | for whom | does the player go on as them? |
|---|---|---|---|
| 1 | the first name in the will who is alive and says yes: all of it | everybody | yes |
| 2 | no will, but a husband or wife or children: the player is asked which **one** of them. Nobody of 21 or more among them: the eldest child | only who is played | yes; a child after the years |
| 3 | the law as it is (`next_of` `homes.rs:238`): husband or wife, else the children in equal parts, else a parent, else brothers and sisters | everybody else, and a player for whom 1 and 2 find nobody | **no**: they get it, the player is born again. (A brother can be *chosen*, says the plan; then he is in row 1) |
| 4 | nobody: the purse goes to the parish chest, the houses to the parish | everybody | no, born again |

- **Everything means everything.** A will gives 100 % to one. The law takes a tenth, as now, but it goes into the parish chest and does not vanish. So a will is worth making for anybody in the land; the rich ones among the
  others can make one later by the same rule. Businesses go along: the heir leads them, or somebody of the staff does it for them (`belongs`, section 6).
- **Debts** come along, also when they are more than the estate. **Enemies and friends:** whoever felt strongly about the dead (a tie of 0.3 or more, either way) feels 0.6 of it about the heir. **Name:** half of it.
  **Punishment** does not: it ends with the dead. What was stolen and is found goes back.
- **A widow who gets nothing** because a friend was chosen stays in the house as a tenant, her tie to the heir falls by 0.5, and the lawyers' card "will that is contested" (`jobs/lawyer.json:46`) turns up on its own.

**The special cases:**
| case | what happens |
|---|---|
| **An heir of 7** | `guardian` finds who takes them in; the will may name somebody. Everything is in the child's name until 21: houses are **not sold** (today a tenant with the money may buy with a chance of 22 % a year, `homes.rs:444`: over 14 years 97 %), rent goes into the child's purse and repairs come out of it, the purse is not nibbled at (today 10 years' pay would be 7.8 by then), a business gets a leader from its staff |
| **An heir of 18 to 20** | the same, for at most three years: 21 is the user's number, everywhere |
| **The heir dies the same night** | everybody who falls on one day is dealt with together (`falling`, `fallen.rs:148`), so the dead are passed over: next name, then the law. If the heir dies a week later, *their* will and *their* kin count, as for anybody. The player follows the estate |
| **The child dies on the way**, at 12 | by the formulas of `deaths` 6 of 100 between 7 and 21 around 1850, 1 of 100 today, without epidemics and accidents. The child's own heir is next: a brother or sister. If there is none, born again, counted from *that* day. No protection, but the screen says how likely it is |
| **The chosen one has died before, moved away, or hates you by now** (a tie below -0.2) | they say no: next name. The game says so on the day it happens, not only at the grave |
| **The heir is in prison or ill** | played as they are |
| **The heir killed the dead one** | if somebody saw it, they are passed over |
| **Switched to the wife, and she dies** | her husband is there to go on as. Nothing special |

**Dying of illness and age [P/U].** For everybody the year has one throw with a day (`deaths` `people.rs:885` m915; at 45 in 1850 about 1 in 100, at 65 about 3 in 100). For whoever is played the same chance is spread over the
days and thrown with what is true on that day: being ill, tired, seen by a doctor. So a good life lowers it and the end never comes out of a clear sky: an illness shows before it kills (`Case.shows`). By these formulas alone
somebody of 21 lives to about 67 in 1850 and 76 today; epidemics, work and bullets take their part of that.

## 8. Born again
1. The year of death is finished and 21 full years are worked out (`goes_on` `people.rs:765` m793), with nobody held (or only the other player's person).
2. **Then** the child is picked: all who were born in the city in the 365 days after the death, are alive and live in the land. In one test land 191 children were born in 1851, so there is always a choice. The dice for it
   hang on the seed, the dead one's key and the day: the same game gives the same child.
3. Play begins on the 21st birthday, in the home they live in, with the parents, brothers and sisters, work, purse, friends, fears, perhaps the husband those years have given them. After five years of work that is about 0.3 to 0.5 years' pay.

Why pick afterwards? In 1850 about 24 of 100 children die before 21 by the formulas (2 today). If the child were picked first, either it would be protected (then the world is not first any more), or one player in four would be born, buried
and born again. The player does not notice: first comes what became of the old life (funeral, who got what, who moved in), then the years with their news, and at the end "You were born on 3 May 1872, the third
child of a carter in Mill Street", with five lines of a childhood that is really in the books. **[U]** Fate, or a choice of three such families.
**What is lost:** everything. No coin, no house, no skill, no friend. **Nobody knows** that it is you. Only the player's own book of lives does, and on the map one's grave and one's old door. If the new family is rich, that is luck, by the same dice.

**What the screen shows.** One year a second at the most, so that one can read: the largest news of the year (`Sim.news`), what happened to the old house, the firm, the heir. The pictures are of the city as it grows (lane 1's plan of any day).

## 9. What stays of the earlier lives
| | today [F] | new [P] |
|---|---|---|
| that you lived | every person, wedding, child, job and home stays for good (`all`, `events`, `spells`) | which days of whom were played: a list `lives` in the line |
| your houses | who had each built, bought, let and left it (`deals`, `built`) | nothing. "Put up by Ana Moreno in 1850, in the family until 1903, now let to five people" is already in there |
| your business | founder and family name stay with new owners (`Firm`) | nothing |
| your grave | every place buries its dead, and one can read there who lies in it (`src/towns.rs:128`, `src/doings.rs:190`) | a mark on the map; who paid for a stone |
| a street | lane 1 calls streets after the founder and after families whose business had 12 people or more (`fame`, settled.rs m183) | nothing. Somebody who does that gets their street by the same rule as all |
| what people felt | up to 8 memories each, fading: anger to a third in 2.2 years, fear in 9 (`lives.rs:21`); every ten years whatever nobody remembers is deleted (`sweep` 329) | what the player did or had done to them is kept from `sweep`, and the next two |

- **Children take over what their parents felt [P].** A rule for everybody. When somebody dies, their children get half of every strong tie (0.5 or more) they had to somebody living, or to that one's heir. Example: in 1851 you put a family into
  the street: -0.55, a number of today (`homes.rs:538`). The father dies in 1874 and his son has -0.28. By then your daughter has your houses: 0.6 of it, -0.17. He greets her coldly, is slow to work for her, and
  if a thief is looked for he remembers. Do worse, and the grandson still knows. Nobody has written a feud.
- **Tales [P].** One small list for the land, 300 at the most. A thing gets in that at least five people held to strongly when it happened, or that was large news, whoever did it. A tale has a place, a weight and whom it is about; the weight halves
  in 30 years. Who knows it is not stored but worked out from their number: everybody whose family was in it, else as many of the place as its weight says, a third of that elsewhere. It moves a first meeting by up to 0.15, and it gives people something
  to say (`weighs` `past.rs:173` finds only their own memories now): "My grandmother always said old Moreno never paid a mason in his life."
- **The book of lives.** A page for each life: born, died, of what, the richest day, what was built, who was helped, who was wronged, what of it still stands today. All of it out of the books, nothing written by hand.

## 10. Two players
- One world and one clock. A person is played by one of them only, at most two are held. At the start: both in one home (a couple, brother and sister, friends) or in two.
- **Both in one family.** They can inherit from each other, but nobody can go on as somebody who is being played. If A dies and B is the heir, B gets everything, and for A the next name counts, else a grown person of that household, if B agrees, else A is born again.
- **Years can only go by for both.** While A waits for an heir to grow up or to be born, the one who lives chooses: go on together (B's person ages those years too, lives like everybody, decides nothing), or first go on playing, while A looks on
  or plays somebody of B's household. Then A's child simply grows up while B plays. **[U]**
- Both die the same night: they are dealt with together, and the years run once until both can go on: the later of the two days.

## 11. Saving, speed, the same every time
**Measured [F]** (old logs, before lane 1's city): a year with 51,500 people takes 1.8 to 2.1 s and comes out the same twice; reading the state 0.8 s; a morning 0.1 s; the state is 44.5 MB with 108,500 people of whom 51,500 live. Lane 1's whole histories took
285 s (54,662 people at the end) and 430 s (67,490), with two threads allowed.

| 21 years | people | about [P, from the above] |
|---|---|---|
| from 1800 | 1,700 to 4,400 | 2 to 4 s |
| from 1850 | 4,600 to 13,500 | 5 to 9 s |
| from 1900 | 13,500 to 28,500 | 14 to 22 s |
| from 2005 | 50,000 to 55,000 | 45 to 50 s; with 67,000 people 60 to 70 s |

"In a minute" is met without making anything faster; it needs all four threads (now two, `src/today.rs:110`), which is all right because nobody plays meanwhile. Lane 1's city may cost more: **to be measured before this is built on.**

**What is saved [P].** Today's way (seed and acts only) would mean 5 minutes of loading at the end of a long line. Worse: a state can only be read by a program with exactly the same job cards (`keep.rs:189`, `form` `lives.rs:213`), and the same acts under new rules
give another past. So:
- A folder for each line: the state at the last New Year (`Living.kept`, a few MB in 1850, 45 to 60 MB today), the two before it as a reserve, and the city's plan.
- In the saved game the acts of the running year, what is on the person right now, the book of lives. Acts of years that are over are kept only to be read.
- Cards are written by **name**, not by number, and translated on loading; a card that is gone is dropped quietly. Without this every new version ends every family line.
- **The same every time:** the same New Year's state with the same acts gives the same year, bit for bit, on any number of threads. Loading again and doing the same gives the same death on the same day; going to the doctor first does not.

## 12. What changes, and what stays
| what | where | how |
|---|---|---|
| `YEARS` becomes two things | `people.rs:36` m39 | `FULL` (299: the land is full; the curves `people.rs:1008` m1036, `lives.rs:26`, `grows.rs` m69–80) and `Sim.begun` (the year play begins) |
| ... where the start of play counts | `people.rs:371`, 781, 1442, 1463, 1507, 1519, 1533, 1650 (m386, 809, 1451, 1472, 1516, 1528, 1542, 1667); `lives.rs:1112`, 1143 (m1114, 1145); `homes.rs:480` m510; `living.rs:43` m45; `book.rs:233` m235; `src/today.rs:69`; `src/folk.rs:1727`; `sane.rs:30`, 97, 161 | `begun` instead |
| ... what must **not** stop when play begins | `settle` 1114 m1121, `roads` 1211 m1218, `ways` (`grows.rs` m80) | stop at `FULL`. Else a game begun in 1850 never gets a university or a motorway |
| `Sim` gets `line`, `debts`, `tales`, own names; `Firm` gets `belongs` | `people.rs:277–308`, `work.rs:14–31`; written in `keep.rs:166`, 174, 183 | new parts of the state |
| `Act` for `Deed` and `Fall` | `lives.rs:77`, 536–543; `fallen.rs:12`, 33; `living.rs:25`, 46, 52 | one list; the same hook |
| `fall()` split into taking back and dying | `fallen.rs:42–181`, `unborn` 183, `no_work` 279, `left_behind` 325, `passes_on` 371 | taking back also for the living |
| `die` and `leaves` share out through `estate_of` | `people.rs:439–479` m457; `homes.rs:252` m274 | will, law, chest; nothing vanishes |
| who is held is left alone | the table in section 4 | one line each |
| `lived_in`: a house of somebody under age is not sold | `homes.rs:444` m474 | one line, for everybody |
| putting aside: not for what is held for a child, by the day for who is played | `work.rs:319–325` m337; `living.rs:212–214` | |
| profit and new leaders by `belongs` | `work.rs:187` m200, 444 m463; `fallen.rs:371` | |
| `deaths` for who is played, by the day | `people.rs:885` m915 | same chance over the year |
| `sweep` spares what belongs to a played life | `lives.rs:329` | |
| names of one's own | `people.rs:327` m342–349, `book.rs:341` | |
| cards by name in the state | `keep.rs:174–189`, `lives.rs:213–222` | |
| many years at once, telling of each | `living.rs:61` m63 | a new function beside `book` that calls back after each year |
| the game's side | `src/today.rs:20–72`, `src/saves.rs:46`, 137–147, 245, 266 | acts, the folder of the line, all threads while years go by |
| **new:** `worldsim/src/lineage/` | | `mod.rs` the line and its lives; `acts.rs`; `will.rs`; `years.rs` growing up and being born again; `ledger.rs` the money of played days; `tales.rs`; `sane.rs` |

**What stays as it is:** the order of the phases and all their dice for everybody else, `child`, `wed`, `guardian`, `next_of`, `gets`, `raised`, `start`, `stop`, `morning`, `ahead`, the job cards, the pages of the book, and `Living.book`'s way of keeping New Year and working out the
running year. **A world nobody plays in comes out exactly as before**, except for the tenth that now reaches the parish and the children's ties. The outbreak's `By::Risen` is already gone in lane 1's workspace.

## 13. How one knows that it is right
A player that follows simple rules (work, save, buy, marry, name an heir; another that robs; another that does nothing) goes through 200 years in ten lands. After every year:
1. **No money out of nothing:** what a line has = what it began with + ordinary days + all its acts, to the crown; every act has a giver and a taker. The check in `houses()` (`homes.rs:360` m386) for acts as well.
2. **No heir who is dead, played twice, or under 21 on the day play begins.**
3. **No life that is forgotten:** each has a day of death, a cause, a place it lies in, and a page; whatever it owned has exactly one owner on the day after.
4. **Days already seen stay:** a book of the morning of day d before and after an act of day d are the same up to d. (`sane.rs:91` and 154 do this for deeds and killings.)
5. **Twice the same**, on one thread and on four, and also with saving and loading in between.
6. **The world does not notice:** with a player who does nothing the land has the same number of people after 50 years, give or take 3 %.
7. A year of played days lived like everybody ends with the same purse as the year in the books, give or take 5 %.
8. All cases in the table of section 7, each on purpose, in a small land.

## 14. In which order
1. `FULL` and `begun`, the state with cards by name (with lane 1). 2. `held`, `Comes`, `Plays`, an own name: one can live in the books. 3. `Dies`, `estate_of`, the years, being born again: **the user's idea can be played from end to end**, still without wedding or shop.
4. Taking back for the living; `Wed`, children, buying, work. 5. The money of the day (with lane 4). 6. `belongs`, debts, `Takes`. 7. Children's ties, tales, the book of lives. 8. Two players in one family.

## 15. What this proposal costs
- Its strength is that nothing is true only for the player: the heir's bakery, the grudge and the grave are the same thing everybody has. Its price is step 4 of section 14, and that the world is not kind: children die, luck is unfair, and a line can end through no fault of the player.
- If less is wanted: without taking back, acts could count from the next New Year on. Much simpler, but then the one you marry in April may still marry somebody else in June, and everybody sees it.

## 16. What it needs from the others, and what is not known yet
- **Lane 1:** play that begins in any year (`FULL`/`begun`) with railway, university, motorway and pulling down still to come; the city's plan as part of the saved state; one small home for a new arrival (`new_home`, m`people.rs:588`, 616); cards by
  name in the state; seconds for each year with its city.
- **Lane 4:** what is left over on an ordinary day, for each kind of person; wages and rent in the household; things of the **old days**. All of its cards are of today (microwave, dishwasher, television) and none knows years [F]. In 1850 there is a hearth and a well.
- **Lanes 2 and 5:** streets, houses and carts of the year one plays in, not only of 2026. **Lane 3:** two people held at once. **Lane 6:** phone or letters by the year, will, bank, "let it go by".
- **Not checked:** what a year costs with lane 1's city; whether taking back for the living leaves traces nobody sees (test 4 is there for that); how rich a clever player gets in 50 years. That needs trying, not reading.

## 17. What only the user can decide
1. **Where in time does it begin?** Proposal: **1850**. Two test cities had 4,200 and 6,000 people then and the railway for eight years; there are no cars yet, they come in the second or third life, and today is reached after about six.
   1800: 1,300 to 1,900 people, about eight lives, the first three or four without a car. 1900: 11,600 to 17,000 people, cars soon after the start, about four lives.
2. **How much of a life does one play?** One can always let days go by; the question is what prices, wages and troubles are tuned for. Proposal: **10 to 20 played days in a life**, so 10 to 20 hours for a life and 60 to 120 for the way to today.
   Longer: 30 to 60 days in a life (200 to 350 hours). Shorter: 3 to 5 (one or two evenings for a life).
3. **May one die of illness or age like everybody?** Proposal: yes, by the same chances, never without warning.
4. **Born again: fate or a choice of three families?** Proposal: fate.
5. **Husband or wife without a will: do they count as "somebody you can change to"?** Proposal: yes; brothers, sisters and friends only if they were chosen.
6. **Two players: does the one who lives have to come along through the 21 years?** Proposal: only if both want to; until then the other plays somebody of the household or looks on.
