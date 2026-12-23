# Bonesetter

## 1. The job
Somebody with the knack pulls bones straight and puts shoulders home. Often a healer, a shepherd or a smith. Not always straight. From year 90 bones are the doctor's.
Without the job, bones knit by themselves and more people die of them.

## 2. What turns up (a year, in years 1-50 / 51-89)
- **bone to set**: more for young, old, bold, cold places and hard winters. 12 / 22.
- **shoulder out of joint**: young working men. Once out, it is 25 times as likely to come out again, for 25 years. 3 / 4, then 18 in years 251-300.
- **bone through the skin**: rare, urgent, deadly. 0.3 / 0.8.
- **old hip broken**: from about 60, women more, ice. 0.4 / 0.8.
- **back put out**: grown-ups who lift; a back that has gone once goes again. 5 / 17, then 480 in years 251-300.
- **beast with a broken leg**: farms and herds. 4 / 6.

About 1 adult in 100 breaks a bone a year today (Germany 2019). The card has about 7 in 1,000 everyday breaks; work accidents come from other cards. Shoulders are 25 to 55 in 100,000 today (US, UK, Oslo). The card has two to four times that early (a guess: hauling by hand) and about that after 89. Before antisepsis up to 40 or 50 of 100 died of a bone through the skin; here about 45 with nobody, 35 set badly, 8 set well. These figures are from search summaries. All other rates are guesses.

## 3. What it does to people
- **Helped**: weeks laid up, walks again, thinks well of who did it. A skilled hand can work an old stiffness loose, and somebody walks better than for years.
- **Set badly**: lame for good, blames them, may keep away next time, may die of splints bound too tight. The old break aches in later winters and asks for a herb drink.
- **Not helped**: crooked or dead. Somebody at home does their work. A poor worker asks for credit. A beast that must be killed is money out of the farm.
- **Who does it**: proud or ashamed of how a limb healed. A wrenched back, a fall from a horse at night, shouting in the street, sooner with a bad name. Screams they cannot forget, until some give up.

## 4. Threads
Asks the healer (fever to watch, evil eye, herb drink; all only until 89), the storekeeper (credit until payday), the police officer (brawl in the street) and itself (a hurt bonesetter needs another). Any job that breaks bones before year 90 can ask it.
`near`: healer, doctor, shepherd, herdsman, smith.
Shoulders and backs stay after 89, because no other job has them; the doctor stands in.

## 5. Measured
The last try, with all finished cards beside it: 3 bonesetters in years 1-50, 7 in years 51-89, busy 6 %. Dead a year of broken bones: 0.3 / 0.4. Years 51-89: 74 of 100 bones to set go well, 23 badly, 3 are not set; others stand in for a third.
`try_job.py`: nothing that has to be changed. To look at, all meant: busy little (it was done on the side); the two rare breaks are under 1 a year.
Alone with the plumber, beside the same card where hardly anybody can pay (private copy): dead a year 0.1 / 0.6 for 0.6 / 1.1, and 10 of 100 bones to set are never set for 87.
Three lives:
- **Lewis Wright** opens a healing house in year 49. In 51 he sets a bad break so that nobody can tell and sees Helen Thorne go by lame; in 53 he is shouted down in the street. He dies of a fever at 28.
- **Hedda Hagen** sees Harald go by lame and knows whose splints did it, later wrenches her own back hauling a joint into place, and sees Torsten go by lame.
- **Siobhan Hogan**, a healer, sets a bad break of Donal Innes's so that nobody can tell, sees Angus Dolan go by lame five years later, and drowns at 46.

## 6. In the game (for later)
A knock before light. By day a walk from farm to farm with laths and rags. In the evening a scream from a kitchen, where neighbours hold somebody down. At night a lantern on the road. One hears "lie still", then the click, and whose splints made the carter limp. Once the dead walk, a set leg decides who keeps up, and a shoulder put home is a fighter back.

## 7. What the rules cannot do yet
1. A `need` that comes years later leaves no memory unless that work does: the ache of an old break is hardly ever remembered.
2. `more` cannot ask somebody's job: a farmer's broken leg at harvest cannot ask for farm hands.
3. The title hangs only on the Healer's house. A smith with the knack is never called bonesetter, and their number follows the houses, not the bones.
4. A card cannot say which of the `near` did it, and they get none of the dangers. Their `worker.skill` reads 0.
