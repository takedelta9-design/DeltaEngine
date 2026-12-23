# Cashier

## 1. The job
From year 170. Money all day, none of it theirs, and they answer for the count. Early a drawer and head sums, late scanners and cards.
Without cashiers shops lose money, people a few coins short go without, and the lonely lose a word a day.

## 2. What turns up
All rates are guesses.
- **Money short in the till** (shop): wrong change, or somebody took it. More with more staff, half with cards.
- **Thief at the counter** (shop): a change trick, a snatch, a blade. More in big or idle places and after a failed harvest.
- **Queue at the till** (shop): weeks of crowds. Most of the work.
- **Quarrel over the change** (person): the hot and the poor.
- **Not enough at the till** (person): the poor.

The break-in at night is the storekeeper's. What is missing from a shelf is the shop assistant's.

## 3. What it does to people
- A short till that stays short: often the cashier pays it, seldom in late years. Some are looked at as thieves, colleagues too.
- A kind cashier pays the missing coins, or lets a neighbour through short. Then the till is short.
- A customer with too little puts food back before the queue, or somebody in the queue pays. Some ask the storekeeper for credit.
- Old and lonely regulars are asked after by name.
- Dangers: worn arms and legs, taking from the till when poor, hard words, robbery on the walk to the bank, fevers.
- Whoever is caught taking is suspected first for the rest of their life.

## 4. Threads
Asks for: police officer, storekeeper, accountant, lawyer, doctor, barkeeper or innkeeper, programmer (tills stop, late), and itself (short till).
No finished card asks for a cashier yet.

## 5. Measured
`try_job.py` with the 41 finished cards and the four other shop jobs, years 251 to 300: 1,332 cashiers, busy 32 %. Nothing to change, nothing to look at.
A year: short till 466, thief 139, queue 2,321, quarrel 359, not enough 832. Worn out 26 (2 in 100), fingers in the till 28, hard words 108, walk to the bank 5, fever 80.
Deaths: about 3 per 100,000 by the card's chances; the counts are tiny and jump between runs. A guess; no real figure for cashiers was found.
`place.harvest` 0.9 to 0.6 is meant so: only a failed harvest counts.
British shops count 258 cases of violence or abuse per 1,000 workers a year (BRC, 2023-24); here hard words wear down 81 per 1,000. A blade: about 5 per 1,000 there (my division), 2 here.
The USA has one cashier for about 100 people (BLS, 2024), the game one for 38. That comes from shop sizes, not from the card.

Three lives:
- Sofia Duarte, 37: was looked at as a thief when the till came up short. Behind it: Ema Ivanov found it short; behind that: Diego Fisher had not enough at the till.
- Klaus Aas, 29: let a neighbour through short and waited for the count. Behind it: Alice Marsh had not enough at the till.
- Renzo Amaro, 62: was eyed along with Sofia Dolan when money went missing. Behind it: Hugo Marino found the till short; behind that: had a thief at the counter.

With the finished cards, a thief at the counter leads to the constable, an accusation, and a lawyer who gets the accused cleared or does not.

## 6. In the game
Before 8 the drawer is counted. Queues at noon and after work. At 8 at night the count, and until about year 285 a walk to the bank with a bag.
One hears coins, the drawer bell (later a beep), "that was a twenty I gave you".
When the dead walk: they know every face and who has not come, can ration the stores, and can hold an angry queue.

## 7. What the rules cannot do yet
1. No effect takes a job away. A caught cashier cannot be let go, and the mark cannot stop them being taken on again.
2. The constable has no theft from a business. `police officer/theft` is for a home, so a shop theft reads "had things taken from the house".
3. A shop's work cannot be kept to its own people. If none is free, another shop's cashier comes, and `pay` goes to that shop.
4. `worker.boss` is always 0 in the `more` of a danger (the business is not set yet when it is thrown). The card puts it on the effects.
5. `other` cannot be chosen by facts, so the thief is any grown-up. A tie between worker and `other` cannot be set.
