# The living world: everything in it and its cycle

A list to agree on (2026-12-20). It belongs to `PEOPLE_PLAN.md`.

**Built on 2026-12-21 (0.9.0):** the animals (`ANIMALS.md`: how they run and what is weak), and things in every house by its rooms (`stores.rs`). **Not built:** plants that change through the years, items that are
made, traded, worn out and thrown away. What lies in a cupboard follows from the house, not from who lived there.

The numbers are starting values from general knowledge. They were not looked up one by one, and they get tuned once the simulation can count what happens.
`python docs/living_world_check.py` reads the tables below and says where a cycle has a gap. Change a table, then run it again.

## Decided
- It runs over the same 300 years as the people, in steps of half an hour: 48 a day, about 5.3 million in all.
- Animals can die out for good. Nothing puts them back.
- Everything has a cycle: it comes from somewhere, is used, and ends as something else.
- The bird models stay. All other animals are cubes for now.
- None of this shows on the map. It is there for the game.
- Making a new world may take up to 30 minutes in all. With the measured speed and real rules at twice the cost, that is room for about 150,000 big animals one by one.

## How one thing turns into the next
- **Grass**: sun, rain and good soil make it grow, animals eat it, their dung feeds the soil. Eaten too short, it thins out and the ground goes bare; left alone, bushes come, then trees.
- **Seeds**: they travel by wind, by water, in fur, and in stomachs. An animal leaves them where it goes **and where it dies**. Nuts that a squirrel buried come up when the squirrel dies before it digs them out.
- **Death**: a body feeds whoever finds it (fox, raven, eagle, bear, wolf), then insects, then the soil. Grass is greener there for some years, and the seeds it carried sprout.
- **Soil**: every harvest takes from it. Dung, ash, dead leaves, beans, clover and a year of rest give back. Farmers who forget that get poorer every year.
- **Things**: made by somebody, sold in a shop, kept in a home, used, mended, worn out, and then burnt, rotted, thrown on the tip or melted down again.
- **After the outbreak**: the making stops and the using goes on. Shops empty, food spoils, cattle starve in the barn or run wild, fields turn to meadow and then to woods. No extra rules are needed for it.

## What is written down for each
| what | how many | what it records |
|---|---|---|
| Patch of land, 256 m | about 620,000 on land | soil, moisture, grass in kg, dead leaves and wood, seeds lying in the ground by kind, trees by kind and age, small animals by kind, whose land it is, things lying about |
| Big animal | one record each | kind, sex, born, mother, father, herd, where it is, home patch, hunger, thirst, health, sickness, carries young until, seeds in fur and stomach, owner, inherited traits, **when it acts next** |
| Small animal | a number per patch | how many, how well fed, sickness among them |
| Building | about 22,000 | its bucket: how many of each item, how old they are on average, money |
| Person | 50,000 | as now, and also: hunger, what they carry and wear, what they own, where they are at this half hour |
| Special thing | one record each | guns, vehicles, rings, photographs, a grandfather's axe: who made it, who owned it, where it is |

## When things happen
| every | what |
|---|---|
| half hour | big animals graze, drink, hunt, flee, sleep; people work, eat, walk home; whoever has nothing to do is skipped until it has |
| day | grass grows, food ages, cows are milked, people shop, small animals eat and are eaten, sickness passes on |
| season | mating, young, birds leave and return, sowing, harvest, leaves fall, seeds travel |
| year | trees grow a ring, animals age out, traits of herds shift, prices settle, buildings wear |

## Wild animals
Kept as: `one` is an animal with its own life, `count` is a number in each patch. Young a year = young at once x times a year.

| animal | lives in | eats | kg | first young (months) | carries (days) | young at once | times a year | gets old (years) | needs (km2) | awake | together | kept as |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| red deer | woods, meadows | grass, young trees, acorns, crops | 150 | 28 | 235 | 1 | 1 | 14 | 8 | dawn, dusk | herd | one |
| roe deer | woods, fields | grass, young trees, berries, crops | 25 | 24 | 290 | 2 | 1 | 10 | 0.5 | dawn, dusk | alone | one |
| moose | cold woods, bogs | young trees, water plants, bark | 400 | 30 | 235 | 1.2 | 1 | 16 | 20 | dawn, dusk | alone | one |
| reindeer | tundra | lichen, grass | 120 | 28 | 228 | 1 | 1 | 14 | 10 | day | big herd | one |
| wild boar | woods, fields | acorns, nuts, roots, insects, crops, carrion | 80 | 15 | 115 | 5 | 1 | 9 | 6 | night | family | one |
| ibex | mountains | grass, lichen | 70 | 36 | 167 | 1 | 1 | 14 | 3 | day | herd | one |
| beaver | rivers | bark, water plants, young trees | 20 | 30 | 107 | 3 | 1 | 10 | 1 | night | family | one |
| hare | fields, meadows | grass, crops, bark | 4 | 8 | 42 | 3 | 3 | 4 | 0.3 | dusk | alone | count |
| rabbit | meadows, dunes | grass, crops | 1.8 | 5 | 30 | 5 | 5 | 2 | 0.01 | dusk | warren | count |
| squirrel | woods | nuts, acorns, seeds, mushrooms, eggs | 0.3 | 11 | 38 | 4 | 2 | 4 | 0.03 | day | alone | count |
| mouse | woods, fields, houses | seeds, acorns, insects, stored food | 0.02 | 2 | 20 | 6 | 5 | 1 | 0.001 | night | family | count |
| rat | towns, barns | stored food, rubbish, eggs, carrion | 0.3 | 3 | 22 | 8 | 5 | 1.5 | 0.001 | night | pack | count |
| hedgehog | gardens, hedges | insects, earthworms, snails | 0.8 | 11 | 35 | 4 | 1 | 4 | 0.2 | night | alone | count |
| badger | woods | earthworms, roots, insects, berries | 11 | 18 | 49 | 3 | 1 | 7 | 0.6 | night | family | one |
| otter | rivers, coast | fish, frogs, shellfish | 8 | 26 | 62 | 2 | 1 | 8 | 15 | night | alone | one |
| fox | everywhere | mouse, rabbit, hare, chicken, carrion, berries | 6 | 11 | 52 | 5 | 1 | 5 | 3 | night | pair | one |
| wolf | woods, tundra, mountains | red deer, roe deer, moose, reindeer, wild boar, sheep, carrion | 40 | 23 | 63 | 5 | 1 | 8 | 30 | night | pack | one |
| lynx | woods, mountains | roe deer, hare, rabbit, ibex | 22 | 24 | 70 | 2 | 1 | 11 | 60 | night | alone | one |
| brown bear | woods, mountains | berries, fish, roots, honey, insects, carrion, red deer | 180 | 60 | 220 | 2 | 0.5 | 22 | 60 | day, sleeps in winter | alone | one |
| seal | coast | fish | 90 | 50 | 240 | 1 | 1 | 25 | 5 | day | colony | one |
| camel | desert | young trees, dry grass | 500 | 50 | 390 | 1 | 0.5 | 35 | 30 | day | herd | one |
| gazelle | dry grassland | grass, young trees | 25 | 14 | 170 | 1 | 1.5 | 9 | 1 | day | herd | one |
| zebra | dry grassland | grass | 300 | 40 | 370 | 1 | 0.7 | 18 | 3 | day | herd | one |
| elephant | dry grassland, hot forest | grass, bark, young trees, fruit | 4000 | 150 | 660 | 1 | 0.22 | 60 | 15 | day | herd | one |
| lion | dry grassland | zebra, gazelle, cattle, carrion | 160 | 42 | 110 | 3 | 0.5 | 12 | 40 | night | pride | one |
| monkey | hot forest | fruit, seeds, insects, crops | 8 | 50 | 165 | 1 | 0.7 | 22 | 0.2 | day | troop | one |
| crocodile | hot rivers | fish, gazelle, zebra, carrion | 200 | 120 | 85 | 35 | 1 | 50 | 1 | day | alone | one |
| snake | warm land | mouse, rat, frogs, eggs | 0.6 | 36 | 60 | 10 | 0.6 | 12 | 0.05 | day | alone | count |
| frogs | ponds, rivers | insects | 0.03 | 30 | 10 | 1000 | 1 | 5 | 0.001 | night | many | count |
| fish | rivers, lakes, sea | water plants, insects, fish | 1 | 30 | 20 | 5000 | 1 | 8 | 0.001 | day | school | count |
| shellfish | coast | water plants | 0.05 | 18 | 20 | 5000 | 1 | 8 | 0.001 | always | bank | count |
| insects | everywhere | leaves, nectar, carrion, dung, deadwood | 0.0001 | 1 | 5 | 100 | 4 | 0.3 | 0.0001 | day | many | count |
| earthworms | soil | dead leaves, dung | 0.004 | 10 | 60 | 10 | 3 | 4 | 0.0001 | night | many | count |
| snails | damp land | leaves, crops | 0.01 | 14 | 25 | 40 | 1 | 4 | 0.0001 | night | many | count |
| wild bees | woods, meadows | nectar | 0.0001 | 1 | 21 | 1000 | 10 | 0.2 | 0.1 | day | swarm | count |

