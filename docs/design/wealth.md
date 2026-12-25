# Ways to get rich, legal and not, 1727 to 2026 and past it
For lane 7 (the family line). The user's words this follows, and which win over everything below: **one begins a line in the old days, at home, with a basic home and some things; the goal is
to get rich by any means, legal or illegal; a child or somebody one has chosen inherits everything; whoever has nobody loses everything, is born again as a child, the years run until they are 21,
and the world goes on and remembers the earlier lives.**

How to read it: **[F]** is a fact from the code or measured, with the place. **[P]** is my proposal. **[U]** only the user can decide. File names without a folder are in `worldsim/src/people/`.
Money: 1 year's pay = 6,000 crowns (book.rs:172), a working day = 24, a loaf 2, a joint of meat 7, a coat 65 (trades.rs:57-93) [F]. "3.0" in a table always means years' pay.
A crown is worth the same in all years [F]; keep it so [P]: prices move with want and plenty, not with the date.

## 1. In short
1. **Every crown has a giver.** Nobody gets rich out of nothing, not the player and not the others. Today three places in the code make money from nothing. That goes first.
2. **A way to get rich is a card** (`worldsim/ways/*.json`). It says what it needs, whom the money comes from, who notices, what it leaves behind as proof. 9 legal ways, 12 others.
3. **Everybody chooses among the same cards.** Others once a year by need, temper, company and chance. The player whenever they like. Same odds, same purse, same prison.
4. **The one robbed is a real person.** They are poorer afterwards, may have seen a face, and remember it.
5. **Suspicion is not proof.** Suspicion is what people think. Proof is pieces that somebody holds. A court needs proof. Both can hit the wrong person.
6. **Honest work alone makes nobody rich.** It buys a house in a lifetime. Rich means that others work for one, that one takes a risk, or that one was left something.
7. **Crime is the faster way and the shorter one.** The boss of a gang gets to 60,000 crowns in about 18 years where an honest founder needs 32; every third one is dead before it is over.
8. **A fortune is a matter of generations.** 200 years are six or seven lives. That is why the heir matters more than any single coup.

## 2. What there is today
| What | Where | What it means here |
|---|---|---|
| Purse of every person, whole worth in the book | people.rs:159-188, book.rs:168-178 | The base is there. "Rich" is over 3.0 with other houses (book.rs:908) |
| Everybody with a job puts aside 0.06 to 0.12 a year, whatever the job | work.rs:322 | A nurse, a hand and a director earn the same. **There are no wages by job** |
| The owner of a business gets a quarter of its gain | work.rs:443-444 | The only thing that makes people rich today, with houses |
| A business has one owner, can go broke or end without an heir | work.rs:13-31, 446 | It **cannot be bought, sold or shared** |
| Founding costs nothing and the till starts with 0.5 | work.rs:602-612 | Money from nothing. Only people without work found one (467-601) |
| Houses: price, rent 4.5 % of the worth a year, arrears, being put out, buying to let from 3.5 on | homes.rs:10-15, 130-135, 433-543 | Finished and good. The model for the rest |
| What one pays, another gets: checked every year, but only for houses | homes.rs:303-361 | The check has to cover everything |
| At a death: 90 % to the partner, else shared by the children; **with neither, the purse vanishes** | people.rs:450-457 | Against the user's words. There is no will |
| A loan is only a sum into the till and a mark "owes the bank"; a house loan only a mark | `worldsim/jobs/banker.json` | No amount owed, no lender, no pledge |
| Crimes exist as things that happen to people: theft, shop robbed, thief at the counter, robbed at the counter, cloth gone, wood taken, somebody in the system and some twenty more | `worldsim/jobs/*.json` | Victims are real, **the thief is nobody**. A burglary moves no money |
| "The other one" in a card is somebody at random or whoever one has the strongest feelings about | lives.rs:1225-1236 | A thief is not a thief because of who they are |
| Accused: 14 days, costs 90 days' pay, mark "police record" for 15 years, seldom the gallows, fading out from about 1946 to 1991 | `lawyer.json:161` | **Nobody is ever locked up.** The record keeps nobody from being hired |
| Things in houses are made from the house. What one takes away forgets where it is from | src/stores.rs:285-288 | Stolen goods cannot be recognised and have no price |
| Who sees a blow: up to 26 m and in plain sight; they remember it, the family too | src/folk.rs:1609, 1635 | Exactly what theft in front of eyes needs |
| The player's deeds are day, who, what; the saved game holds only those | lives.rs:77, src/saves.rs:256 | A theft needs an amount and a second person as well |
| Talk that travels ("word gets round") | docs/LIVES.md, rules 10 and 11 | **Not built.** Suspicion leans on it |

