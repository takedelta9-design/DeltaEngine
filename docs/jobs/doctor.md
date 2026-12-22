# Doctor

## 1. The job
Sent for when somebody is hurt or badly ill, from year 90. Early: on foot or horse, often wrong, bringing fevers home. Late: a practice or hospital, better medicine, tired people. Fevers and broken bones do not wait for year 90: the six troubles turn up from year 1, and before there are doctors a healer, nurse or midwife with a card goes. Without doctors these six kill about 45 a year in place of 5, and 6.7 in 100 grown-ups are lame in place of 0.1 (years 251 to 300; private copy where no doctor came).

## 2. What turns up
A case is a course of care, 2 to 7 days' work. All rates are guesses, leaning on two things remembered and not looked up: 1 in 100 breaks a bone in a year, 1 diagnosis in 10 is wrong. Cases a year, late:
- high fever 3,200: children and the old more; sick towns, damp homes; rarer after 150.
- broken bone 660: children, the old, the bold, hill country (in this world the ground at a place is at most 0.17 steep, so 0.02 to 0.12).
- burn 160: small children, crowded homes; half as often late.
- deep wound 250: the bold and hot-tempered, more often men.
- worn lungs 640: winter, older people, damp homes.
- weak heart 560: over 40; grief and weariness bring it on.

## 3. What it does to people
Helped: most get well, and send for the same doctor again. Some now fear for their heart.
Misjudged: "only a cold", "nerves", a bone set crooked, a dirty wound that turns to fever. Some die. Families are angry; some fear doctors and stay away. A fever taken for a cold is no deadlier than a fever nobody sees to.
Not seen: lameness, death, or the healer and bonesetter. A leg nobody sets can turn black, a burn nobody dresses lasts longer than one badly dressed.
The doctor: shame (a missed cold weighs less than a missed heart), pride, grief for a patient, a sickbed fever the family can catch, a fall on a night call (seldom deadly late), being worn down, the drops in the bag, which some die of.

## 4. Threads
Asks: apothecary, nurse, healer, bonesetter, head physician, mason (damp wall behind a cough), herb gatherer, scribe (will), lawyer (accused), barkeeper. Every accident that hurts asks for the doctor; today the plumber's burn.

## 5. Measured
`try_job`, years 251 to 300, private copy with the four faults of part 7 fixed: "nothing that has to be changed". 1,102 counted as doctors (some twice), busy 11 %, several times more doctors than in real life. 5,500 cases a year: 88 to 91 % done well, 7 to 11 % badly, at most 2 % not. About 5 deaths a year. A year: 40 lose a patient, 41 come to grief at night, 20 are worn down, 7 catch a fever, 3 take to the drops. About 4 doctors in 100 are deep in shame. Years 91 to 120: 10 to 16 % badly, 7 to 10 % not at all.

**On today's program it does not run:** it stops with a panic in the shared rules (lives.rs:496, fault 1 of part 7). With only that one fixed it still fails two or three checks, from faults 2 to 4.

Lives it printed:
- Oscar Munro, 38: set Lucia Cordero's bone so that it healed crooked. Behind it: Lucia Cordero, broke a bone.
- Pilar Neri, 63: had sent Beatriz Walsh home with drops for the stomach. Behind it: Beatriz Walsh, was short of breath on the stairs.
- Javier Fuentes, 36: Leandro Vance saying it was only a cold. Behind it: Sofia Fuentes, lay in a high fever; and behind that: was badly burnt.

## 6. In the game
Dawn: a child runs to the doctor's door. Morning: a queue, hands wrapped in cloth. Noon: rounds on foot, later by car. Night: a lantern, later a telephone, one lit window where somebody sits with the bag open. When the dead walk, the doctor is asked "bitten, or only a fever?" and can be wrong.

## 7. What the rules cannot do yet
Faults that any card with deaths or lasting hurt can meet:
1. `lives()` sizes `role` before `hearts()`. An owner who stops from fear or lameness gets an heir, and `roles()` panics. This card does, on the test world. Fix: resize `role` in `roles()`.
2. A card death can be dated before memories already written that year. Fix: after `die`, drop later ones.
3. An heir after such a death has no role. Fix: `roles()` after the last `heirs()`.
4. A card death can be dated more than 300 days before the birth of the dead man's child, already written. Fix: date it no earlier than 270 days before the latest birth of his children (for a mother, not before the birth).

Missing:
- No schooling. Heirs and newcomers are doctors at once; 54 % of those alive in year 300 are barely skilled.
- An owner who also does doctor work is counted twice (half of them): double dangers and years.
- `near` is per job. Before 90 a bone should go to the bonesetter, a fever to the healer.
- A price cannot change with the years, and a sick child's own empty purse is asked. So bills stay low. Early doctors should be dear.
- A job that asks for the doctor (plumber, roofer, miner) takes days off for the hurt, and the doctor's card takes them again. A work cannot tell whether another card asked for it.
- The healer and bonesetter cards bring fevers and bones of their own; nothing says that one trouble is not two cases.
- Doctors change nothing in the outbreaks of the sickness system.
- Shame cannot depend on the patient dying, nothing on how kind the doctor is, and the worst hurt are not seen first.
