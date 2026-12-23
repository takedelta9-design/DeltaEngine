# Healer (years 1 to 89)

## 1. The job
The healer is who people send for before there are doctors: fevers, drinks, cuts gone bad, the sickness that goes round, the evil eye. She is trusted, then blamed more and more from year 30. The title ends in year 90.
Without her more people die of fevers and cuts, and households pick a culprit on their own.

## 2. What turns up
All rates are guesses, tuned in the simulation. I found no figure for patients per healer. One old London table puts fevers at about 1 death in 9 (rough).

| work | how often | likelier |
|---|---|---|
| fever to watch, 4 days | 0.07 a person a year | under 14, over 55, cold |
| sickness going round, 2 days | 3 in 10 who really catch what is going round | |
| evil eye | 0.018 a home a year | grief, fear, sickness, small places; rarer later |
| herb drink (rarely too strong; a cough left alone can turn to fever) | 0.12 a person a year | from 35 on, cold, grief |
| festering cut (added) | 0.012 a person a year | at work, old age, heat, a worn home |

## 3. What it does to people
- **Helped:** the night the fever broke. A drink eases grief and weariness, some sleep again. Smoking out a house eases its fear.
- **Helped badly:** people die. Families hold it against her. Some will have no healer again. A named "evil eye" sets two households against each other, and the neighbour against her.
- **Not helped:** the same card where hardly anybody can pay for her (private copy), beside the card alone: fever deaths a year 2.1 for 0.8 (years 1 to 50) and 3.5 for 2.2 (years 51 to 89), deaths from cuts 0.20 for 0.02 and 0.28 for 0.20. In a sickness nobody comes near the house.
- **Her:** proud of a child saved, ashamed of one lost, sometimes afraid to brew, much more often after a second in two years. She catches fevers, wears out, is called a poisoner: four times as often after a death, three times with a bad name.

## 4. Threads
- From year 48 she asks the apothecary (`medicine for a fever`, `ointment`) and the herb gatherer (`herbs for a cough`).
- Accusations and deaths ask the police officer (`brawl in the street`) and the mayor (`feud in the town`).
- Others may ask for her three roster works. An old break the bonesetter set badly asks for a drink years later. Midwife, bonesetter and herb gatherer stand in for her.
- Burns and deep wounds are the doctor's card; before year 90 she does them at half the skill.

## 5. Measured
The last try, with all finished cards beside it. `try_job.py`: nothing that has to be changed.

| | years 1 to 50 | years 51 to 89 |
|---|---|---|
| healers | 5 | 10 |
| fevers / sickness / drinks / cuts / evil eyes a year | 101 / 6 / 135 / 20 / 15 | 176 / 10 / 263 / 36 / 13 |
| dead a year, of all | 1.3 | 2.1 |

Years 51 to 89: fevers 78 % done well, 11 % badly, 6 % by themselves, 5 % not; busy 34 %. Of 100 healers in a year 5 catch a fever, 7 wear out and 2 are called a poisoner. Alone with the plumber she has 13 healers and 81 % of fevers go well.
Three lives:
- **Helga Strom** opens a healing house in year 35. In 39 she loses one she sat up with. In 42 she is called a poisoner and people believe it. In 43 she is taken up for a theft that was not hers, and dies on the gallows.
- **Eimear Duffy**, a carter who goes broke, opens a healing house at 54. She brings a child through a fever, later loses a patient and is afraid of her own brews, hears the next year of an evil eye on the house, and dies of a weak heart at 70.
- **Tor Jensen**, a quarry master, marries the healer Hedda Hagen, goes broke, and takes over her house when she dies. He brings children through fevers, sees Ingrid Norgaard go by lame whose bone he set, and dies of a fever at 67.

## 6. In the game (not built)
Morning: herbs cut and hung up. Day: people at her door with a cup, the sound of a mortar. Evening: she walks out with a lantern. Night: one lit window.
Now and then smoke from a byre, or shouting at her door. No healers are left when the dead walk; her drinks could be found again in an old house.

## 7. What the rules cannot do yet
1. She cannot change who dies of a sickness that goes round; that is settled before the card is asked.
2. `family` includes the healer in her own home and cannot leave her out. `{by}` then names the patient.
3. No sick cattle as her case, no pay in kind, nobody driven out of a town.
4. `worker.skill` is the skill in the job of the work: whoever stands in from another job reads 0, like nobody at all.
5. A `need` that comes years later leaves no memory unless that work does: an old break that aches is hardly ever remembered.
