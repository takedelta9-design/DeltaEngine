# Quarry master

## 1. The job
He says where the rock is cut and whether a crack is serious. Early: an iron bar and black powder. Late: diggers, neighbours, lawyers.
Without him the quarryman, stonecutter or mine captain decides, half as well. More cracks pass as sound, and more faces come down.

## 2. What turns up
All rates are guesses. Per quarry, years 251 to 300 (about 37 quarries):
- **Crack in the wall:** about 0.7 a year. More after frost, in wet places and in years 90 to 130; fewer with late surveys.
- **New face to open:** one in three years. A month's work for four.
- **Big order for stone:** one in seven years. **Complaint about the quarry:** one in three or four. Both more where many live.
- **Old face to fence off:** rare. A good fence helps for 30 years.
- **Dangers:** he slips at the top, somebody walks over the old face at night, he is pressed for stone, he lies awake in the thaw.

## 3. What it does to people
- **A crack taken seriously:** now and then a man is called out just in time. Some lose pay and resent it.
- **A crack called safe:** rock may bury men, more likely at a poor quarry with a bold owner. The master carries the shame, the men say he was shown it, a lawyer may come. After a fall all are careful for ten years. If nothing falls, the crack often comes back.
- **A new face:** money and pride, or rotten rock and a crack later. It can dry a neighbour's spring.
- **To him:** sleepless thaws, falls, pressure to cut too hard. Some die under the face they went to sound.
- **To the town:** a walker over the edge, a dry spring, quarrels about the shots.

## 4. Threads
- **He asks:** quarryman (rock slide, stone to break), digger driver, striker, doctor, bonesetter, police officer (somebody missing), mason (damp wall), mayor (feud), lawyer, banker, storekeeper.
- **Asked by:** the quarryman (crack in the wall, new face to open). The mine captain names him as a stand-in, and he names the mine captain.
- **Not his:** the slide itself, and stones from a shot that hit homes or people (quarryman); dust (quarryman, stonecutter); a gravestone, which every death asks of the stonecutter by itself.

## 5. Measured
`try_job.py` with the other finished cards, the quarryman's and the stonecutter's: nothing that has to be changed. 37 people, busy 30 %. A year, in the last fifty: 27 cracks (12 % badly), 11 new faces (22 % badly), 5 orders, 10 complaints, 1.1 fences, 2 dangers. Dead by this card 0.04 a year: masters 0.02 (0.5 in 1,000 of them, up to 2.5 in years 151 to 200), townspeople 0.02. The quarryman's rock slide, which a missed crack asks for, kills 0.02 to 0.08 a year. These counts are small and jump from one try to the next.
Britain had 129 fatal quarry accidents in eleven months of 1898 and 1899, and a third of quarry deaths were falls (Commons answers of 1899 and 1906, seen only in search summaries). With about 90,000 workers (my guess) that is 1.5 in 1,000.
- Year 90, Mila Dragov, 29: had called safe a face that came down on the men.
- Year 189, Claudio Pinto, 39, slipped at the top of the face while looking for cracks and died in the fall.
- Year 298, Oscar Lynch, 17: said Isla Regan had been shown the crack and sent them back under it.

## 6. In the game
At six he taps the rock along the top. At nine a horn, then the shot. At noon he argues under a crack with men who want their pay. At dusk a neighbour knocks to complain of the shots. When the dead walk, he knows where the powder lies and which face to drop across a road. A pit with one ramp is easy to hold.

## 7. What the rules cannot do yet
1. A `need` reports nothing back. `case.dead` stays 0 when the slide he let happen kills, so his guilt and an inquest cannot depend on a death.
2. In `undone` the people of a business cannot be reached. A crack nobody looks at cannot fall on the men under it.
3. `risk` has no `more`. Money, boldness or a thaw cannot make a crack likelier to be passed, only what follows.
4. Nothing stays but a mark: no crack that widens, no height of a face, no homes near the quarry.
5. A card cannot stop the shots or shut a quarry.
6. A card may only ask for the works the roster names, so the quarryman's flying stone cannot send the neighbour's complaint here.