## Birds (the ten models we have)
| animal | lives in | eats | kg | first young (months) | carries (days) | young at once | times a year | gets old (years) | needs (km2) | awake | together | kept as | winter |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| robin | woods, gardens | insects, earthworms, berries | 0.018 | 12 | 14 | 5 | 2 | 3 | 0.01 | day | pair | count | stays |
| barn swallow | farms, villages | insects | 0.019 | 12 | 15 | 5 | 2 | 4 | 0.05 | day | flock | count | flies south |
| mallard | lakes, rivers | water plants, insects, seeds, snails | 1.15 | 12 | 28 | 10 | 1 | 5 | 0.1 | day | flock | count | stays where water is open |
| herring gull | coast, harbours | fish, shellfish, rubbish, eggs | 1 | 48 | 28 | 3 | 1 | 18 | 0.1 | day | colony | count | stays |
| raven | woods, mountains | carrion, eggs, insects, seeds, rubbish | 1.2 | 36 | 21 | 5 | 1 | 13 | 5 | day | pair | one | stays |
| barn owl | fields, barns | mouse, rat, frogs | 0.33 | 12 | 31 | 5 | 1 | 5 | 3 | night | pair | one | stays |
| grey heron | rivers, lakes | fish, frogs, mouse | 1.5 | 24 | 26 | 4 | 1 | 10 | 2 | day | colony | one | stays where water is open |
| white stork | wet meadows, roofs | frogs, insects, mouse, earthworms | 3.4 | 40 | 33 | 3 | 1 | 20 | 4 | day | pair | one | flies south |
| golden eagle | mountains, moor | hare, rabbit, ibex, carrion | 4.5 | 54 | 43 | 1.5 | 1 | 22 | 60 | day | pair | one | stays |
| scarlet macaw | hot forest | fruit, nuts, seeds | 1 | 42 | 25 | 2 | 0.7 | 35 | 1 | day | pair | one | stays |

## Farm animals
The settlers bring the first ones by ship.

| animal | lives in | eats | kg | first young (months) | carries (days) | young at once | times a year | gets old (years) | needs (km2) | awake | together | kept as | gives while alive |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cattle | pastures, barns | grass, hay, turnips, animal feed | 550 | 27 | 283 | 1 | 1 | 14 | 0.01 | day | herd | one | milk, manure, pulls ploughs and carts |
| sheep | pastures, hills | grass, hay, turnips | 70 | 18 | 147 | 1.5 | 1 | 10 | 0.002 | day | flock | one | wool, milk, manure |
| goat | hills, yards | grass, hay, young trees, leaves | 55 | 16 | 150 | 2 | 1 | 12 | 0.002 | day | flock | one | milk, manure |
| pig | yards, woods | acorns, turnips, potatoes, rubbish, animal feed | 180 | 12 | 114 | 10 | 2 | 8 | 0.001 | day | litter | one | manure |
| horse | pastures, stables | grass, hay, oats | 550 | 45 | 340 | 1 | 0.7 | 24 | 0.01 | day | herd | one | carries and pulls, manure |
| chicken | yards | seeds, insects, oats, animal feed | 2.2 | 6 | 21 | 8 | 2 | 6 | 0.0001 | day | flock | count | eggs, feathers |
| goose | yards, ponds | grass, oats | 5 | 14 | 30 | 8 | 1 | 14 | 0.0005 | day | flock | count | eggs, feathers |
| dog | homes | meat, carrion, pet food | 28 | 18 | 63 | 6 | 1 | 12 | 0.001 | day | with people | one | guards, herds, hunts |
| cat | homes, barns | mouse, rat, fish, pet food | 4 | 10 | 65 | 4 | 2 | 13 | 0.01 | night | alone | one | keeps mice and rats away |
| honeybees | hives | nectar | 0.0001 | 1 | 21 | 1000 | 10 | 0.2 | 5 | day | hive | count | honey, beeswax, better harvests around |