**Measured** in lane 1's city of 54,665 people (seed 4711, New Year 2026) [F]:
- Middle purse 0.14 (840 crowns); one in four has nothing; one in ten over 7.5; one in a hundred over 95; the richest 911 (5.5 million crowns).
- The richest tenth hold 85 % of everything, the richest hundredth 32 %. All together own 261,515 years' pay.
- Leaders of a business: middle 18.5. Employees: middle 0.17. The richest twenty own banks, building firms, haulage, machine works, or were left them. The largest landlord has 74 homes.
- Homes are worth 7,900 / 16,400 / 21,100 crowns (small, middle, good), rent 29 / 64 / 83 a month. 54 % are let.
- Of 4,517 businesses in 300 years 2,462 went broke (more than half) and 259 ended for want of an heir.
- **People: 1727 92, 1776 984, 1826 2,788, 1876 8,566, 1926 19,452, 1976 41,870, 2025 54,665.** In the old days everybody knows everybody. No crowd to vanish in, few to sell to, few worth robbing.

**What the clock means:** a day is a real hour [F], so a year played day by day is 365 hours, and a middling house is 683 days' pay. Nobody gets rich by playing days. Wealth comes in the
years one lets pass; the days one plays decide what kind of years they are. So every way needs both: **what a day with one's own hands does**, and **what a year does by itself**.

## 3. One ledger for everybody [P]
Money is in five places: purses, tills, the town's chest, the bank (which holds what savers bring), and **outside** (the rest of the country, already there in lane 1 as what it buys of the
city, `grows.rs` `calls()`). Money enters and leaves the world only through "outside": goods and work sold out bring it in, goods bought in and newcomers' savings move it too.

| Today | Instead |
|---|---|
| Everybody puts aside 0.06 to 0.12 out of nothing | The till pays wages. Living costs go to shops, landlords, builders, the chest |
| Purses shrink by 1.5 % a year into nothing | The same 1.5 %, spent in the shops of the place |
| Owner's quarter of the gain out of nothing | Out of the till. Of the gain: half stays in the till, a quarter to the owners, a quarter for tools, stock and dues |
| A new business starts with 0.5 from nothing | The founder's stake, or a loan, or a partner's |
| 10 % vanish at a death | Nothing vanishes. Burial and papers cost 10 to 60 crowns, to those who do the work |
| Found or lost money (`NONE`, lives.rs:1550) | From or to a purse, a till or outside. Never nobody |

One check a year, as homes.rs does it for houses: all purses + tills + chests + bank = last year's + in from outside - out to outside. A difference above 1 in 10,000 is a fault, and the world is
not accepted. `docs/LIVES.md:476` already asks for it ("what everybody has together is what there was plus what came by ship") and for no more than one in ten rich.

**Living costs rise with money** [P]: the first 0.7 of a year's pay is needed to live (0.25 more for each child), of the rest 20 to 50 % is put aside, the more the harder working (`hard`).
Whoever has more than 5.0 spends another 2 % a year of what is above it: a larger house, servants, tailors, builders. That brings a fortune back among people, and it is the main brake on old money.

## 4. The card of a way [P]
A job card says what happens to people. A way card says what somebody **sets out to do**. Same words, same reader (jobs.rs), a few new ones. Nobody writes code for a new way.

```json
{ "way": "burglary", "about": "Into a house while nobody is there, and out with what can be carried.",
  "law": "theft", "years": [1, 999], "at": "home", "hands": 1, "days": 2,
  "asks": { "age": [18, 60], "place.people": 300, "skill": "fingers" },
  "rate": 0.0015,
  "more": [ { "if": "person.purse", "from": 0.5, "to": 0, "times": 3 }, { "if": "person.works", "from": 1, "to": 0, "times": 2.5 },
            { "if": "person.bold", "from": 8, "to": 28, "times": 3 }, { "if": "person.hard", "from": 8, "to": 28, "times": 0.4 },
            { "if": "friend.way/theft", "from": 0, "to": 1, "times": 4 }, { "if": "person.mark/police record", "from": 0, "to": 1, "times": 3 } ],
  "picks": [ { "if": "home.rich", "from": 0, "to": 1, "times": 6 }, { "if": "home.empty", "from": 0, "to": 1, "times": 5 },
             { "if": "home.mark/good lock", "from": 0, "to": 1, "times": 0.4 }, { "if": "home.dog", "from": 0, "to": 1, "times": 0.3 } ],
  "takes": { "from": "home", "cash": 0.03, "most": 2000, "things": 0.3 },
  "leaves": [ { "piece": "face", "p": 0.12 }, { "piece": "goods", "p": 0.5 }, { "piece": "prints", "p": 0.4, "years": [179, 999] } ],
  "done": [ { "who": "victim", "do": "feel", "what": "fear", "by": 0.4, "of": "house" }, { "do": "need", "job": "police officer", "work": "theft" },
            { "who": "home", "do": "mark", "what": "good lock", "years": 12 } ],
  "bad":  [ { "do": "caught" } ], "hand": "burglary" }
```

New words: `way`, `law` (which row of chapter 8, or none), `asks`, `picks` (whom it hits, by causes), `takes` (from whom and how much, never more than is there), `leaves` (pieces of proof),
`friend.way/..` (somebody one is close to does it), `caught`, `hand` (which scene the player plays). Everything else exists: `more`, `feel`, `mark`, `need` (jobs.rs:78-96) [F].

