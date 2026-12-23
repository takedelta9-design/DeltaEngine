# Innkeeper (innkeeper, restaurant owner)

## 1. The job
Early: the one warm room of the street, a jug, a bench, credit on the slate. Late: a restaurant with staff, a loan and long hours. The owner sees who drinks, who fights and who sits alone.
Without it evenings are spent at home, fights run on, nobody stops a drinker, and weddings and funerals are not fed.

## 2. What turns up (years 251 to 300, about 50,000 people)
| work | a year | to whom | number from |
|---|---|---|---|
| evening at the inn (one guest's season) | 5,000 | more the lonely, grieving, warm, men | guess |
| wedding feast | 130 | a new bride: much joy, no children | guess |
| brawl | 120 | young, hot, angry men; idle places; half as often late | guess |
| drinking too much | 180 | grief, shame, pain, no work, loneliness | guess |
| funeral meal | 210 | whoever lost somebody close | guess |

Dangers per 100 owners a year: own best guest 2.5, slates never paid 4, cellar stairs 3.5 (a third of them break a bone), fever from a guest 1, fire 0.2.
About one bride in three who has no children gets a feast, and one in five of those gets two: a card cannot say "once".
Known: about 1 in 5 violent acts in England happen at a pub or club (ONS 2015). About 1690 England had one alehouse per 87 people (seen only in a second-hand summary). The run gives one owner per 110.

## 3. What it does
- **Guests:** a friend, a traveller's tale, a listener before year 190. Or wages gone, cards lost, words that start a feud.
  Before 190 a few die in a ditch on the way home. From 190 the drunk at closing time is the barkeeper's.
- **Drinkers:** most are refused or talked to. If not: savings, a quarrel at home, credit at the shop, sometimes death. Children may come to fear drink.
- **Feasts and fights:** guests make ties. A thin feast can end in a fight. A bad fight, or one nobody stops, kills or leaves a fear of crowds.
- **The owner:** unpaid slates, a barrel on the stairs, a guest's fever, their own drink. In England and Wales 1991 to 2000, publicans and bar staff had the most alcohol deaths of any job. How often here is a guess.

## 4. Threads
- **Asks:** baker, cook, brewer (feast); barkeeper (from 190: the guest who wants to be heard, the drunk on the way home); police officer; bonesetter, healer or doctor; storekeeper and banker (debts); lawyer (will, from 170); mayor (feud); watchman, fire fighter, carpenter (fire).
- **Asked:** the waiter sends a rude guest into a brawl; other cards may send somebody to the inn. When no innkeeper has time: barkeeper, waiter, brewer.

## 5. Measured
Tried together with the waiter, barkeeper, cook and plumber cards. 445 owners, busy 21 % of their days. From year 1, 51, 101 on: 6, 22, 56, 135, 275, 445. 1 case in 20 goes badly; of drinkers and fights 1 in 8 to 10.
About 1.6 die of it a year (of 550 in the land): 1 of drink they were not stopped from, 0.5 owners of their own drink. Nothing to change, nothing to look at.
- David Popov, 32: "the wages came home again. Behind it: Fedor Turner, drank more than was good for them; and behind that: looked for company of an evening."
- Seamus Sheridan, 72: "the night the benches went over at the inn. Behind it: Eoin Sheridan, a brawl at the inn; and behind that: Ciara Ahern, had a wedding to feast."
- Marina Ivanov, 35: "the sickness a guest brought into the house. Behind it: Bozena Ivanov, caught a fever from a guest off the road."

## 6. In the game
Morning: barrels up from the cellar. Noon: carters eat, horses in the yard. Evening: the regulars' bench, cards, a traveller talking. Ten: somebody is refused, a stool goes over. Midnight: one lamp, one mourner, the slate added up. Wedding days have tables in the street.
When the dead walk: thick walls, a full cellar, the place people run to. The owner knows who did not come tonight. Light and singing draw the dead.

## 7. What the rules cannot do yet
1. **Work from an event.** A wedding or a death cannot call a work; the card guesses from joy and grief. Wanted: `"on": "wedding"` and `"on": "death"`, once, on that day.
2. **A habit that stays.** Drinking is one case and one memory. Wanted: `person.drinks` (0 to 1) and an effect that raises or lowers it, so one drinker lasts ten years.
3. **Guests of one house.** `other` is anybody of the place. Wanted: `who: "guests"`, those the same innkeeper served this year, so there are regulars.
4. **A business's money and walls.** No effect takes money from the inn by itself or damages its house (`wear` is for homes).
5. **Talk that travels.** No effect passes one person's memory on to another.
6. **Travellers and their sickness.** Nobody lodges, and the guest's fever does not spread as the sicknesses in `ills.rs` do.
7. **Courting.** A tie never leads to a wedding.
8. **Night and season in what comes of it.** The ditch cannot be a winter's night.
9. **Once.** A work cannot be said to happen once: some brides get two feasts, and a death can be fed again a year later.
10. **The other one.** `need` does not carry `other` on: the police officer called to a brawl finds another second fighter.