### How breeding works (cattle as the example, the others alike)
1. **Ages**: calf for 8 months, then heifer or young bull, then cow, bull or ox. Every animal knows its mother and father, like the people do.
2. **Mating**: a cow is ready every 21 days. It needs a bull in the herd, or the farmer pays a neighbour for theirs. No bull within reach means no calves.
3. **Young**: 283 days later one calf, seldom two. A hungry or sick cow can lose it.
4. **Milk**: about 300 days from the calf on, 5 litres a day in year 1 and 25 in year 300. Then two months of rest before the next calf.
5. **Traits**: size, milk, temper, health and colour lie between those of the parents, with a little chance. Farmers keep the best and sell the rest, so herds get better over generations, and each valley gets its own look.
6. **Too closely related**: parents from the same family give weaker calves, so farmers have to trade animals.
7. **Winter**: a cow eats about 2.5 tons of hay from November to April. Too little hay in autumn means some are slaughtered or sold, so a dry summer makes meat cheap and milk dear.
8. **Sickness**: goes from animal to animal on the same engine as with the people, and some kinds go over to them.
9. **Getting away**: animals that break out, or are left behind, live on in the wild or die there. Wolves, lions and thieves take some.

## Trees (the 29 we have)
Climate, blossom, fruit season, age and how far seeds go are already written down for each. New are these columns.
Seeds go by: `wind`, `water`, `eaten` (left where the animal goes or dies), `hoarded` (buried by squirrels and mice, sprouts when forgotten or when they die), `fur`.

| plant | seeds go by | gives | eaten by animals |
|---|---|---|---|
| acacia | eaten | log, branches, resin | young trees, leaves |
| alder | wind, water | log, branches | young trees, bark |
| ash | wind | log, branches | young trees, leaves |
| baobab | eaten | wild fruit, bark | fruit, bark |
| beech | hoarded | log, branches, nuts | nuts, young trees |
| cherry | eaten | log, branches, wild fruit | fruit, young trees |
| cork oak | hoarded | cork, branches, log | acorns, young trees |
| cypress | wind | log, branches | seeds |
| dwarf mountain pine | wind | branches, resin | seeds |
| hornbeam | wind | log, branches | seeds, young trees |
| italian cypress | wind | log, branches | seeds |
| kapok | wind | log, stuffing | nectar, seeds |
| larch | wind | log, branches, resin | seeds, young trees |
| linden | wind | log, branches | nectar, young trees |
| mangrove | water | log, branches | leaves |
| maple | wind | log, branches | young trees, nectar |
| norway spruce | wind | log, branches, resin | seeds, bark |
| oak | hoarded | log, branches, bark | acorns, young trees |
| olive | eaten | olives, branches | fruit |
| palm | water | wild fruit, branches | fruit |
| quaking aspen | wind | log, branches | bark, young trees |
| saguaro | eaten | wild fruit | fruit, nectar |
| scots pine | wind | log, branches, resin | seeds, young trees |
| silver birch | wind | log, branches, bark | seeds, young trees |
| stone pine | hoarded | nuts, log, resin | nuts, seeds |
| subalpine fir | wind | log, branches | seeds, young trees |
| swiss stone pine | hoarded | nuts, log | nuts, seeds |
| treefern | wind | branches | leaves |
| willow | wind, water | wicker, branches | bark, young trees |

## Small plants (the 24 we have, and what still has to be added)
| plant | seeds go by | gives | eaten by animals |
|---|---|---|---|
| agave | eaten | fibre | nectar |
| anemone | hoarded | | nectar |
| bamboo | wind | cane | young trees, leaves |
| banana | eaten | wild fruit | fruit, leaves |
| bilberry | eaten | berries | berries, leaves |
| bluebell | falls | | nectar |
| bramble | eaten | berries | berries, leaves |
| cattail | wind, water | reeds | roots, water plants |
| cotton grass | wind | | grass |
| dry grass | wind, fur | hay | dry grass, seeds |
| dwarf willow | wind | | leaves, bark |
| forest fern | wind | | |
| foxglove | wind | herbs | nectar |
| hazel | hoarded | nuts, wicker | nuts, young trees |
| heather | wind | | leaves, nectar |
| lavender | falls | herbs | nectar |
| meadow | wind, fur, eaten | hay, herbs | grass, seeds, nectar |
| prickly pear | eaten | wild fruit | fruit |
| reed | wind, water | reeds | water plants |
| reindeer lichen | wind, fur | | lichen |
| rockrose | falls | resin | nectar |
| rosebay willowherb | wind | herbs | nectar, leaves |
| sagebrush | wind | herbs | leaves |
| waterlily | water | | water plants, nectar |
| mushrooms (new) | wind | mushrooms | mushrooms |

## Crops (all new)
Sown and ripe as days of the year in mild land. Yield in tons from a hectare in year 1 and year 300. Soil: what a harvest takes (-) or gives back (+).

| crop | sown | ripe | yield year 1 | yield year 300 | soil | gives | climate |
|---|---|---|---|---|---|---|---|
| wheat | 270 | 210 | 1 | 7 | -3 | wheat, straw | mild |
| barley | 85 | 200 | 1 | 6 | -2 | barley, straw | cool |
| oats | 85 | 210 | 0.9 | 5 | -2 | oats, straw | cool |
| maize | 120 | 265 | 1.5 | 9 | -3 | maize | warm |
| potatoes | 105 | 235 | 8 | 40 | -2 | potatoes | cool, mild |
| beans | 120 | 225 | 0.7 | 2.5 | +2 | beans | mild, warm |
| cabbage | 110 | 240 | 15 | 50 | -2 | cabbage | cool, mild |
| onions | 90 | 225 | 8 | 40 | -1 | onions | mild |
| carrots | 100 | 230 | 10 | 50 | -1 | carrots | mild |
| turnips | 150 | 270 | 10 | 40 | -1 | turnips | cool, mild |
| sugar beet | 95 | 285 | 15 | 70 | -2 | sugar beet | mild |
| flax | 95 | 200 | 0.5 | 1.5 | -1 | flax | cool, mild |
| cotton | 115 | 290 | 0.3 | 1 | -2 | cotton | hot |
| hops | 95 | 245 | 0.5 | 2 | -1 | hops | mild |
| grapes | 100 | 265 | 3 | 8 | -1 | grapes | warm |
| apples | 115 | 260 | 5 | 35 | 0 | apples | mild |
| clover | 90 | 160 | 2 | 8 | +3 | hay | mild |
| hay meadow | 80 | 165 | 2 | 9 | -1 | hay, herbs | everywhere green |

A part of every harvest is kept as seed: about a fifth of the grain in year 1, a fortieth in year 300. A hungry winter in which the seed is eaten means no harvest the year after.

## Things
Sold as: the ware of `trades.rs` it belongs to, so the prices of today go on working. Keeps: days until half of it is spoilt. Lasts: years of use.
Ends as: `eaten`, `burnt`, `rots`, `spent` (gone with its use), `buried` (on the tip), `made` (goes into something else), or the thing it turns into.

