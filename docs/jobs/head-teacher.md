# Head teacher (schoolmaster)

## 1. The job
The head keeps a school going and decides who gets a second look. Early it is a poor man or woman in one room, paid in coins, eggs and turf. Late it is a staff, forms, inspectors and angry parents.
Without the job a child who stays away stays away, and a clever child of a poor house is never asked for.

## 2. What turns up
A year, in years 251 to 300. All rates are guesses.
- **School to run**: once for each school (9 in 10 get one), 100 days. 154.
- **Child who does not come**: age 6 to 14. More with many brothers and sisters, a poor house, grief, fear, a bad harvest, a hard winter; half as often late. Farmers and ploughmen ask for it too. 186, roughly 3 in 100 children. (England 2023/24: 20 in 100 missed a tenth or more, Department for Education. Ours counts only those somebody goes round for.)
- **Gifted child**: age 10 to 12, far likelier when curious. 55, roughly 7 in 100 children. Money at home decides: about 1 in 3 are sent on up to year 200, 4 in 5 in the last fifty. (England 1938: 9.5 in 100 went on to secondary school, a House of Commons figure read only in a search summary.)
- **Old pupil at the door**: 8 to 10 years after a gifted child. 13.

## 3. What it does to people
- Helped: fetched back, sometimes with boots. Sent on: a lasting joy, a tie to the head, pride at home. Evening classes make grown people better at their work, and one let drift learns to read.
- Not helped: shamed or afraid of school; unschooled, needing a scribe years later; kept home for the wage; never seen, and saying so ten years on.
- The head: pride when a pupil comes back, shame at the inspector, unpaid school money and debt at the shop (to year 170). Late, of 100 heads a year, 4 lose their voice, 1 catches a fever, 3 can bear it no longer and 4 get a parent's complaint. Nobody dies of the job itself.

## 4. Threads
- Asks: teacher (child that falls behind, hungry child), mayor (money for the school, feud), scribe, police officer (quarrel at home, somebody missing), healer or doctor, barkeeper, storekeeper.
- Asked by: farmer (harvest), ploughman (field to plough).

## 5. Measured
`try_job.py`, years 251 to 300: 170 people, busy 43 %, nothing that has to be changed. School to run 154 (89 % well, 11 % badly). Child 186 (86 % well, 12 % badly, 2 % not). Gifted 55 (84 % well, 16 % badly). Old pupil 13. Voice 7.5, fever 1.7, worn out 4.7, complaint 6.4, money owing 0 (8 around year 120). Deaths 0.
The 1 in 3 and 4 in 5 come from a try with the other finished cards and two works added only to count.

Three lives it printed:
- Siobhan Maclean, 37, year 170: "had to tell Sean Rafferty there were no boots to send the child in."
- Jane Hayward, 11, year 300: "sat at the back knowing it all already, and Oliver Wright never saw it."
- Kjell Eklund, 59, year 228: "had Liam Moller come back, grown, to say the school had made them."

## 6. In the game
- 7: the head unlocks and lights the stove. 8: the bell. Noon: counts the empty places. Afternoon: knocks at a door. Winter evenings: a lamp, and grown people on small benches.
- Prize day once a year. An inspector arrives. A child leaves with a box on a cart.
- When the dead walk: a big house with a yard and a bell, and somebody who knows every child and home, so knows who is missing.

## 7. What the rules cannot do yet
1. A mark cannot steer who takes up which job. A child sent on is no likelier to become a doctor; in a try one **not** sent on started as a doctor at 16. Needed: hiring that looks at marks.
2. Nobody can be moved: a child sent on does not leave home to study.
3. There is no fact for a home's money (`home.purse`). So the grown-ups decide first, by a `tie`, and `so` passes it to the child.
4. A later case cannot find the same worker: the old pupil meets whoever can come. Needed: a `need` that takes `worker` along as `other`.
5. A card cannot close, open or shrink a school, so the fight for the village school is missing.
6. There is no "once a year for each business": a rate of 2.5 and a mark stand in.
7. `more` has no "or", so early and late schooling needed two chains of effects.
