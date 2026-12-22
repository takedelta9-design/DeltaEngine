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
| herb drink (rarely too strong; a cough left alone can turn to fever) | 0.12 a person | from 35 on, cold, grief |
| festering cut (added) | 0.012 a person | at work, old age, heat, a worn home |

## 3. What it does to people
- **Helped:** they remember the night the fever broke. They think well of her.
- **Helped badly:** people die. Families hold it against her. Some will have no healer again. A named "evil eye" sets two households against each other, and the neighbour against her.
- **Not helped:** a try with nobody at all who knows how, beside one with healers: fever deaths a year 1.7 for 1.3 (years 1 to 50) and 5.4 for 2.1 (years 51 to 89); deaths from cuts 0.30 for 0.08 and 0.77 for 0.18.
- **Her:** proud of a child saved, ashamed of one lost. She catches fevers, wears out, is called a poisoner. Some never dare to brew again.

## 4. Threads
- From year 48 she asks the apothecary (`medicine for a fever`, `ointment`) and the herb gatherer (`herbs for a cough`).
- Accusations and deaths ask the police officer (`brawl in the street`) and the mayor (`feud in the town`).
- Others may ask for her three roster works. Midwife, bonesetter and herb gatherer stand in for her.
- Burns and deep wounds are the doctor's. She does them before year 90 only if his card names her in `near`.

## 5. Measured
The last try, with the bonesetter, doctor, midwife and plumber cards beside it. `try_job.py` says nothing has to be changed.

| | years 1 to 50 | years 51 to 89 |
|---|---|---|
| healers | 6 | 16 |
| fevers / drinks / cuts / evil eyes a year | 113 / 178 / 24 / 14 | 269 / 448 / 62 / 15 |
| dead a year, of all four | 1.5 | 3.5 |
| fever: well / badly / by themselves / not at all | 72 / 9 / 11 / 8 % | 76 / 10 / 7 / 7 % |
| busy | 36 % | 32 % |

The tool prints shares and busy only for years 251 to 300; these were read from the same run with a build that prints every period.
Of 100 healers in a year 6 to 9 catch a fever, 8 to 13 wear out and 2 to 3 are called a poisoner.
The "to look at" lines are right: the job ends in year 89, and the age ranges work for children, whom the check does not sample.

Three lives:
- **Kamila Koval** opens a healing house in year 48. In 52 her brother Yuri calls her a poisoner, people believe it, and she is afraid to brew. In 53 she brings a child through a fever.
- **Linnea Hedlund** brings a child through a fever in year 5 and tastes the wrong root. She lies days in labour with nobody there, and her son dies. In 9 one she sat up with dies, and she is afraid of her own brews.
- **Roman Gorski** opens a healing house after losing his work. He catches a fever at a sickbed, is said to have put an eye on Ilya Dubov's house, and loses a small daughter to a burn that festered.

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
8. `worker.skill` is the skill in the job of the work: whoever stands in from another job reads 0, like nobody at all.