### Raw materials
| item | sold as | kg | from year | keeps | ends as |
|---|---|---|---|---|---|
| log | Timber | 40 | 1 | | made, burnt, rots |
| branches | Timber | 3 | 1 | | burnt, made, rots |
| bark | Timber | 1 | 1 | | made, burnt |
| resin | Timber | 0.5 | 1 | | made |
| cork | Timber | 0.2 | 1 | | made |
| wicker | Timber | 1 | 1 | | made, rots |
| cane | Timber | 1 | 1 | | made, rots |
| reeds | Timber | 2 | 1 | | made, rots |
| stone | Stone | 20 | 1 | | made |
| clay | Stone | 10 | 1 | | made |
| sand | Stone | 10 | 1 | | made |
| iron ore | Ore | 10 | 1 | | made |
| copper ore | Ore | 10 | 6 | | made |
| lead ore | Ore | 10 | 6 | | made |
| minerals | Ore | 5 | 40 | | made |
| coal | Coal | 10 | 62 | | burnt, made |
| salt | Shops | 1 | 1 | | eaten, made |
| water | Shops | 1 | 1 | | eaten, made |
| herbs | Medicine | 0.1 | 1 | 200 | made |
| hay | Meat and milk | 15 | 1 | 400 | eaten, rots |
| straw | Grain | 10 | 1 | 600 | made, manure |
| flax | Cloth | 5 | 1 | | made |
| cotton | Cloth | 5 | 1 | | made |
| fibre | Cloth | 2 | 1 | | made |
| wool | Cloth | 3 | 1 | | made |
| stuffing | Furniture | 1 | 1 | | made, rots |
| hops | Drink | 1 | 1 | 300 | made |
| sugar beet | Grain | 1 | 100 | 90 | made, eaten |
| hide | Cloth | 25 | 1 | 5 | made, rots |
| pelt | Cloth | 1 | 1 | 5 | made, rots |
| fat | Meat and milk | 1 | 1 | 60 | made, eaten |
| bone | Meat and milk | 2 | 1 | | made, rots |
| horn | Meat and milk | 1 | 1 | | made, rots |
| gut | Meat and milk | 0.5 | 1 | 3 | made, rots |
| feathers | Cloth | 0.1 | 1 | | made, rots |
| beeswax | Shops | 0.5 | 1 | | made |
| manure | Grain | 10 | 1 | | made, rots |
| carcass | Meat and milk | 80 | 1 | 3 | made, eaten, rots |

From 100 kg of a slaughtered animal come about 40 kg of meat, 15 kg of bone, 8 kg of hide and 8 kg of fat. The rest goes to dogs, pigs and the soil.

### Worked materials
| item | sold as | kg | from year | keeps | ends as |
|---|---|---|---|---|---|
| charcoal | Coal | 5 | 1 | | burnt, made |
| boards | Timber | 8 | 1 | | made, burnt, rots |
| iron | Tools | 5 | 1 | | made |
| steel | Tools | 5 | 90 | | made |
| copper | Tools | 5 | 6 | | made |
| lead | Tools | 5 | 6 | | made |
| nails | Tools | 0.5 | 1 | | made, scrap metal |
| wire | Tools | 1 | 60 | | made, scrap metal |
| sheet metal | Tools | 4 | 95 | | made, scrap metal |
| machine parts | Machines | 5 | 92 | | made, scrap metal |
| electric parts | Machines | 0.3 | 192 | | made, rubbish |
| lime | Stone | 10 | 1 | | made |
| brick | Building | 3 | 1 | | made, rubble |
| roof tile | Building | 2 | 1 | | made, rubble |
| cement | Building | 25 | 130 | 200 | made, rubble |
| window glass | Building | 5 | 30 | | made, broken glass |
| leather | Cloth | 2 | 1 | | made, rots |
| yarn | Cloth | 0.5 | 1 | | made, rags |
| cloth | Cloth | 1 | 1 | | made, rags |
| rope | Tools | 2 | 1 | | made, rots |
| glue | Tools | 0.5 | 1 | 200 | made |
| paper | Shops | 1 | 40 | | made, burnt, rots |
| paint | Building | 2 | 40 | 700 | made |
| chemicals | Medicine | 2 | 110 | | made |
| plastic | Machines | 1 | 225 | | made, rubbish |
| rubber | Machines | 1 | 160 | | made, rubbish |
| powder | Tools | 0.5 | 70 | | made |
| fuel | Shops | 10 | 195 | 400 | burnt |

### What is left over
| item | sold as | kg | from year | keeps | ends as |
|---|---|---|---|---|---|
| ash | Shops | 1 | 1 | | made, rots |
| rags | Shops | 0.3 | 1 | | made, burnt, rots |
| scrap metal | Shops | 2 | 1 | | made |
| broken glass | Shops | 0.5 | 1 | | made, buried |
| old wood | Shops | 5 | 1 | | burnt, made, rots |
| rubble | Shops | 20 | 1 | | made, buried |
| rubbish | Shops | 1 | 1 | | eaten, buried |

### Food
| item | sold as | kg | from year | keeps | kcal a kg | ends as |
|---|---|---|---|---|---|---|
| wheat | Grain | 1 | 1 | 900 | 3300 | made, eaten |
| barley | Grain | 1 | 1 | 900 | 3300 | made, eaten |
| oats | Grain | 1 | 1 | 900 | 3700 | eaten |
| maize | Grain | 1 | 1 | 700 | 3600 | eaten, made |
| beans | Grain | 1 | 1 | 900 | 3400 | eaten, made |
| potatoes | Grain | 1 | 1 | 200 | 770 | eaten, made |
| cabbage | Grain | 1 | 1 | 90 | 250 | eaten |
| onions | Grain | 0.1 | 1 | 180 | 400 | eaten |
| carrots | Grain | 0.1 | 1 | 120 | 400 | eaten |
| turnips | Grain | 1 | 1 | 120 | 280 | eaten |
| apples | Grain | 0.15 | 1 | 120 | 520 | eaten, made |
| grapes | Drink | 0.3 | 1 | 10 | 680 | made, eaten |
| olives | Grain | 0.3 | 1 | 15 | 1450 | made, eaten |
| wild fruit | Grain | 0.3 | 1 | 7 | 600 | eaten, made |
| berries | Grain | 0.3 | 1 | 4 | 500 | eaten, made |
| nuts | Grain | 0.3 | 1 | 300 | 6200 | eaten |
| mushrooms | Grain | 0.3 | 1 | 4 | 250 | eaten |
| honey | Shops | 0.5 | 1 | 9999 | 3000 | eaten, made |
| meat | Meat and milk | 1 | 1 | 4 | 2200 | eaten, made, rots |
| game | Meat and milk | 1 | 1 | 4 | 1500 | eaten, made, rots |
| poultry | Meat and milk | 1 | 1 | 3 | 1700 | eaten, rots |
| fish | Fish | 1 | 1 | 2 | 1200 | eaten, made, rots |
| shellfish | Fish | 0.5 | 1 | 1 | 800 | eaten, rots |
| eggs | Meat and milk | 0.06 | 1 | 25 | 1450 | eaten, made, rots |
| milk | Meat and milk | 1 | 1 | 3 | 640 | eaten, made |
| butter | Meat and milk | 0.25 | 1 | 30 | 7200 | eaten |
| cheese | Meat and milk | 1 | 1 | 150 | 3800 | eaten |
| flour | Bread | 1 | 1 | 250 | 3500 | made, eaten |
| bread | Bread | 1 | 1 | 5 | 2500 | eaten, rots |
| sausages | Meat and milk | 0.5 | 1 | 20 | 3000 | eaten |
| smoked meat | Meat and milk | 1 | 1 | 120 | 2800 | eaten |
| salted fish | Fish | 1 | 1 | 200 | 1700 | eaten |
| jam | Shops | 0.5 | 1 | 500 | 2500 | eaten |
| sugar | Shops | 1 | 100 | 9999 | 4000 | eaten, made |
| cooking oil | Shops | 1 | 1 | 400 | 8800 | eaten, made |
| cooked meal | Inns | 0.6 | 1 | 2 | 1300 | eaten |
| beer | Drink | 1 | 2 | 120 | 430 | eaten |
| wine | Drink | 1 | 2 | 2000 | 800 | eaten, made |
| spirits | Drink | 0.7 | 20 | 9999 | 2300 | eaten, made |
| tin of beans | Shops | 0.45 | 140 | 2500 | 900 | eaten, scrap metal |
| tin of meat | Shops | 0.4 | 140 | 2500 | 2000 | eaten, scrap metal |
| tin of fish | Shops | 0.2 | 140 | 2000 | 1800 | eaten, scrap metal |
| tin of fruit | Shops | 0.5 | 140 | 1500 | 700 | eaten, scrap metal |
| water bottle | Shops | 0.8 | 225 | 700 | 0 | eaten, rubbish |
| animal feed | Grain | 20 | 130 | 200 | 3000 | eaten |
| pet food | Shops | 0.4 | 215 | 900 | 1000 | eaten, scrap metal |