**How others choose.** Once a year each grown-up looks at the few ways that are open to them, as those who found a business do today (work.rs:467-601). Need and temper weigh most, then company, then
chance. Nobody is born to it (`docs/LIVES.md`). Whoever it went well for does it again (x2), whoever was caught either stops (most) or goes on with worse prospects. Legal ways are chosen the same way.

**The cards that are there stay.** "Theft" at the police officer keeps its work, its tie and its 0.016 a year for each home (`police-officer.json:49`), but it now comes from a burglary somebody did,
and `other` is that person. So the officer looks for somebody who exists. This also goes for the shop robbed, the cloth gone, the wood taken, the pockets of the dead, the books that do not add up.

**What it may cost:** some 43,000 grown-ups a year, three quick questions first, at most 3,000 cases a year. I expect a few percent of the 4 to 5 minutes. Not measured.

## 5. Legal ways [P, numbers to be tuned]
"A year by itself" is what is left after living, for somebody who does it reasonably well.

| Way | From | What it needs | A year by itself | The money comes from | What stops it |
|---|---|---|---|---|---|
| **Work for pay** | 1727 | health, a job in reach | hand 0 to 0.15; skilled 0.3 to 0.6; doctor, lawyer, head of an office up to 0.9 | the till of the business, for public ones the chest | few good places, years of learning, illness, age, the firm goes broke |
| **Trade** | 1727 | a stake from 200 crowns, a back, a cart, a boat, later a lorry | 0.2 to 2.5; about a third of the stake, and a stake above 8 finds no more goods to carry | buyers in the other place, who pay more there | prices meet: every load brings less. Roads, gales, rot, thieves. One year in ten half the stake is lost |
| **Found a business** | 1727 | stall 0.05, workshop 0.5, shop 1, mill 6, works 20; a skill; something that is short in the place | first years 0 to 0.2, with 20 people 1 to 2, with 100 people 5 to 8 | those who buy | more than half go broke; workers leave; a rival; the wrong heir |
| **Buy a business** | about 1735, when there are some | its price: till + 3 to 4 years' gain + the house - debts; the owner has to want to sell | 6 to 9 % of the price, with what the till grows by | as above | hidden debts, staff who loved the old owner, one's own lack of skill |
| **Houses and rent** | 1727 | a house from 1.3 (7,900 crowns); most from 2.7 | 4.5 % rent - 1 % repairs = 3.5 % | the tenants | arrears (8.8 % of homes are behind [F]), empty houses, fire, a name for putting people out |
| **Lending** | 1727 | spare money; to a friend from 50 crowns; as a bank from 20 | 5 % to somebody safe, 10 % to somebody not; 1 in 12 never pays | the debtor | the lost loan, hate, and what the law allows (over 12 % is usury, chapter 6) |
| **Marry well** | 1727 | another grown-up who wants to: tie, looks, name | once: the two purses become one | nobody loses, but parents may give a part at the wedding, 10 to 20 % of what they have | whoever only wants the money is found out in time: the tie falls, the home turns cold, the other goes. From about 1900 parting shares what came together |
| **Be left something** | 1727 | to be the heir, by blood or by will | once: everything | whoever died | debts and enemies come along; brothers and sisters who got nothing contest it (lawyer's card exists [F]) |
| **Shares** | 1860 | from 50 crowns; a bank or exchange in the city; firms of 25 people and more (275 of them today [F]) | 4 to 8 % in good years, -60 % in a crash | the real gain of a real firm; and the next buyer | the firm goes broke, or everybody believed too much |

**Wages by job.** Pay = 1.0 on average over all, from 0.55 (helper) over 1.0 (hand), 1.3 (nurse, teacher, officer), 1.6 (master), 2.0 to 2.4 (doctor, lawyer, engineer), to 3.0 (head of 100 people).
It moves by up to a quarter with how short the job is in the place and by 0.8 to 1.2 with skill and years. In 1727 the span is small, 0.7 to 1.5, because there are few steps to climb.

**Trade, an example.** Grain is usually 18 crowns a sack. A place with a good harvest asks 12, one with a failed harvest pays 30 (the code lets prices go from 0.45 to 4 times the usual, work.rs:391 [F]).
A cart with 20 sacks: 240 paid, 600 taken, 60 for carter, horse and road, 300 left for three days. That is four days' pay a day. The second cart gets 26 a sack, the fifth 20. Then it is just work.

**Buying a business.** A bakery, 5 people, till 2.0, gain 1.2 a year: 2.0 + 3.5 x 1.2 = 6.2, that is 37,200 crowns. The new owner gets 0.3 a year plus what the till grows by. The old one sells for a
reason: age, no heir, debts, tired, an offer far too good, or fear. 259 businesses ended for want of an heir [F]: each of those is a chance to buy cheaply.

**Loans are numbers.** Who owes whom, how much, at what rate, until when, with what as pledge. Missed three times: the pledge goes, a house through the bailiffs (being put out exists, homes.rs:478-543 [F]).
The bank lends out only what savers brought, at most four fifths of it. When too many fail, savers want theirs back at once (the run on the bank exists as an event [F]; now it has a cause).

**Shares.** A firm is 100 parts. The price is ten years of what people *believe* it earns, and they believe what they last heard. So good news makes it dearer than it is, and a bad year of a real firm
with real workers brings it down. No made-up index, no dice for the market: only the 275 firms there are. Whoever holds 51 parts leads.

**A will, for everybody.** One name, or several with parts. The player's named heir gets **everything**: purse, houses, businesses, shares, loans both ways, things, also the feuds. No tax on it, because
the user's words say everything. An heir under 21: the years run until they are 21, with whoever brings them up holding the purse.
The heir also starts with half the name, good or bad. Somebody without a will: partner, else children, as now. Without anybody it goes to the town, which uses it (a well, a school year, coal for the poor) and says whose it was.

## 6. Ways outside the law [P]
What the game needs, not how it is done in life. "Goes wrong" is a year of doing it as one's main living. All sums are taken from somebody who then has less.

| Way | When it makes sense | What it needs | What it brings | Who loses | Who notices | Goes wrong |
|---|---|---|---|---|---|---|
| **Theft** from yards, shops, work | always | need, a moment | 5 to 40 crowns a time, half when sold | neighbour, shopkeeper, employer | by the evening; in a village they know who was there | 30 %: a fine, a few weeks |
| **Picking pockets** | where there are crowds: market days from 1,000 people, the city from about 1840 | nimble fingers, years of practice | 5 to 60 crowns; a third of that once people pay by card (2005) | whoever stood there | at once or at home; strangers do not know the face | 45 %, mostly short |
| **Burglary** | always; best before there are banks (1808), when the whole purse lies in a chest at home | knowing who is away, nerve, somebody who buys | usually 100 to 900 crowns, one in eight 1,500 and more; sold for 35 to 45 % | the household | when they come home; a dog, a neighbour | 20 % |
| **Robbery** on the road, in a shop, at a bank counter | road 1727 to 1850; banks from 1866 (the card's year 140 [F]) | a weapon shown, 1 to 4 people | road 20 to 300, shop 100 to 800, bank 6,000 to 60,000 shared by three | the one robbed; the savers' bank | everybody, at once, and they saw how tall one is | 65 % for the one large robbery |
| **Fraud**: selling what is not there or not one's own | from 1750; best 1860 to 1930 and from 1998 by wire | a good name first, a warm voice, clothes, a story | 0.2 to 1.5 a year, one in eight years 2 to 16 | those who trusted, seldom the poor | weeks or years later, and then they know the face and have a paper | 17 %, and always the name in that town |
| **Forging** money, papers, wills | from 1727; notes from 1808, cheques 1900 to 1990 | a rare skill (writing, printing, metal), somebody who spends it | 0.3 to 1.5 | whoever is left holding it; a robbed heir | the bank, the lawyer, whoever knows the hand | 15 %, punished hardest until 1830 |
| **Smuggling** past the dues | from about 1766; the town takes dues of 20 % on spirits, tobacco, cloth, salt | a boat, a cart, later a lorry; a landing; a buyer | 0.4 to 1.6 | the town's chest, and honest dealers who cannot match the price | the customs man, a rival who tells | 9 %: the load and the boat gone, a year |
| **Moonshine** | when spirits are taxed (from 1766), and very well when a town forbids them | grain, a hidden place, buyers who keep quiet | 0.2 to 0.5, in forbidden years 1 to 2.5 | the chest; the sick, if it is bad | the smell, the smoke, a drunk who talks | 12 % |
| **Receiving** stolen goods | from 300 people | a shop, a back door, knowing thieves | 0.2 to 1.4; buys at 40 %, sells at 70 % | the robbed a second time | thieves who are caught talk about the buyer first | 9 % |
| **Protection money** | from about 2,000 people (1810 to 1820), a gang of 3 and more | fear | 500 crowns a year from each shop, 40 shops are 3.3, shared by the gang | the shops: some close | everybody knows, nobody says it, until one who has lost everything does | 13 %, and one fall in eight is deadly |
| **Taking or giving bribes** | always where there is an office | an officer, clerk, inspector in debt or greedy | 10 to 60 days' pay a time for the taker; the giver gets a blind eye, a plot, a contract | the town; whoever was next in line | a colleague; the next one who is asked for money | 5 %, office gone |
| **Stolen cars** | from 1924 (first garages [F]), best 1950 to 1995 | driving, a garage with a back room | car worth 2,500 to 9,000, brings 25 to 40 % | the owner | in the morning; plates, from 1998 locks, from 2010 the car says where it is | 20 % |

Beside these, as extra lines on cards that exist: **hand in the till** (accountant, storekeeper, cashier; 2 to 20 % of the till; the books show it at the next check), **usury** (lending above 12 %, paid
back by fear), **poaching and taking wood** (need, winter), **somebody in the system** (from 1998 [F]; the victims are often outside, so their money comes in from outside).

**Forbidden years are not a date.** A town council forbids spirits when the harm it counts (deaths, beatings, fathers who lose their work through drink) stays above a line for five years, and allows them
again when the chest is empty and half the town drinks anyway. Many towns may get there around 1900 to 1935, some never.

**Money at the scale of the city.** Today's rate is about 478 burglaries a year at the end [F]. At 400 crowns each that is 32 years' pay a year for all burglars together. Four hundred full-time
burglars could not live from it. **That is the strongest brake: there is only so much to steal**, and what is stolen has to be bought by somebody.

**One stolen clock, all the way.** Worth 100. The thief gets 40 from the receiver, the receiver 70 from a buyer who asks no questions. The one robbed buys a new one, 100 to the clockmaker, and a better lock,
15 to the smith. Four purses moved, all by the same rules, nothing came from nowhere. Eleven years later the buyer's daughter wears it in the street, and the one robbed knows the scratch on it.

## 7. Suspicion and proof [P]
**Suspicion** is one number for each person and place, 0 to 1: what people there think. It moves with talk (rule 11, "word gets round"). **Proof** belongs to a case: pieces, each held by somebody.

| Piece | Weight | From | It goes away when |
|---|---|---|---|
| Somebody saw the face and knows it | 0.50, at night 0.25 | 1727 | they forget (20 % a year), move away, are afraid, or die |
| Somebody saw a stranger | 0.12 | 1727 | as above, 40 % a year |
| The things are found with one, or somebody recognises them | 0.35 | 1727 | sold away from the place, used up |
| A paper, a hand in the books | 0.35 | 1727, usual from 1808 | never; it can be lost in a fire |
| Somebody who was in it talks | 0.50 | 1727 | well paid, a friend, or dead |
| Money nobody can explain | 0.15 | 1727, in the bank's books from 1920 | a business that could have earned it |
| Prints of a hand | 0.40, only if one is on file | 1905 | never |
| Blood, a hair | 0.50, only if on file or asked for | 1990 | never |
| A camera | 0.35 | 1995 | 30 days, unless somebody looks |
| Where the phone and the card were | 0.30 | 2005 | 1 year |

Pieces add up as 1 - (1-a)(1-b)...: known face 0.5 and goods 0.35 make 0.675. **From 0.2 on** the officer asks questions, **from 0.4** the house is searched, **from 0.6** one is taken up.
The court: to 1855 half are convicted at 0.5; from 1856 half at 0.7; from 1960 half at 0.8. A lawyer (exists from 1896 [F], costs 90 days' pay [F]) moves it by 0.1 to 0.15 for whoever can pay.

**Suspicion grows** by: record (x2), a bad name, being seen nearby (+0.1), being strange in the place (+0.1), being poor on Monday and buying a coat on Tuesday (+0.15), a tie to somebody caught (+0.1).
It falls by a third a year. **What it does without any proof:** shops watch one's hands, no loan, no place in a bank or a rich house, ties cool, and the officer looks at the three most suspected first.
So an innocent man with a record is asked first, may be convicted now and then (about 1 in 30), and hates it for life. The lawyer's card has the wrongly accused already.

**Two years, two worlds.** *1741, 420 people:* a chest with 600 crowns is gone. No police. But a neighbour saw who came down the path, and only one household suddenly has a second cow. 0.5 and 0.15: 0.575, in
a place where 0.5 will do. *2024, 54,000 people:* 600 crowns and a watch. Nobody knows the face. A camera saw a hood, 0.12. The officer writes it down, and that is all, until the watch turns up.

**Share of cases that end with the right one caught** (what to tune for): 1727-1799 35 %, 1800-1855 20 % (the town has grown, the watch has not), 1856-1959 30 %, 1960-2026 25 % for theft, 55 % for robbery and
violence, all along. The card's own 0.55 once an officer takes it on [F] can stay: not every case gets an officer.

## 8. Police, court and prison through the years [P]
From general knowledge of Europe and North America, not looked up; the country is made up. Sentences are what the game uses.

| Years | Who comes | Court | Theft | Robbery, forging, gang | Killing | Debt |
|---|---|---|---|---|---|---|
| **1727-1799** | neighbours on a shout; a constable who has another trade. The robbed one has to accuse and pay for it | a judge who rides by twice a year; until then the lock-up | give back double; stocks and shame; the third time banished for 7 years | banished, seldom the gallows | gallows | up to a year in the lock-up, until the creditor gives in |
| **1800-1855** | watchman with a lamp by night, day constables | sits four times a year | 1 to 12 months at labour | 3 to 12 years | gallows | the same, to about 1850 |
| **1856-1904** | police officers (from 1856 [F]), a station, whistles | a court in town, lawyers from 1896 [F] | 1 to 18 months | 2 to 10 years | gallows or life | no prison any more; the bailiffs take things |
| **1905-1959** | detectives, telephone, cars from about 1925 | a lawyer for whoever can pay | first time a warning or fine, then 1 to 12 months | 2 to 10 years | 20 years to life, the gallows fade out from 1946 [F] | broke in an orderly way: 3 years without credit |
| **1960-2026** | radio cars in 6 to 12 minutes, files, later cameras and data | a lawyer for everybody | fine by income, community work, prison from the third time | 1 to 8 years, what it brought is taken | 12 years to life | the same, plus an entry everybody can ask for |
| **after 2026** | as in 2026 | as in 2026 | as in 2026 | as in 2026 | as in 2026 | as in 2026 |

After 2026 I would invent no new law. Cash goes on fading, so theft of money goes on giving way to theft of things and of accounts.

**Prison** is a state of the person: locked up until day X. No pay, the job is gone after a month, the business runs under the best of the staff at three quarters of its gain, rent and debts go on.
Every year inside: health a little, tie to the partner -0.1 (they may part), half a skill lost, but **one gets to know people who do such things** (that is where the gang comes from).
Afterwards the record: 15 years (exists [F]), pay x0.85, no office, no bank, no police, harder credit. After ten clean years people begin to forget. Escape: not in the first version.

**Fines and what is given back** go to the one robbed first, then the chest. Whatever cannot be paid is worked off or sat out. No fine takes the last bed. **Name and family** (`name` -1 to 1, ties: lives.rs:35-49 [F]):

| | Name | Partner and children | Others |
|---|---|---|---|
| Theft out of hunger, known | -0.15 | ashamed, but they stay | some leave bread at the door (warm people) |
| Burglary, convicted | -0.4 | tie -0.2; children teased, their own name -0.1 | not hired, not greeted |
| Fraud, known | -0.6, for good in that place | tie -0.3 | nobody lends or buys |
| Smuggling, moonshine | -0.05, among the poor +0.1 | proud or afraid | customers |
| Protection money | -0.5, but fear instead of contempt | they get used to it or go | greeted by everybody, trusted by nobody |
| Putting a family out in winter (legal!) | -0.1 (today -0.06 [F]) | | they do not forget the house |
| Rich and giving: school, well, bread in a bad year | +0.05 to +0.2 for each 1 % given | | first to be helped |

## 9. Balance
**The ladder.** Hand to mouth below 0.15 (book.rs [F]); safe 1; **a house of one's own 3** (18,000 crowns, "rich by the measure of the place" today [F]); **well off 10** (60,000); **rich 50** (300,000);
**a name in the city 300** (1.8 million). The richest today has 911 [F].

I ran the numbers of chapters 3, 5 and 6 through a rough dice model, 6,000 lives for each way: start at 21 with 0.15 and a basic home, 40 years, spare money above 3.5 goes into houses.
I tuned the numbers three times until none of them won always. **It is not the game and proves only that they fit together.** All in years' pay, at 61, the dead counted as 0:

| Way | One in ten has less than | Middle | One in ten has more than | Ever well off (10) | Years until then | Years inside |
|---|---|---|---|---|---|---|
| Hand | 2.2 | 3.2 | 4.5 | 0 % | - | 0 |
| Learned job, a good place | 6.1 | 10.6 | 16.8 | 55 % | 33 | 0 |
| Trade | 1.4 | 7.3 | 21.3 | 47 % | 30 | 0 |
| Own business in the old days (at most 14 people) | 1.3 | 5.0 | 10.4 | 14 % | 35 | 0 |
| Own business in the growing city | 1.8 | 7.7 | 26.2 | 48 % (3 % rich) | 32 | 0 |
| Petty theft beside work | 0 | 0 | 0.1 | 0 % | - | 3 |
| Burglar | 0.8 | 2.0 | 3.7 | 0 % | - | 7 |
| One bank robbery, else a hand | 1.6 | 2.5 | 5.5 | 0 % | - | 5 |
| Swindler | 0.7 | 2.8 | 9.6 | 30 % | 26 | 11 |
| Smuggler beside work | 3.0 | 6.6 | 11.6 | 24 % | 33 | 3 |
| Receiver | 1.6 | 3.9 | 8.6 | 10 % | 33 | 6 |
| Boss of a gang | 0 | 3.6 | 17.0 | **62 %** | **18** | 11, and 34 % killed |
| Stolen cars | 1.4 | 3.1 | 6.6 | 5 % | 32 | 11 |

What it shows: the gang boss is most often well off *at some time* and most often ends with little. **Knowing when to stop is the skill:** a boss who stops at 6.0 has 8.3 in the middle instead of 3.6, and half as many die.
Small theft makes nobody rich at any time, and it should not. A learned job is the safest, but there are few such places, and most of them only from about 1880 on.

**What an heir makes of 10.0 in 40 years:** as a hand 13; learned 20; trade 17 (from 7 to 34); own business 19 (from 3 to 90); as a swindler 3; as a gang boss 4. Of 30.0: as a hand 32, own business 32 (from 4 to 110).
So a fortune holds if one leaves it alone, grows only at a risk, and crime does not pay for somebody who has something to lose. Without the 2 % of chapter 3 the hand would have 64 instead of 32: old money would win always.

**The brakes, all from causes:** 1. Only so much can be taken: purses, tills and buyers are finite. 2. Every success makes the next harder: locks, a dog, the shop's mirror, a second watchman, all bought by those it happened to.
3. Others do it too. A good trade gets rivals within 2 to 4 years. A second gang wants the same 40 shops. 4. People talk. The more who know, the shorter it lasts: each helper is a piece worth 0.5 that walks about.
5. Size costs: every 15 people need one who leads them, and one who can sells the place short or leaves. 6. Age, illness, and an heir who is not like oneself.

**What each age is good for**

| Age | Best legal | Best illegal | What is new |
|---|---|---|---|
| 1727-1799, 92 to 1,700 people | land and houses while they are cheap, smithy, mill, trade by boat | the chest under the bed; from 1766 smuggling | few people, everybody known, no bank |
| 1800-1855, to 5,000 | mine, mill, cloth, first bank | road robbery, forged notes, first protection money | banks 1808, engines 1818, railway about 1842 |
| 1856-1914, to 16,000 | factories, building, shares | fraud with shares, crowds, burglary in villas | real police, exchange, crash |
| 1915-1959, to 34,000 | lorries, garages, power, shops | forbidden spirits, gangs, cars | telephone, cars, prints on file |
| 1960-1999, to 50,000 | building, offices, chain of shops | cars, protection, hand in the books | television, cards, aid for the poor |
| 2000-2026, 55,000 | offices, medicine, renting out | fraud by wire | cameras, data, hardly any cash |

**To be tested in ten worlds with a player who follows rules** (`worldsim ways <folder>`, a report as for jobs): money adds up every year; one in ten or fewer count as rich; crime feeds in part 0.5 to 1.5 % of grown-ups;
2 to 20 thefts a year for 1,000 people at any time; the best way is not the same one in more than 4 of 10 worlds; the best legal and the best illegal way are within a factor of 2 at 61;
no line that only plays safe is above 100 after 200 years; at least 1 of 10 lines loses everything once; at least a third of the rich have a grandparent who had nothing.

## 10. At the screen [P]
**By hand or by itself.** One plays a day by hand, or lets days, seasons, years pass. When time passes, one's person goes on with what one has set up: the job, the shop, the runs, at the same odds as everybody.
What one does by hand **takes the place of one of the cases of that year**; it is not extra. So playing well by hand is worth more than leaving it, but a hundred small thefts in a row bring no more than there is to steal.

| Way | With one's own hands | By itself |
|---|---|---|
| Work | go there, do two or three real tasks, talk to the boss about pay or a better place | pay every month, a step up when one is due |
| Trade | ask prices in two places, load, drive or row, haggle with a person whose temper one can read | the usual run, by oneself or a carter one pays |
| Business | choose the house and the sign, hire real people one has met, set prices, look at the books | runs under oneself or a manager |
| Houses | walk through them, make an offer to the owner, choose tenants, decide what happens when they cannot pay | rent, repairs, small decisions as set once (patient, usual, hard) |
| Lending, shares | hear who needs money and why; sign; ask for it back at the door; read the paper before the others do | interest and dividends |
| Marriage | get to know somebody, over months | living together |
| Theft, burglary | find out who is away, get in quietly, choose what to carry, get out unseen, sell it to somebody | only as "goes on as before", with the same risk; never the large ones |
| Fraud | choose whom, win their trust in talk, know when to leave | letters and small sums |
| Smuggling, moonshine | the night run past the lamps; find buyers | the usual run, done by one's people |
| Gang | go to the shop oneself, or send somebody; settle quarrels; decide who gets how much | the round every week |
| Cars | take it, drive it to the garage before the owner looks out | by one's people |

**What the player is told, and what not.** Never a percentage. Before: what one can see oneself ("The lamp is out. Their dog is in the yard."). After: what one took and what it is worth. Suspicion shows in
people: talk stops when one comes in, the baker wants to be paid first, an officer asks where one was on Tuesday, the paper has three lines about it. In the account book a page "What they say of me",
with only what somebody has told one.

**When it goes wrong, one runs.** A shout brings whoever hears it. Neighbours on foot (1727), a whistle and two officers (1856), a telephone (1905), a car (1925), radio cars in 6 to 12 minutes (1955). One can give up, run,
hide, drop the loot. If nobody saw the face, it is over when they have lost one. If somebody did, it goes on at the door the next morning. Violence is possible as everywhere in the game and makes everything worse:
theft turns into robbery, a dead person into a case that never closes.

**The account book.** One page by age: a paper book, a bank book from 1808, statements from 1960, the phone from 2008. What came in and went out this month, from and to whom by name; what one owns; what one owes; who
owes one. Money that cannot be explained is in a page of its own, "put by": it can be spent in small sums, and lies at home, where it can be stolen or found. How it is turned into clean money is a slow yearly
line (through a business one owns, a tenth of its takings at most), not something to learn from.

**A real day, two examples.** *Autumn 1731.* The harvest was good here and bad over the hill. In the morning one talks four neighbours out of 20 sacks, half on credit; drives; it rains; the miller there offers 24, one
stays until he says 27; home by dark with 540 crowns, 240 to the neighbours. A real hour, twelve days' pay, and four people who know one keeps one's word. *Spring 1968.* At the garage the boss asks whether one would drive
something to the harbour tonight and not look at the plates. 400 crowns. One can say yes, say no, ask for more, or go to the officer one was at school with. Each of these is remembered by somebody who is really there.

## 11. A line through the years (made up, with the numbers above)
- **1727-1761 Aron**, cottage 1.3, purse 0.2. Works, trades grain, builds a second house. Dies with 4.1. Heir: his daughter Ines, 24. **1761-1799 Ines** buys the mill from an old man without an heir (6.2, half on credit) and leaves 13.
- **1799-1838 Matts**, her son, bold, not hard. Lets the mill go, smuggles spirits, 1.2 a year. In 1826 a helper talks. A year at labour, boat and load gone, name -0.4. He leaves 2.6, a record and two enemies.
- **1838-1844 Lea**, 22 at his death, no child, names nobody. Drowns at 28. **Everything is lost**: 2.9 go to the town, which paves the market with it. A child is born in 1844, in another house, with nothing; the years run to 1865.
- **1865-1903 Jon**, starts from 0 as a hand in the works. Walks over the stones the town laid with Lea's money, and an old woman there still knows whose it was. A workshop of his own in 1878, shares in 1889, sells in time, leaves 14. And so on.

**What the world remembers of an earlier life:** houses one built and signs one put up, the business and its founder in the book, debts paid or not, families one ruined or fed, a page in the town's
paper, graves, what old people tell. The new child does not know it is theirs. The player does. The book holds every life anyway.

## 12. What stays out
No harm to children, neither by crime nor in prison: nobody under 18 is robbed by hand, threatened, used or locked up; houses with only children at home cannot be chosen. No sexual content and no trade in it.
No people as goods: this made-up country never had it [P]. No drugs besides untaxed drink and tobacco [P, U]. No bombs, no arson as a way to earn. **No instructions:** cards say "gets in", "forges", "takes the
car", never how; no lock, still, alarm or account trick is shown that would work outside the game. Nobody is a criminal because of where they come from: cards may ask for need, temper, company, age, chance, never for looks or origin.

## 13. Building it, in an order where each step can be seen
| Step | What | Whose | Seen when |
|---|---|---|---|
| 1 | Ledger with "outside"; the yearly check; exact `Book::purse` | lane 1 | a report says "money adds up in all years" |
| 2 | Wages by job out of the till; living costs; the 2 % of the rich | lane 1, lane 4 for months and bills | doctors have more than hands; one in ten or fewer rich |
| 3 | Will and named heir, everything goes over, nothing vanishes | lane 1 with lane 7 | no purse is lost in 300 years |
| 4 | Loans as numbers; founding with a stake; buying and selling a business | lane 1 | the bakery of an old man without an heir is bought |
| 5 | Cards of the ways, chosen by everybody; first theft, burglary, receiving, trade | lane 7 | every burglary in the book has a culprit with reasons |
| 6 | Cases, pieces, suspicion, prison by period | lane 7, needs "word gets round" | a week of a real case can be told |
| 7 | Things know whose they are and what they are worth; theft by hand; being chased | `src/stores.rs`, `src/folk.rs`, lane 6 | one can take a clock and be asked about it |
| 8 | Smuggling, moonshine, fraud, forging, gangs, bribes, shares, cars | lane 7, cars from lane 5 | the ten worlds of chapter 9 |

Steps 1 to 4 change every world that exists, so they should come before many cards are tuned. Each is measured alone, as `docs/LIVES.md` asks.

**What can go wrong.** (1) Wages by job shift the balance of 300 years: towns that grew may not. Do it first and alone. (2) 92 people in 1727 are few: most ways are closed then, and the beginning has to live from work, land,
trade and marriage; that suits the user's "basic home", but it must not be dull. (3) Theft makes people poor, poor people steal: without locks, police and poor relief it spirals. (4) Rare large sums decide everything, so
ten worlds are the least one can judge by. (5) A card changed later changes old saved games, because only the deeds are saved; so the cards' version belongs into the saved game. (6) A person who is a deed's victim must not be
worked out twice: once by the card, once by the player's hand. (7) Suspicion needs talk; until it is built, use "same household, same street, same work" as a stand-in.

## 14. Only the user can decide [U]
| Question | I would | Else |
|---|---|---|
| Can one's own person be hanged in the old days? | yes, rarely, only for killing, and then the heir takes over; nothing is shown | life in prison instead; or never for the player |
| How is prison played? | the years pass in a minute, one can play somebody else of the household | sit it out by days; or buy oneself free |
| May one kill for money or to inherit? | possible, as everywhere, but no reward by rule: whoever gains is suspected first and a convicted heir inherits nothing | not possible for gain; or a normal way |
| Drugs besides drink and tobacco? | no | from 1960 on, as goods without detail |
| Can what an ancestor stole be taken from the heir? | what is proven within 10 years goes back, at most half of what was left | never ("inherits everything"); or all of it |
| Is there an end, "rich"? | no end, only marks along the way (3, 10, 50, 300) in the family's book | a goal one can win, for example 300 |
