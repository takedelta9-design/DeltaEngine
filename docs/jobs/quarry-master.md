# Quarry master

## 1. The job
He says where the rock is cut and whether a crack is serious. Early: an iron bar and black powder. Late: diggers, neighbours, lawyers.
Without him the quarryman, stonecutter or mine captain decides, half as well. More cracks pass as sound, and more faces come down.

## 2. What turns up
All rates are guesses. Per quarry, years 251 to 300 (about 45 quarries):
- **Crack in the wall:** 0.65 a year. More after frost, in wet places and in years 90 to 130; fewer with late surveys.
- **New face to open:** one in four years. A month's work for four.
- **Big order for stone:** one in seven years. **Complaint about the quarry:** one in three or four. Both more where many live.
- **Old face to fence off:** rare. A good fence helps for 30 years.
- **Dangers:** he slips at the top, a shot throws rock over the roofs, somebody walks over the old face at night, he is pressed for stone, he lies awake in the thaw.

## 3. What it does to people
- **A crack taken seriously:** now and then a man is called out just in time. Some lose pay and resent it.
- **A crack called safe:** rock may bury men, more likely at a poor quarry with a bold owner. The master carries the shame, the men say he was shown it, a lawyer may come. After a fall all are careful for ten years. If nothing falls, the crack often comes back.
- **A new face:** money and pride, or rotten rock and a crack later. It can dry a neighbour's spring.
- **To him:** sleepless thaws, falls, pressure to cut too hard. Some die under the face they went to sound.
- **To the town:** broken roofs, a neighbour hit by a stone, a walker over the edge.

## 4. Threads
- **He asks:** quarryman (rock slide, stone to break), digger driver, striker, stonecutter (gravestone), doctor, bonesetter, police officer (somebody missing), mason (damp wall), roofer, mayor (feud), lawyer, banker, storekeeper.
- **Asked by:** no finished card yet. The mine captain names him as a stand-in, and he names the mine captain.
- **Not his:** the slide itself (quarryman), dust and deafness (quarryman, stonecutter), a shot that hangs fire.

## 5. Measured
`try_job.py`: nothing that has to be changed. 45 people, busy 27 %. A year, in the last fifty: 29 cracks (14 % badly), 11 new faces, 7 orders, 13 complaints, 1.4 fences, 5 dangers. Dead 0.14: masters 0.06 (1.3 in 1,000 of them), townspeople 0.08.
Britain had 129 fatal quarry accidents in eleven months of 1898 and 1899, and a third of quarry deaths were falls (Commons answers of 1899 and 1906, seen only in search summaries). With about 90,000 workers (my guess) that is 1.5 in 1,000.
With the finished cards and a stand-in for the quarryman, about one person a year is buried after a missed crack.
- Arne Engdahl took over a stone firm at 33, and his shot put stones over the houses. Pressed for more stone, he went to sound a crack and died under it at 41. A year later his widow could not pay her debts, closed her store and went to serve at a bar.
- Petra Zorin, 77: found the spring gone dry after Katya Pavlov cut the new face.
- Saga Haugen, 42: had called safe a face that came down on the men. It was the crack of the year before.

## 6. In the game
At six he taps the rock along the top. At nine a horn, then the shot. At noon he argues under a crack with men who want their pay. At dusk a neighbour knocks, a stone in her hand. When the dead walk, he knows where the powder lies and which face to drop across a road. A pit with one ramp is easy to hold.

## 7. What the rules cannot do yet
1. A `need` reports nothing back. `case.dead` stays 0 when the slide he let happen kills, so his guilt and an inquest cannot depend on a death.
2. In `undone` the people of a business cannot be reached. A crack nobody looks at cannot fall on the men under it.
3. `risk` has no `more`. Money, boldness or a thaw cannot make a crack likelier to be passed, only what follows.
4. Nothing stays but a mark: no crack that widens, no height of a face, no homes near the quarry.
5. A card cannot stop the shots or shut a quarry.