### Tools
Made by: a trade of today, `home`, or one of the new trades further down.

| item | sold as | kg | from year | lasts | made from | made by | ends as |
|---|---|---|---|---|---|---|---|
| knife | Tools | 0.2 | 1 | 15 | iron, boards | Smithy | scrap metal |
| hand axe | Tools | 1.3 | 1 | 20 | iron, boards | Smithy | scrap metal, old wood |
| felling axe | Tools | 2.5 | 1 | 15 | iron, boards | Smithy | scrap metal, old wood |
| saw | Tools | 1.5 | 1 | 12 | iron, boards | Smithy | scrap metal, old wood |
| hammer | Tools | 0.9 | 1 | 30 | iron, boards | Smithy | scrap metal, old wood |
| pickaxe | Tools | 3 | 1 | 10 | iron, boards | Smithy | scrap metal, old wood |
| shovel | Tools | 2 | 1 | 10 | iron, boards | Smithy | scrap metal, old wood |
| hoe | Tools | 1.5 | 1 | 10 | iron, boards | Smithy | scrap metal, old wood |
| scythe | Tools | 2.5 | 1 | 12 | iron, boards | Smithy | scrap metal, old wood |
| pitchfork | Tools | 1.8 | 1 | 12 | iron, boards | Smithy | scrap metal, old wood |
| plough | Tools | 60 | 1 | 20 | iron, boards | Smithy | scrap metal, old wood |
| crowbar | Tools | 2.4 | 20 | 50 | iron | Smithy | scrap metal |
| wrench | Tools | 0.8 | 92 | 40 | steel | Smithy | scrap metal |
| screwdriver | Tools | 0.2 | 92 | 25 | steel, boards | Smithy | scrap metal |
| toolbox | Tools | 7 | 120 | 40 | sheet metal, hammer, wrench, screwdriver, nails | Smithy | scrap metal |
| needle and thread | Tools | 0.05 | 1 | 5 | iron, yarn | Smithy | scrap metal |
| fishing rod | Tools | 0.6 | 1 | 8 | branches, yarn, iron | home | old wood |
| fishing net | Tools | 12 | 1 | 4 | rope, boards | Fishing boats | rots |
| snare | Tools | 0.1 | 1 | 2 | rope | home | rots |
| chainsaw | Tools | 6 | 225 | 10 | machine parts, plastic, steel | Engine works | scrap metal, rubbish |
| torch | Tools | 0.35 | 205 | 8 | electric parts, sheet metal, battery | Engine works | scrap metal, rubbish |
| lantern | Tools | 1.5 | 30 | 25 | iron, window glass | Smithy | scrap metal, broken glass |
| generator | Machines | 42 | 200 | 20 | machine parts, copper, electric parts | Engine works | scrap metal |
| sewing machine | Machines | 15 | 150 | 60 | machine parts, boards | Engine works | scrap metal, old wood |

### Weapons
Reach in metres. Heard: how far away somebody, or something, hears it.

| item | sold as | kg | from year | lasts | made from | made by | ends as | reach | heard | needs |
|---|---|---|---|---|---|---|---|---|---|---|
| club | Tools | 1.2 | 1 | 5 | branches | home | burnt, old wood | 0.8 | 10 | |
| sharpened stick | Tools | 0.8 | 1 | 1 | branches | home | burnt, old wood | 1.5 | 5 | |
| spear | Tools | 1.8 | 1 | 10 | iron, boards | Smithy | scrap metal, old wood | 2 | 10 | |
| hunting knife | Tools | 0.3 | 1 | 20 | iron, horn, leather | Smithy | scrap metal | 0.5 | 5 | |
| machete | Tools | 0.6 | 60 | 15 | iron, boards | Smithy | scrap metal | 0.8 | 8 | |
| sword | Tools | 1.2 | 1 | 60 | iron, leather | Smithy | scrap metal | 1 | 15 | |
| baseball bat | Tools | 1 | 180 | 15 | boards | Joinery | burnt, old wood | 0.9 | 12 | |
| nailed bat | Tools | 1.1 | 180 | 2 | baseball bat, nails | home | burnt, old wood | 0.9 | 12 | |
| bow | Tools | 1 | 1 | 10 | boards, gut | Gunsmith | burnt, old wood | 60 | 15 | arrow |
| crossbow | Tools | 3 | 20 | 20 | boards, iron, rope | Gunsmith | scrap metal, old wood | 60 | 25 | bolt |
| musket | Tools | 4.5 | 70 | 50 | iron, boards | Gunsmith | scrap metal, old wood | 80 | 1500 | powder and ball |
| shotgun | Tools | 3.3 | 130 | 60 | steel, boards, machine parts | Gunsmith | scrap metal, old wood | 40 | 1500 | shotgun shell |
| hunting rifle | Tools | 3.6 | 150 | 60 | steel, boards, machine parts | Gunsmith | scrap metal, old wood | 300 | 2500 | rifle round |
| pistol | Tools | 1 | 170 | 50 | steel, machine parts | Gunsmith | scrap metal | 40 | 1000 | pistol round |
| arrow | Tools | 0.04 | 1 | 2 | branches, feathers, iron | Gunsmith | spent, old wood | | | |
| bolt | Tools | 0.06 | 20 | 3 | branches, iron | Gunsmith | spent, old wood | | | |
| powder and ball | Tools | 0.04 | 70 | 20 | powder, lead | Gunsmith | spent | | | |
| shotgun shell | Tools | 0.04 | 130 | 30 | powder, lead, paper, copper | Gunsmith | spent | | | |
| rifle round | Tools | 0.02 | 150 | 40 | powder, lead, copper | Gunsmith | spent | | | |
| pistol round | Tools | 0.01 | 170 | 40 | powder, lead, copper | Gunsmith | spent | | | |

