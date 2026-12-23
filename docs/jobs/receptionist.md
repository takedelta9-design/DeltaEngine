# Receptionist

## 1. The job
From year 90. Whoever sits at the doctor's door and decides who waits. Early a slate and a cold passage, late a desk, letters and a queue. Without it the very ill wait like everybody else, nobody misses the old woman who stops coming, and results lie unread.

## 2. What turns up
Cases a year, years 251 to 300. All rates are guesses.
- **appointment** (6,000): a season of getting one person seen.
- **urgent caller** (450): the small, the old, the grieving, and who put it off.
- **did not come** (390), from year 150: an old person who lives alone.
- **letter in the tray** (1,330), from year 170: waiting to hear what the tests found.

Dangers, of 100 receptionists a year: shouted at 29, let a friend go first 7, worn to nothing 5, caught a fever 1.5 (under the nurse's 2.5), told a secret 1. In a Leeds survey of 2004 over two thirds had met verbal abuse in a year. A case here is only the one that stays.

## 3. What it does to people
**Helped:** the very ill go straight through. The lonely are asked after. Somebody is sent round to who did not come.
**Not helped:** a turn is never written down and the trouble grows. Somebody dies on the bench, or alone. A letter lies a season and the operation comes late. Early on the poor stand in the passage. A frequent caller is three times as likely to die on the bench.
**The receptionist:** pride in the one spotted, shame for the one told to wait, abuse that can end the job. A secret let slip costs name and friends, and can keep that patient from the doctor.

## 4. Threads
**Asks:** doctor, head physician, its own appointment, lawyer, police officer, innkeeper, barkeeper.
**Asked by:** the doctor, for appointments after worn lungs and a weak heart, from about year 175, and the head physician, for whoever is told to wait for a bed. Nobody asks for urgent caller yet.

## 5. Measured
`try_job.py`, years 251 to 300, with all 46 cards (the 41 finished ones and nurse, head physician, orderly, hospital porter, receptionist): 469 receptionists, busy 28 %. 3 to 8 of 100 cases go badly. 0.9 die of it a year (no real figure found). Nothing has to be changed, nothing to look at. With only this card and the plumber's: 445, busy 25 %, 0.8 dead; `lame` and `weary` do nothing there, as nothing makes anybody so.
- Luis Olivares, 71, year 90: "was told by Bruno Aguilar to wait, and got worse".
- William Ford, 62, year 205: "missed Frank Koval from the waiting room and sent somebody round".
- Rolf Ravn, 56, year 294: "saw at one look that Saga Lind could not wait".

## 6. In the game
At seven a line at the door, late on telephones and "all gone for today". All morning a room of coughing and somebody arguing. At noon the letters. In the afternoon somebody goes to a house where nobody answered. When the dead walk, the desk is the gate: who gets in first, who hides a bite. The book says where the old and alone live.

## 7. What the rules cannot do yet
1. **No queue.** One caller's turn cannot make another wait. Needed: a work with two clients.
2. **The desk cannot speed or slow another job's case,** only ask for a new one, so urgent callers add doctor cases. Needed: `need` with "sooner, so safer" or "later, so worse".
3. **No friend or enemy.** `other` takes the strongest tie, good or bad. Needed: `who: "friend"` and a fact for the tie between client and worker.
4. **Nothing limits a title.** 470 for 50,000 is one to 110. England has about one to 1,500 (41,000 full time, second hand). Needed: at most so many per business.
5. A `kill` comes on the day of the case. Nobody dies months later of an unread letter.
