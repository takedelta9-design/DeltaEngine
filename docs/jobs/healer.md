# Healer (years 1 to 89)

## 1. The job
The healer is who people send for before there are doctors: fevers, drinks, cuts gone bad, the sickness that goes round, the evil eye. She is trusted, then blamed more from year 30. The title ends in year 90.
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
- **Helped:** days in bed, then up; the night the fever broke. A drink eases grief and weariness, some sleep again. Smoking out a house eases its fear.
- **Helped badly:** people die. Only where somebody died do those closest turn on her: anger, no healer in the house again, now and then a brawl. A death through her mistake costs the house custom. A named "evil eye" sets two households against each other, and the street against the one named.
- **Her:** proud of a child saved, ashamed of one lost, sometimes afraid to brew, much more often after a second in two years. A drink that killed stays with her. She catches fevers, wears out, is called a poisoner: four times as often after a death, three times with a bad name. One in eight who are called that gives the work up.

## 4. Threads
- Asks the apothecary (`medicine for a fever`, `ointment`), the herb gatherer (`herbs for a cough`), the police officer (`brawl in the street`), the mayor (`feud in the town`), and herself: a drink that did harm brings the same healer back to the fever.
- Others may ask for her three roster works. An old break the bonesetter set badly asks for a drink years later. Midwife, bonesetter and herb gatherer stand in for her.
- Burns and deep wounds are the doctor's card; before year 90 she does them at half the skill.

## 5. Measured
The last try, with all cards beside it (92). `try_job.py`: nothing that has to be changed.

| | years 1 to 50 | years 51 to 100 (healers until 89) |
|---|---|---|
| healers | 7 | 14 |
| fevers / sickness / drinks / cuts / evil eyes a year | 142 / 6 / 178 / 25 / 20 | 262 / 19 / 355 / 49 / 20 |
| dead a year, of all | 1.7 | 2.1 |

Fevers 81 % done well, 10 % badly, 5 % by themselves, 4 % not; busy 37 %. Of 100 healers in a year 4 catch a fever, 7 wear out and 1 is called a poisoner.
A private copy where hardly anybody can pay the five healing cards (one run): deaths from fevers a year 2.5 and 3.0 in the two periods against 1.4 and 1.9, from cuts 0.3 and 0.4 against 0.2 and 0.2.
Three lives:
- **Lucy Booth** takes over a healing house in year 36. In 43 she brings a child through a fever. In 54 she sits up with Rose Salazar and loses the patient. In 55 Ralph Parker calls her a poisoner, people believe it, and she gives up the work.
- **Conor Flynn** opens a healing house in 15. In 47 he is said to have put an eye on Johanna Vinter's house; in 49 he sits up with Sinead Gilmour and loses the patient all the same. He dies of a fever at 75.
- **Ylva Sund**, an innkeeper with a healing house from 12, is afraid of her own brews after a death, loses a second child or mother at a childbed in 14, catches a fever at a sickbed and dies of a weak heart at 50.

## 6. In the game (not built)
Morning: herbs cut and hung up. Day: people at her door with a cup, the sound of a mortar. Evening: she walks out with a lantern. Night: one lit window.
Now and then smoke from a byre, or shouting at her door. No healers are left when the dead walk; her drinks could be found again in an old house.

## 7. What the rules cannot do yet
1. She cannot change who dies of a sickness that goes round; that is settled before the card is asked.
2. No sick cattle as her case, no pay in kind, nobody driven out of a town.
3. A `need` that comes years later leaves no memory unless that work does: an old break that aches is hardly ever remembered.
