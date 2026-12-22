# Bonesetter

## 1. The job
Somebody with the knack pulls bones straight and puts shoulders home. Often a healer, a shepherd or a smith. Not always straight. From year 90 bones are the doctor's.
Without the job, bones knit by themselves. In a try with nobody at all who knows how, 83 of 100 were never set (13 with bonesetters). Deaths from breaks were 0.30 a year instead of 0.12 (years 1-50) and 1.8 instead of 0.54 (years 51-89).

## 2. What turns up (a year, in years 1-50 / 51-89)
- **bone to set**: more for young, old, bold and cold places. 7 / 16.
- **shoulder out of joint**: young working men, and whoever is lame already. 1 / 4, then 16 in years 251-300.
- **bone through the skin**: rare, urgent, deadly. 0.5 / 1.5.
- **old hip broken**: from about 60, women more. 0.2 / 1.3.
- **back put out**: grown-ups who lift. 7 / 16, then 360 in years 251-300.
- **beast with a broken leg**: farms and herds. 5 / 10.

About 1 adult in 100 breaks a bone a year today (Germany 2019). The card has about 7 in 1,000 everyday breaks; work accidents come from other cards. Shoulders are 25 to 55 in 100,000 today (US, UK, Oslo). The card has two to four times that early (a guess: hauling by hand) and about that after 89. Before antisepsis up to 40 or 50 of 100 died of a bone through the skin; here 45 with nobody, 35 set badly, 8 set well. These figures are from search summaries. All other rates are guesses.

## 3. What it does to people
- **Helped**: weeks laid up, walks again, thinks well of who did it.
- **Set badly**: lame for good, blames them, may keep away next time, may die of splints bound too tight.
- **Not helped**: crooked or dead. Somebody at home does their work. A poor worker asks for credit.
- **Who does it**: proud or ashamed of how a limb healed. A wrenched back, a fall from a horse at night, shouting in the street. Screams they cannot forget, until some give up.

## 4. Threads
Asks the healer (fever to watch, evil eye, herb drink; all only until 89), the storekeeper (credit until payday), the police officer (brawl in the street) and itself (a hurt bonesetter needs another). Any job that breaks bones before year 90 can ask it.
`near`: healer, doctor, shepherd, herdsman, smith.
Shoulders and backs stay after 89, because no other job has them; the doctor puts them back. With the doctor card, 88 of 100 shoulders went well and 12 badly.

## 5. Measured
The last try, with the healer, doctor, midwife and plumber cards beside it: 3 bonesetters in years 1-50, 9 in years 51-89, busy under 5 %. Dead a year of broken bones: 0.3 / 0.85. Of 100 bones to set, years 1-50: 58 well or by themselves, 13 badly, 29 not set; years 51-89: 60 / 21 / 20. Midwives take half the hands of the healing houses, and the shepherd and smith who could stand in have no card here; with the bonesetter alone 13 of 100 stay unset.
`try_job.py`: nothing that has to be changed. To look at, all meant: nobody does it in years 251-300 (a job of the old days); "person.age 5 to 1" is for babies, and the try only looks at grown-ups.
Three lives:
- **Lev Gorski**, born in year 22, sees Dunja Koval, Danilo Gorski and Yana Ruzic go by lame and knows whose splints did it. He takes over his father's healing house and dies at 29 of a poisoned hand got at a childbed.
- **Arne Falk** takes over a healing house at 33. At 57 he sets a bad break so that nobody can tell, at 58 he sees Adela Monti go by lame, and he cannot stop hearing somebody scream.
- **Yuri Svoboda**, a herder, paid Hana Kovac to splint a beast and had to kill it after all.

## 6. In the game (for later)
A knock before light. By day a walk from farm to farm with laths and rags. In the evening a scream from a kitchen, where neighbours hold somebody down. At night a lantern on the road. One hears "lie still", then the click, and whose splints made the carter limp. Once the dead walk, a set leg decides who keeps up, and a shoulder put home is a fighter back.

## 7. What the rules cannot do yet
1. `lasting` cannot be below 0: nobody can be made less lame. No breaking a crooked leg again, no working a stiff joint loose.
2. A `need` comes within days: an old break cannot ache in later winters.
3. Nothing says what somebody has had. "The same shoulder again" is only `person.lame`.
4. `more` cannot ask somebody's job: a farmer's broken leg at harvest cannot ask for farm hands.
5. The title hangs only on the Healer's house. A smith with the knack is never called bonesetter, and their number follows the houses, not the bones.
6. A card cannot say which of the `near` did it, and they get none of the dangers.
