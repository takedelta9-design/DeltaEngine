# Doctor

## 1. The job
Sent for when somebody is hurt or badly ill, from year 90. Early: on foot or horse, often wrong, bringing fevers home. Late: a practice or hospital, better medicine, tired people. Without doctors these six kill about 42 a year in place of 5, and 5.6 in 100 grown-ups are lame in place of 0.1 (years 251 to 300; private copy where no doctor came).

## 2. What turns up
A case is a course of care, 2 to 7 days' work. All rates are guesses, leaning on two things remembered and not looked up: 1 in 100 breaks a bone in a year, 1 diagnosis in 10 is wrong. Cases a year, late:
- high fever 3,200: children and the old more; sick towns, damp homes; rarer after 150.
- broken bone 620: children, the old, the bold, hills.
- burn 160: small children, crowded homes; half as often late.
- deep wound 260: the bold and hot-tempered, more often men.
- worn lungs 650: winter, older people, damp homes.
- weak heart 570: over 40; grief and weariness bring it on.

## 3. What it does to people
Helped: most get well, and send for the same doctor again. Some now fear for their heart.
Misjudged: "only a cold", "nerves", a bone set crooked, a dirty wound that turns to fever. Some die. Families are angry; some fear doctors and stay away.
Not seen: lameness, death, or the healer and bonesetter.
The doctor: shame, pride, grief for a patient, a sickbed fever the family can catch, a fall on a night call, being worn down, the drops in the bag, which some die of.

## 4. Threads
Asks: apothecary, nurse, healer, bonesetter, head physician, mason (damp wall behind a cough), herb gatherer, scribe (will), lawyer (accused), barkeeper. Every accident that hurts asks for the doctor; today the plumber's burn.

## 5. Measured
`try_job`, years 251 to 300: 1,013 counted as doctors (some twice), busy 13 %, several times more doctors than in real life. 5,500 cases a year: 88 to 90 % done well, 7 to 12 % badly, at most 2 % not. About 6 deaths a year. A year: 36 lose a patient, 32 come to grief at night, 18 are worn down, 6 catch a fever, 3 take to the drops. Years 91 to 120 (private copy): 11 to 15 % badly, 5 to 11 % not at all.

**It does not pass today:** 66 memories "of the dead or the unborn", 1 "work and no role". These are faults in the shared rules (7). With them fixed in a private copy: "nothing that has to be changed".

Lives it printed:
- Renzo Neri, 48: set Mila Markov's bone so that it healed crooked.
- Isaac Booth, 34: Adam Dale saying it was only a cold. Behind it: Maja Booth, lay in a high fever.
- Ciara Grady, 49: Lorcan Grady having nothing left for those at home. Behind it: Lorcan Grady, could not face another sickbed.

## 6. In the game
Dawn: a child runs to the doctor's door. Morning: a queue, hands wrapped in cloth. Noon: rounds on foot, later by car. Night: a lantern, later a telephone, one lit window where somebody sits with the bag open. When the dead walk, the doctor is asked "bitten, or only a fever?" and can be wrong.

## 7. What the rules cannot do yet
Faults that any card with deaths or lasting hurt can meet:
1. `lives()` sizes `role` before `hearts()`. An owner who stops from fear or lameness gets an heir, and `roles()` panics. My first draft did; the final card is only lucky. Fix: resize `role` in `roles()`.
2. A card death can be dated before memories already written that year. Fix: after `die`, drop later ones. It can also be dated long before the birth of a child already written (seen once).
3. An heir after such a death has no role. Fix: `roles()` after the last `heirs()`.

Missing:
- No schooling. Heirs and newcomers are doctors at once; 57 % of those alive in year 300 are barely skilled.
- An owner who also does doctor work is counted twice (half of them): double dangers and years.
- `near` is per job. Before 90 a bone should go to the bonesetter, a fever to the healer.
- A price cannot change with the years, and a sick child's own empty purse is asked. So bills stay low. Early doctors should be dear.
- Doctors change nothing in the outbreaks of the sickness system.
- Shame cannot depend on the patient dying, nothing on how kind the doctor is, and the worst hurt are not seen first.
