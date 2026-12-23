# Teacher

## 1. The job
From year 6. Early: one room, slates, a stove. Late: inspectors, breakfast, angry parents. Without teachers nobody learns letters and nobody sees which child is hungry.

## 2. What turns up (rates are tuned guesses)
- **class to teach**: where there is a school, about two in three years for each teacher, 125 days. Children get `letters` for 60 years, their home `reads` for 25. A class reaches a larger part of the place early, when there are few classes.
- **child that falls behind**: age 7 to 13. Half as often in a home that reads, up to three times as often in grief.
- **hungry child**: age 6 to 13. More in a lean year, a hard winter, a full house, a place without work.
- **grown-up at the evening school**: from year 60, without letters. They pay, and get better at their own job.
- **old pupil in the street**: 10 to 25 years after a class or extra lessons. Only the teacher the child still has a tie to gets the lines.
- Dangers: fever, a parent at the door, being worn down.

Looked up: London's school board called about 12 % of its children underfed in 1899. Mine is about 1 child in 70 a year, counting those other cards send. Teachers have more voice trouble (11 % against 6 %, Roy 2004); here 2 in 100 lose their voice a year. Early literacy of 40 % is from memory.

## 3. What it does to people
- Helped: letters, bread on the desk, a first written name, a tie with the teacher, less grief.
- Not helped: shame, fear of school, a faint at the bench, a child who stops coming, a letter somebody else must write ten years later.
- Years later: a thanks in the street, or a grown pupil who was laughed at or called slow crosses to the other side.
- The teacher: fevers, parents, inspectors, a child short after the school walk, a lost voice, drink. A complaint or a bad report can cost the post. Some give up.

## 4. Threads
- Asks me: head teacher and caretaker (hungry child, child that falls behind); farmer, miller, baker, colliery manager, mill owner, storekeeper (hungry child); deckhand, lawyer, ore washer (child that falls behind).
- I ask: head teacher, mayor, caretaker, scribe, storekeeper, doctor or healer, police officer, lawyer, barkeeper.

## 5. Measured
`try_job.py` with 94 cards, years 251 to 300: 1692 teachers, busy 31 %, nothing that has to be changed, 50,750 alive. A year: 1121 classes (5 % badly), 259 children behind (11 % badly), 83 hungry (16 % badly), 21 adults, 49 old pupils. Fever 49, parent 70, worn down 91. Nobody dies of it. The economy gives schools this many teachers; a card cannot change it.

Can read at 15 (two throwaway counting works, one try): 49 % in years 1 to 50, 63 % in 101 to 150, 78 % in 151 to 200, 90 % in 251 to 300.

- Galina Popov, 61, year 299: "was thanked in the street, years later, by Orlando Breen, whom they had taught to read." Behind it: had a class of thirty to teach, in 278.
- Nell Soto, 10, year 300: "was given breakfast by Josef Amaro before lessons, and nobody made a thing of it."
- Liam Ryan, 7, year 178: "was handed bread in front of the whole class."

## 6. In the game
At 7 children walk in, early each with a log. Chanting through the window all morning. At noon one child sits by the door without bread. At 16 a parent shouts. On winter evenings grown men and women bend over slates. When the dead walk: the teacher knows every child and who fetches them, and can quiet thirty at once.

## 7. What the rules cannot do yet
1. Only this card reads `letters`. Scribe, clerk, banker and lawyer should use `person.mark/letters`.
2. A child has no job, so `learn` does nothing. Schooling should make a later job quicker to learn.
3. No `place.children`: classes go by the number of teachers, and crowding cannot make them worse.
4. `same` finds the old teacher only while still at work. A teacher who has stopped cannot be met, and a pupil's death cannot reach the teacher.
5. No `tie` between two children, so no school friends or enemies.
6. A `need` skips the work's `more`: another card can send a toddler as a hungry child. The effects filter by age again.
7. The mayor's new school is not built.