Hand axe, felling axe, hammer, pickaxe, shovel, pitchfork, scythe, crowbar and wrench can be used as weapons too.

### Clothes and bags
| item | sold as | kg | from year | lasts | made from | made by | ends as | warmth 0-10 | stops bites 0-10 |
|---|---|---|---|---|---|---|---|---|---|
| shirt | Cloth | 0.2 | 1 | 3 | cloth | Weavers | rags | 1 | 0 |
| trousers | Cloth | 0.6 | 1 | 4 | cloth | Weavers | rags | 2 | 1 |
| dress | Cloth | 0.5 | 1 | 4 | cloth | Weavers | rags | 1 | 0 |
| socks | Cloth | 0.08 | 1 | 1 | yarn | home | rags | 1 | 0 |
| underwear | Cloth | 0.1 | 1 | 2 | cloth | Weavers | rags | 1 | 0 |
| pullover | Cloth | 0.6 | 1 | 6 | yarn | home | rags | 4 | 1 |
| coat | Cloth | 1.8 | 1 | 10 | cloth, stuffing | Weavers | rags | 7 | 3 |
| fur coat | Cloth | 3 | 1 | 15 | pelt, cloth | Weavers | rots | 9 | 5 |
| leather jacket | Cloth | 2 | 100 | 20 | leather, cloth | Weavers | rots | 5 | 7 |
| raincoat | Cloth | 0.8 | 165 | 8 | cloth, rubber | Weavers | rubbish | 2 | 2 |
| work clothes | Cloth | 1.2 | 1 | 3 | cloth | Weavers | rags | 3 | 3 |
| uniform | Cloth | 1.5 | 90 | 5 | cloth | Weavers | rags | 3 | 3 |
| hat | Cloth | 0.15 | 1 | 6 | wool | Weavers | rags | 2 | 1 |
| gloves | Cloth | 0.1 | 1 | 4 | leather | Tannery | rots | 2 | 3 |
| shoes | Cloth | 0.8 | 1 | 2 | leather, nails | Tannery | rots, rubbish | 2 | 2 |
| boots | Cloth | 1.6 | 1 | 4 | leather, nails | Tannery | rots, rubbish | 4 | 5 |
| sling | Cloth | 0.5 | 1 | 8 | cloth | Weavers | rags | | |
| backpack | Cloth | 1.2 | 60 | 10 | cloth, leather | Weavers | rags | | |
| duffle | Cloth | 1 | 120 | 10 | cloth, leather | Weavers | rags | | |

### In the house
| item | sold as | kg | from year | lasts | made from | made by | ends as |
|---|---|---|---|---|---|---|---|
| chair | Furniture | 5 | 1 | 25 | boards, glue | Joinery | old wood |
| table | Furniture | 25 | 1 | 40 | boards, glue | Joinery | old wood |
| bed | Furniture | 45 | 1 | 30 | boards, cloth, straw | Joinery | old wood, rags |
| cupboard | Furniture | 50 | 1 | 50 | boards, nails | Joinery | old wood |
| crate | Furniture | 14 | 1 | 10 | boards, nails | Joinery | old wood |
| barrel | Furniture | 20 | 1 | 20 | boards, iron | Joinery | old wood, scrap metal |
| basket | Furniture | 0.8 | 1 | 5 | wicker | home | rots, burnt |
| cane chair | Furniture | 3 | 1 | 12 | cane | Joinery | old wood |
| stove | Tools | 90 | 60 | 50 | iron, brick | Smithy | scrap metal, rubble |
| cooking pot | Tools | 2 | 1 | 30 | iron | Smithy | scrap metal |
| plate and cup | Shops | 0.6 | 1 | 10 | clay | Brickyard | rubble |
| jar | Shops | 0.4 | 30 | 20 | window glass, cork | Glassworks | broken glass |
| glass bottle | Shops | 0.4 | 30 | 10 | window glass, cork | Glassworks | broken glass |
| candle | Shops | 0.1 | 1 | 1 | beeswax | home | spent |
| tallow candle | Shops | 0.1 | 1 | 1 | fat | home | spent |
| soap | Shops | 0.2 | 1 | 1 | fat, ash | home | spent |
| matches | Shops | 0.02 | 110 | 10 | boards, chemicals | Chemical works | spent |
| blanket | Cloth | 1.8 | 1 | 15 | wool | Weavers | rags |
| pillow | Cloth | 0.8 | 1 | 10 | feathers, cloth | Weavers | rags |
| sack | Cloth | 0.4 | 1 | 4 | fibre | Weavers | rags |
| mat | Furniture | 2 | 1 | 4 | reeds | home | rots |
| comb | Shops | 0.05 | 1 | 10 | bone | home | rubbish |
| book | Shops | 0.5 | 40 | 80 | paper, glue, cloth | Paper mill | burnt, rots |
| newspaper | Shops | 0.2 | 90 | 1 | paper | Paper mill | burnt, rots, rags |
| toy | Shops | 0.3 | 1 | 8 | boards | Joinery | old wood |
| photograph | Shops | 0.01 | 140 | 100 | paper, chemicals | Chemical works | burnt, rots |
| ring | Shops | 0.01 | 6 | 999 | copper | Smithy | scrap metal |
| clock | Machines | 2 | 70 | 80 | iron, boards | Smithy | scrap metal, old wood |
| light bulb | Machines | 0.05 | 192 | 2 | window glass, wire | Glassworks | broken glass |
| battery | Machines | 0.1 | 195 | 2 | lead, chemicals | Chemical works | rubbish |
| radio | Machines | 4 | 205 | 20 | electric parts, boards | Engine works | scrap metal, rubbish |
| television | Machines | 25 | 235 | 12 | electric parts, window glass, plastic | Engine works | rubbish |
| telephone | Machines | 1 | 200 | 15 | electric parts, boards | Engine works | rubbish |
| fridge | Machines | 60 | 212 | 18 | sheet metal, machine parts, electric parts | Engine works | scrap metal, rubbish |
| washing machine | Machines | 65 | 220 | 14 | sheet metal, machine parts, electric parts | Engine works | scrap metal, rubbish |

