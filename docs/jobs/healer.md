# Healer (years 1 to 89)

## 1. The job
The healer is who people send for before there are doctors: fevers, drinks, cuts gone bad, the evil eye. She is trusted, then blamed more and more from year 30. The title ends in year 90.
Without her more people die of fevers and cuts, and households pick a culprit on their own.

## 2. What turns up
All rates are guesses, tuned in the simulation. I found no figure for patients per healer. One old London table puts fevers at about 1 death in 9 (rough).

| work | a year | likelier |
|---|---|---|
| fever to watch, 4 days | 0.07 a person | under 14, over 55, sickness going round, cold |
| evil eye | 0.018 a home | grief, fear, sickness, small places; rarer later |
| herb drink | 0.12 a person | from 35 on, cold, grief |
| festering cut (added) | 0.012 a person | at work, old age, heat, a worn home |

## 3. What it does to people
- **Helped:** they remember the night the fever broke. They think well of her.
- **Helped badly:** people die. Families hold it against her. Some will have no healer again. A named "evil eye" sets two households against each other, and the neighbour against her.
- **Not helped:** on the card's numbers, watching cuts the death of a fever to less than half.
- **Her:** proud of a child saved, ashamed of one lost. She catches fevers, wears out, is called a poisoner. Some never dare to brew again.

## 4. Threads
- From year 48 she asks the apothecary (`medicine for a fever`, `ointment`) and the herb gatherer (`herbs for a cough`).
- Accusations and deaths ask the police officer (`brawl in the street`) and the mayor (`feud in the town`).
- Others may ask for her three roster works. Midwife, bonesetter and herb gatherer stand in for her.
- Burns and deep wounds are the doctor's. She does them before year 90 only if his card names her in `near`.

## 5. Measured
`try_job.py` says nothing has to be changed. The second column includes the last 11 years, with no healers.

| | years 1 to 50 | years 51 to 100 |
|---|---|---|
| healers | 6 | 12 |
| fevers / drinks / cuts / evil eyes a year | 100 / 162 / 22 / 12 | 177 / 300 / 41 / 10 |
| dead a year | 1.3 | 2.5 |
| fever: well / badly / by themselves / not at all | 63 / 14 / 14 / 8 % | 73 / 13 / 9 / 5 % |

The last row was counted with marker works in a scratch copy, as the tool prints shares only for years 251 to 300. Busy is about a third of the day (worked out from cases).
Of 100 healers in a year about 7 catch a fever, 12 wear out and 7 are called a poisoner.
The "to look at" lines are right: the job ends in year 89, and the age ranges work for children, whom the check does not sample.

Three lives:
- **Jan Marek** opened a healing house. His son of five died of a fever he had watched, and his wife held it against him. Two neighbours said he had let their children die.
  He could not pay his debts, taught school, then ran a mine. At 66 and 73 he was said to have put an eye on houses.
- **Alena Tichy** brought a child through a fever in year 44. After a death in 53 she dared not brew. In 57 Alena Vlcek called her a poisoner and was believed.
- **Eve Hart** was told that Edward Dale had put an eye on her house (year 6). Edward, 25, remembers the looks in the street.

## 6. In the game (not built)
Morning: herbs cut and hung up. Day: people at her door with a cup, the sound of a mortar. Evening: she walks out with a lantern. Night: one lit window.
Now and then smoke from a byre, or shouting at her door. No healers are left when the dead walk; her drinks could be found again in an old house.

## 7. What the rules cannot do yet
1. No effect weakens a memory, so nothing soothes grief, fear or sleeplessness.
2. No fact for a worker's name or the deaths on their watch. `blamed` comes at a flat rate.
3. `family` includes the healer in her own home and cannot leave her out. `{by}` then names the patient.
4. A tie between healer and neighbour is not in the guide. I got it with `{other}` in the tie's `says`.
5. `need` ignores `years`: a card asking for her after year 89 gets a stand-in or nobody.
6. No sick cattle as her case, no pay in kind, nobody driven out of a town.
7. She cannot save anybody from a sickness that goes round: those cases never meet her fevers.
