# Bonesetter

## 1. The job
Somebody with the knack pulls bones straight and puts shoulders home. Often a healer, a shepherd or a smith. Not always straight. From year 90 bones are the doctor's.
Without the job, bones knit by themselves. In a try with nobody at all who knows how, 87 of 100 were never set. Deaths from breaks were 0.60 a year instead of 0.12 (years 1-50) and 1.16 instead of 0.42 (years 51-100).

## 2. What turns up (a year, in years 1-50 / 51-100)
- **bone to set**: more for young, old, bold and cold places. 6 / 11.
- **shoulder out of joint**: young working men, and whoever is lame already. 1 / 2.5, then 14 in years 251-300.
- **bone through the skin**: rare, urgent, deadly. 0.3 / 0.9.
- **old hip broken**: from about 60, women more. 0.3 / 0.8.
- **back put out**: grown-ups who lift. 6 / 11.
- **beast with a broken leg**: farms and herds. 3.5 / 7.

About 1 adult in 100 breaks a bone a year today (Germany 2019). The card has about 7 in 1,000 everyday breaks; work accidents come from other cards. Shoulders are 25 to 55 in 100,000 today (US, UK, Oslo). The card has two to four times that early (a guess: hauling by hand) and about that after 89. Before antisepsis up to 40 or 50 of 100 died of a bone through the skin; here 45 with nobody, 35 set badly, 8 set well. These figures are from search summaries. All other rates are guesses.

## 3. What it does to people
- **Helped**: weeks laid up, walks again, thinks well of who did it.
- **Set badly**: lame for good, blames them, may keep away next time, may die of splints bound too tight.
- **Not helped**: crooked or dead. Somebody at home does their work. A poor worker asks for credit.
- **Who does it**: proud or ashamed of how a limb healed. A wrenched back, a fall from a horse at night, shouting in the street. Screams they cannot forget, until some give up.

## 4. Threads
Asks the healer (fever to watch, evil eye, herb drink), the storekeeper (credit until payday), the police officer (brawl in the street) and itself (a hurt bonesetter needs another). Any job that breaks bones before year 90 can ask it.
`near`: healer, doctor, shepherd, herdsman, smith.
Shoulders stay after 89, because no other job has them; the doctor puts them back. With a stand-in doctor card, 86 of 100 went well and 14 badly.

## 5. Measured
5 bonesetters in years 1-50, 12 in years 51-100. Dead a year: 0.12 / 0.42. Of 100 bones to set, years 1-50: 67 well, 22 badly, 10 not set; years 51-89: 75 / 20 / 6. (Counted by extra works in a copy of the card.)
`try_job.py`: nothing that has to be changed. To look at, all meant: nobody does it in years 251-300 (a job of the old days); "person.age 5 to 1" is for babies, and the try only looks at grown-ups; nobody is "weary" with only two cards.
Three it printed:
- "Mairead Cahill, 6: was pulled about by Aidan Moran and will not be again. Behind it: broke a bone."
- "Martha Marsh, 60: sees Gudrun Wright go by lame and knows whose splints did it." Her page also has a son dead "of a wound that turned black round a badly set bone".
- "Owen Hunter, 37: paid Alexei Popov to splint a beast and had to kill it after all."

## 6. In the game (for later)
A knock before light. By day a walk from farm to farm with laths and rags. In the evening a scream from a kitchen, where neighbours hold somebody down. At night a lantern on the road. One hears "lie still", then the click, and whose splints made the carter limp. Once the dead walk, a set leg decides who keeps up, and a shoulder put home is a fighter back.

## 7. What the rules cannot do yet
1. `lasting` cannot be below 0: nobody can be made less lame. No breaking a crooked leg again, no working a stiff joint loose.
2. A `need` comes within days: an old break cannot ache in later winters.
3. Nothing says what somebody has had. "The same shoulder again" is only `person.lame`.
4. `more` cannot ask somebody's job: a farmer's broken leg at harvest cannot ask for farm hands.
5. The title hangs only on the Healer's house. A smith with the knack is never called bonesetter, and their number follows the houses, not the bones.
6. A card cannot say which of the `near` did it, and they get none of the dangers.