### On the road and on the water
| item | sold as | kg | from year | lasts | made from | made by | ends as | needs |
|---|---|---|---|---|---|---|---|---|
| handcart | Tools | 30 | 1 | 12 | boards, iron | Joinery | old wood, scrap metal | |
| wagon | Tools | 400 | 1 | 20 | boards, iron, leather | Joinery | old wood, scrap metal | |
| saddle | Cloth | 10 | 1 | 25 | leather, stuffing, iron | Tannery | rots, scrap metal | |
| rowing boat | Tools | 120 | 1 | 20 | boards, resin, nails | Joinery | old wood | |
| sailing boat | Tools | 4000 | 1 | 40 | boards, resin, rope, cloth, iron | Joinery | old wood, scrap metal | |
| motor boat | Machines | 5000 | 200 | 35 | sheet metal, machine parts, paint | Engine works | scrap metal | fuel |
| bicycle | Machines | 15 | 170 | 20 | steel, rubber, machine parts | Engine works | scrap metal | |
| car | Machines | 1200 | 198 | 15 | sheet metal, machine parts, rubber, window glass, battery | Engine works | scrap metal, broken glass, rubbish | fuel |
| truck | Machines | 7000 | 205 | 18 | sheet metal, machine parts, rubber, window glass, battery | Engine works | scrap metal, broken glass, rubbish | fuel |
| tractor | Machines | 3500 | 203 | 30 | steel, machine parts, rubber, battery | Engine works | scrap metal, rubbish | fuel |

### Medicine
| item | sold as | kg | from year | lasts | made from | made by | ends as | against |
|---|---|---|---|---|---|---|---|---|
| bandage | Medicine | 0.05 | 1 | 20 | cloth | home | rags | bleeding |
| herbal remedy | Medicine | 0.2 | 20 | 1 | herbs, spirits | Healer's house | spent | light fever, pain |
| herbal tea | Medicine | 0.1 | 1 | 1 | herbs | home | spent | colds |
| splint | Medicine | 0.5 | 1 | 5 | boards, cloth | Healer's house | old wood | broken bones |
| painkillers | Medicine | 0.05 | 170 | 4 | chemicals | Apothecary | spent | pain, fever |
| disinfectant | Medicine | 0.3 | 120 | 5 | spirits, chemicals | Apothecary | spent | dirty wounds |
| antibiotics | Medicine | 0.05 | 215 | 3 | chemicals, sugar | Apothecary | spent | infections from bacteria |
| vaccine | Medicine | 0.02 | 180 | 1 | eggs, chemicals | Apothecary | spent | the sickness it is made for |
| doctor's bag | Medicine | 4 | 90 | 25 | leather, steel, bandage | Apothecary | rots, scrap metal | surgery |

## How materials and food are made
Takes: what is used up. Where nothing stands, it comes from the land or a living thing.

| what happens | done by | from year | takes | gives |
|---|---|---|---|---|
| dead wood is gathered | home | 1 | | branches |
| stones are gathered | Builders | 1 | | stone |
| stone is broken | Quarry | 4 | | stone |
| clay and sand are dug | Brickyard | 1 | | clay, sand |
| ore is gathered near the surface | Smithy | 1 | | iron ore |
| ore is mined | Mine | 6 | | iron ore, copper ore, lead ore |
| minerals are mined | Mine | 40 | | minerals |
| coal is mined | Coal pit | 62 | | coal |
| salt is won from the sea | Salt works | 1 | | salt |
| water from wells and rivers | home | 1 | | water |
| game is hunted | Hunter | 1 | | game, pelt, hide, bone, horn, gut |
| birds are hunted | Hunter | 1 | | poultry, feathers |
| fish are caught | Fishing boats | 1 | | fish, shellfish |
| animals die on their own | land | 1 | | carcass |
| animals are slaughtered | Butcher | 1 | | meat, hide, fat, bone, horn, gut |
| chickens and geese are slaughtered | home | 1 | | poultry, feathers |
| cows, goats and sheep are milked | Herds | 1 | | milk |
| sheep are shorn | Herds | 1 | | wool |
| eggs are gathered | Herds | 1 | | eggs |
| the stable is mucked out | Herds | 1 | straw | manure |
| hives are emptied | Beekeeper | 1 | | honey, beeswax |
| wood is burnt to charcoal | Woodcutters | 1 | log | charcoal, ash |
| logs are sawn | Woodcutters | 1 | log | boards, branches |
| fires at home | home | 1 | branches | ash |
| iron is smelted | Smithy | 1 | iron ore, charcoal | iron |
| scrap is melted | Smithy | 1 | scrap metal, charcoal | iron |
| steel is made | Smithy | 90 | iron ore, coal | steel |
| steel from scrap | Smithy | 90 | scrap metal, coal | steel |
| copper is smelted | Smithy | 6 | copper ore, charcoal | copper |
| lead is smelted | Smithy | 6 | lead ore, charcoal | lead |
| nails are forged | Smithy | 1 | iron | nails |
| wire is drawn | Smithy | 60 | copper | wire |
| metal is rolled | Smithy | 95 | steel | sheet metal |
| parts are turned | Engine works | 92 | steel | machine parts |
| electric parts are made | Engine works | 192 | copper, wire | electric parts |
| lime is burnt | Brickyard | 1 | stone, log | lime |
| bricks and tiles are burnt | Brickyard | 1 | clay, log | brick, roof tile |
| cement is burnt | Brickyard | 130 | stone, clay, coal | cement |
| rubble is crushed | Brickyard | 130 | rubble | sand |
| glass is blown | Glassworks | 30 | sand, ash, lime, charcoal | window glass |
| broken glass is melted | Glassworks | 30 | broken glass, charcoal | window glass |
| hides are tanned | Tannery | 1 | hide, bark, salt | leather |
| wool is spun | Weavers | 1 | wool | yarn |
| flax is spun | Weavers | 1 | flax | yarn |
| cotton is spun | Weavers | 1 | cotton | yarn |
| cloth is woven | Weavers | 1 | yarn | cloth |
| rope is twisted | Weavers | 1 | fibre | rope |
| rope from flax | Weavers | 1 | flax | rope |
| glue is boiled | Tannery | 1 | hide, bone | glue |
| rags become paper | Paper mill | 40 | rags, water | paper |
| wood becomes paper | Paper mill | 150 | log, chemicals, water | paper |
| paint is mixed | Builders | 40 | cooking oil, minerals | paint |
| chemicals from coal | Chemical works | 110 | coal, minerals, salt | chemicals |
| plastic from coal | Chemical works | 225 | coal, chemicals | plastic |
| rubber from coal | Chemical works | 160 | coal, chemicals | rubber |
| fuel from coal | Chemical works | 195 | coal, water | fuel |
| powder is mixed | Gunsmith | 70 | charcoal, minerals | powder |
| grain is milled | Mill and bakery | 1 | wheat | flour |
| maize is milled | Mill and bakery | 1 | maize | flour |
| bread is baked | Mill and bakery | 1 | flour, water, salt | bread |
| butter is churned | Dairy | 1 | milk | butter |
| cheese is made | Dairy | 1 | milk, salt | cheese |
| sausages are made | Butcher | 1 | meat, fat, gut, salt | sausages |
| meat is smoked | Butcher | 1 | meat, salt, branches | smoked meat |
| game is smoked | Hunter | 1 | game, salt, branches | smoked meat |
| fish is salted | Fishing boats | 1 | fish, salt | salted fish |
| jam is cooked | home | 1 | berries, honey | jam |
| jam with sugar | home | 100 | wild fruit, sugar | jam |
| sugar is boiled | Mill and bakery | 100 | sugar beet | sugar |
| oil is pressed | Mill and bakery | 1 | olives | cooking oil |
| oil from flax seed | Mill and bakery | 1 | flax | cooking oil |
| a meal is cooked | home | 1 | potatoes, beans, meat, water, salt | cooked meal |
| beer is brewed | Brewery | 2 | barley, hops, water | beer |
| wine is made | Brewery | 2 | grapes | wine |
| cider is made | Brewery | 2 | apples | wine |
| spirits are distilled | Brewery | 20 | wine | spirits |
| spirits from potatoes | Brewery | 20 | potatoes | spirits |
| tins are filled | Cannery | 140 | beans, meat, fish, wild fruit, sheet metal, salt | tin of beans, tin of meat, tin of fish, tin of fruit |
| bottles are filled | Cannery | 225 | water, plastic | water bottle |
| animal feed is mixed | Mill and bakery | 130 | maize, beans, bone | animal feed |
| pet food is filled | Cannery | 215 | meat, carcass, sheet metal | pet food |
| a log house is built | Builders | 1 | log, clay, stone, reeds | |
| a stone house is built | Builders | 4 | stone, boards, nails, lime, sand, roof tile | |
| a brick house is built | Builders | 1 | brick, lime, sand, boards, roof tile, window glass | |
| a modern house is built | Builders | 130 | brick, cement, sand, boards, roof tile, window glass, wire, paint | |
| a house is torn down | Builders | 1 | | rubble, old wood |
| ash goes on the field | Farm | 1 | ash | |
| manure goes on the field | Farm | 1 | manure | |
| old wood is burnt | home | 1 | old wood | ash |
| worn out things are collected | Scrapyard | 1 | | scrap metal, rags, broken glass |

