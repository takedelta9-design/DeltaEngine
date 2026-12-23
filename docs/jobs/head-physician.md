# Head physician

## 1. The job
Leads the hospital, cuts, and says whose turn it is. Early: a fast knife and a fever in the ward. Late: long lists and counted cloths.
Without the job fewer get cut in time, nobody says who gets the last bed, and nobody shuts a ward.

## 2. What turns up (from 95)
- **operation**: 1 in 1,000 people a year, three times that after about 160 (ether), three times again by 270. Doctor and midwife send more.
  Late about 10 per 1,000. A guess: a real rich land does far more, mostly small ones.
- **ward to lead**: 4 a year for each hospital. More in outbreaks and hard winters.
- **plague on the ward**: 0.6 a year for each hospital. Rarer after antisepsis (165 to 200), more again from 255 with germs nothing cures.
- Deaths: Simpson (1869) found 41% of amputations in big hospitals died, 11% in country practice (disputed). EuSOS (2012): 4% of surgical
  patients died in hospital. The card's chances are guesses set lower, because wound fever is the doctor's and adds its own dead.
  Late about 1 in 80 dies of a done operation and 6 in 100 of one that was wanted and not done. Before ether the knife kills more than it spares.

## 3. What it does to people
- Cut: weeks in bed, then less lame, or worse for life. A cloth left inside means a second operation by the same hands. Cut awake, they fear the blade.
- Not taken: waits bent double, or dies waiting. A rich one pays to go first.
- After a death: those closest blame whoever cut, or whoever said to wait.
- The town: after a ward fever people say the hospital is where you catch your death, and fear the doctor. Those cut in the last six weeks lie there and catch it first.
- The head physician: a death on the table, the family at the door, now and then sent away; a knife that shakes for good; a poisoned nick; nights on
  their feet; a glass before cutting and sent from the table for it; lying awake over the list; a ward shut for a week or two.

## 4. Threads
- Asks: doctor, nurse, orderly, hospital porter, receptionist, lawyer, innkeeper, barkeeper, police officer, mayor, accountant, and itself.
- Asked by: doctor (bone or wound gone bad, weak heart late), midwife (hard birth), orderly, receptionist, miller's hand.

## 5. Measured (the last try, with all 92 cards, years 251 to 300)
`try_job.py`: nothing that has to be changed.
- 14 head physicians, busy 97 % (the count includes the days of the helpers at the table).
- 576 operations a year: 82 % well, 18 % badly, none left undone, others (doctors) do 38 %; 6.7 dead a year.
- Ward 66 a year (0.8 dead), ward fever 3.7 (0.3 dead). Night and day 3.0, lay awake 2.4, nick 0.5, glass 0.4 a year.
- **Jens Urban** is the first to lead Velomost Hospital in 183. In 185 he cannot hold the knife steady after Kjell Tichy; in 196 he has told Marina Sadov
  to go home and wait, and there was no later; in 197 he shuts the ward in time. He dies of the river fever at 62.
- **Nico Santoro**, a porter from 224, is chosen to lead Ferova Hospital in 268. In 271 he loses Lucy Rossi on the table, cannot hold the knife steady after,
  and is met at the door by the family.
- **Liam Reilly**, a hospital doctor from 184, leads Drumbawn Hospital from 199. Iain Dolan's people meet him at the door in 206; in 214 he has told
  Sinead Hogan to go home and wait, and there was no later.

## 6. In the game
7: the round, relatives on the bench. 8 to 14: the theatre. Noon: the list goes up and people argue. Night: one lit window, a porter running.
When the dead walk: who takes off a bitten arm in time, who gets the last bed, which ward is shut. Ether and blades are worth a raid.

## 7. What the rules cannot do yet
1. Anybody can head a hospital: heirs and founders are not asked what they know, and `age` and `taught` do not hold. Needed: the head is
   chosen from its doctors.
2. No queue and no patients. The card marks whoever was cut as lying on the ward, and only those from the hospital's own town are reached; nobody
   can say who of those waiting goes first. Needed: a waiting list, and `who: patients`.
3. A patient who dies later of wound fever is never laid at the head physician's door.
4. `undone` cannot reach the worker: nobody hears that somebody died waiting for them.
5. The first hospital opens about year 170 to 185 in the tried world, not 95. Before that only doctors cut.
6. `news` cannot tell the first time from the tenth.