## New trades this needs
Beside the 25 we have:

| trade | from year | why |
|---|---|---|
| Hunter | 1 | game, pelts; keeps deer and boar off the crops; can hunt a kind until it is gone |
| Butcher | 1 | from animal to meat, hides, fat |
| Dairy | 1 | butter, cheese |
| Tannery | 1 | leather, shoes, saddles |
| Beekeeper | 1 | honey, wax, better harvests around |
| Salt works | 1 | on the shore; without salt nothing keeps over the winter |
| Brickyard | 1 | bricks, tiles, pots |
| Glassworks | 30 | windows, jars, bottles |
| Paper mill | 40 | paper, books, newspapers |
| Gunsmith | 1 | bows first, guns later |
| Chemical works | 110 | from coal: plastic, rubber, fuel, medicine |
| Cannery | 140 | tins: what a survivor lives on |
| Scrapyard | 1 | collects what is worn out; a good place to search later |
| Vet | 60 | sick animals, breeding |

The settlers of year 1 bring by ship: knife, hand axe, felling axe, saw, hammer, shovel, hoe, scythe, plough, cooking pot, needle and thread, clothes, blankets, seed of all crops of their climate, cattle, sheep, goat, pig, horse, chicken, goose, dog, cat, honeybees.

## What keeps it in balance
- **Animals**: more food, more young. Too many eat their land bare, starve and fall sick. Meat eaters follow the number of what they hunt. With no fixed lowest number, a kind that finds no partner within reach is on its way out.
- **Coming back**: only by walking or flying in from elsewhere, or because people bring them. If it is gone everywhere, it is gone.
- **People**: what is scarce gets dear, so somebody starts making it, or people do without it. This works today for the 24 wares and would go on working for every single item.
- **Enough land**: 50,000 people need the energy of about 12,000 tons of grain a year. With the harvests of year 1 that is some 120 km2 of fields, 150 with the seed kept back; our worlds have 5,900 km2 and more that are flat and mild enough.
- **Books that add up**: at the end of every year, for every item: what was there + what was made = what was used + what spoilt + what is there. If that does not add up, there is a fault in the code.

## How fast it runs (measured on 2026-12-20)
A test program apart from the game (`out/merge/lifespeed` in treeworld-world) on the land, homes and businesses of world 108079: animals one by one with
the kinds of this list, the land in patches of 256 m with 24 counted kinds, 50,930 people with the buckets of 23,200 buildings. Its rules are much simpler than the real ones will be.
All 16 threads of the processor, a whole year each time, run twice. The 300 years are worked out from that, not run through in one go.

| animals one by one | 300 years take |
|---|---|
| 50,000 | 9 min |
| 100,000 | 13 min |
| 250,000 | 25 min |
| 500,000 | 43 min |
| 1,000,000 | 77 min |
| 2,000,000 | 154 min |

- In this, an animal does something about five times a day, when it has something to do. Every animal every half hour costs three to four times as much (140,000 animals: 50 min instead of 15).
- The land once a week instead of every day: 2.7 instead of 14 minutes.
- People with their buckets: 5 minutes if all 50,930 lived for all 300 years. On average only 17,300 are alive, so 1.6 minutes.
- Memory: 200 MB for the land, about 45 MB for 150,000 animals.
- The result is exactly the same with 1, 3, 8 or 16 threads, so a seed always gives the same world.
- The land is cut into squares of 4 km, which take turns so that two that touch never run at once. Within a square everything happens in the right order to the half hour. An animal that walks into a square that has already had its turn that day waits there until the next day.
- Without a limit on what the land can feed, 20,000 animals became more than a million in ten years. With the limit, 100,000 settle at about 150,000. In the test wolves, lions and dogs died out, because its hunting is crude: the real rules have to keep predators and prey in balance.
- Real rules will do more per action. To be safe, plan with twice these times.

## Still to decide
1. Can animals catch the outbreak, or only people? Only people (decided 2026-12-21).
2. Fuel, plastic and rubber come from coal here, because the world has coal but no oil. Adding oil would mean changing how the land is made.
3. What can a player take home from each animal and plant, and what skill does it need?
