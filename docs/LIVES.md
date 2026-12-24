# Lives: what people do, what it does to them, and what it leaves behind

A plan and a list to agree on (2026-12-22). It belongs to `PEOPLE_PLAN.md` (step 3b and on). Add to the lists freely: a new line with a name and one
sentence is enough, the rest gets filled in.

The aim, in the user's words: a man ends up owning a construction company. His own workers build the houses, they are sold or let, he gets rich, buys a nice home, marries, gets a dog.
The dog is rabid and kills his wife. He fears dogs from then on, and his grief ruins the company. Not because it is scripted, but because the simulation is that deep.

## Decided
- **It goes on while the game is played** (2026-12-22). Before, history stopped on the first day.
- **No story is written anywhere.** There are only causes that hold for everybody. A rule that names a story ("if the wife dies by a dog, then ...") is a fault.
- **Every kind of work**, not only builders.
- From before, and still so: animals cannot catch the outbreak; a new world may take up to 30 minutes; nobody under eighteen has a body in the game.

- **Every title of the game gets its own depth** (2026-12-22), one plan, one card and one pull request each: `JOBS.md` says how, `jobs/roster.json` lists the 118 jobs behind the 144 titles
  (a thatcher and a roofer are one job in two times). **All 118 are in since 0.12.5** (2026-12-23). The first 14 were read again by a reviewer who saw all the others; the rest were tried together and
  not read again side by side.

Everything else below is proposed. Of the twelve rules, built since 2026-12-22 (`worldsim/src/people/lives.rs`): memory, feelings, fear that spreads to the kind, because, skill, jobs to do,
danger, ties (as far as work goes), money for work done and losses a business can go broke on. Births, weddings, deaths, new houses and illness start work by themselves, and one hard
winter, storm or failed harvest hits a whole region in every job at once. Since 2026-12-23 it goes on while the game is played, and houses belong to somebody (below, *Whose house it is*).
Not yet: owning anything else, word that gets round, and animals with people.

## Where we stand (measured on 2026-12-22, seed 4711, made without the library's own trees)
| what | today |
|---|---|
| People, families, businesses, who works where | real: 107,743 lives, 51,487 alive, 7,728 businesses, everybody with a name |
| Kinds of work | 25. There are 144 job titles, but a title is drawn from the number of the person: an electrician and a crane operator do the same |
| Who gets something from the work | hardly anybody: it goes to the place as a whole. Only care reaches people (more of it, fewer of the sick die). No fire is put out by a fire fighter, no school teaches anybody anything |
| Training | none: of 2,808 people who came to lead a doctor's practice, 1,285 had never worked in care before |
| Houses | 58,152 homes appeared, free, on the day somebody needed one. No builder, owner or price. Their size comes from their number |
| Money | is earned and hardly ever spent: 39 % of all grown-ups count as "rich" |
| What happens to somebody | does not change them. Character is fixed at birth |
| Why something happened | is not written down |

**The first try** (a throwaway copy): one rule was added, "losing somebody close hurts, it fades, and meanwhile one leads worse". Before, losing a partner made no difference to a business
(0.28 % go broke in a year, 0.30 % otherwise). With it, 0.69 % against 0.31 %. Nothing in the rule knows about businesses failing. So this way works, and it is cheap.

## The idea: few rules, many cards
Writing code for each profession does not end. So there are two parts:
1. **Twelve rules that everybody shares** (below). They are code, and each is written once.
2. **A card for each profession**: a line in a table, no code. The tables of this file are the one place where they are changed, and a script turns them into Rust, as `gen_kinds.py`
   does for the animals. A new profession is a new line.

Stories come from the rules meeting each other. The same rule that makes the builder fear dogs makes a mother fear the river and a miner fear the dark.

## The twelve rules
| | rule | what is written down | what it changes |
|---|---|---|---|
| 1 | **Memory.** What happens to somebody stays with them, the stronger the closer it was. It fades, at a speed of their own | up to 8 each: what, who or what kind of thing, how strong, when | everything below |
| 2 | **Feelings.** Grief, joy, fear, anger, pride, shame, weariness. They come from memories and from how life is (money, sleep, company) | seven small numbers | how well one works, leads, sleeps, stays healthy; whether one marries, moves, drinks, quarrels |
| 3 | **Fear and liking spread to the kind.** What hurt you, you avoid, and what is like it | the kind in the memory: dog, river, mine, fire, doctor, a family, a town | which work, way, house, animal and person one takes |
| 4 | **Because.** Everything that happens keeps what it came from | one number with each event | nothing. It lets the world tell why, and lets us find the stories |
| 5 | **Skill.** Learnt by doing, faster beside somebody better, slowly lost. Some work needs a school first | up to 4 each, 0 to 1 | how good and how fast the work is, who gets hired, who gets hurt |
| 6 | **Owning.** Houses, land, businesses, animals, vehicles and dear things belong to a person, a business, a bank or the town | an owner with each; what it is worth; how worn it is | rent, sale, inheritance, theft, pride |
| 7 | **Money moves.** What one pays, another gets. Wages, rent, prices, debts, dues | a purse each, debts with who owes whom | what one can buy; who goes under |
| 8 | **Jobs to do.** Somebody orders, somebody agrees on a price, a crew goes to a place, it takes days, and something stands there afterwards | who for, who by, where, how far along, how well made | the world itself: walls, fields, graves, mended roofs |
| 9 | **Danger.** Each kind of work can go wrong in its own way; tired, afraid, drunk or unskilled makes it likelier | in the card | wounds, deaths, guilt, blame |
| 10 | **Ties.** Friends and feuds are kept, and change with what people do to each other. They begin as the game works them out today | up to 12 each: who, how much, why | who helps, hires, lends, marries, lies, takes revenge |
| 11 | **Word gets round.** People know only what they saw or were told, and it can be wrong | up to 8 each: what, from whom, how sure | reputation, whom one trusts, panic; how soon a town understands the outbreak |
| 12 | **Animals have people.** Dogs, cats and horses get an owner, a name and a temper that comes from breeding and treatment. Rabies goes from fox to dog to person | with the animal | company, guarding, bites, grief |

## Whose house it is (built 2026-12-23, `worldsim/src/people/homes.rs`)
The first part of rules 6 and 7. In the numbers below one year's pay is 6,000 crowns; two seeds of 300 years, around year 300.
- **Every house is raised, built, bought, left to somebody or given by the parish**, and all of it is written down: 200,000 such days in a world. A house whose people die or move away stays standing,
  empty, until somebody takes it or it falls down after years of neglect
- **What it is worth** follows from its size, its wear and the place: where many come and few houses are free it gets dear, where people leave it is almost given away (0.14 to 1.05 of the usual price).
  A usual house is worth two years' pay
- **A building firm builds for money**: three quarters go to its till, the rest to the master and the hands. Whoever cannot pay raises a poorer house with their own hands
- **Rent** goes from the purse of who lives there to the purse of the owner. 38 of 100 homes are let, 61 belong to who lives in them. Who falls far behind is told to go by New Year; how long an
  owner waits depends on how warm they are. Around 7 households a year are put out: they are ashamed or furious, and the owner's name suffers
- **The owner pays for roof and walls**, or puts it off, and the tenants remember who did not come
- **Inheritance**: partner, children (whoever lives there first), parents, siblings, else the parish. That is how most who own ten houses came to them
- **Nothing is made from nothing**: what one pays another gets, checked every year of every run
- **The player** can talk to a landlord for somebody who is to be put out: half of the debt is forgotten and they stay
- Not yet: mortgages (the bank's card has loans, but no house stands for one), land without a house, businesses that are sold, theft
- **What one sees of it**: a board in front of every empty house, red for sale and blue to let; whoever has houses to let lives in a better one; what stands empty for years looks poor

## A card, filled in: the roofer
| field | |
|---|---|
| called | thatcher, from year 185 roofer |
| from, works at | year 1; Builders, or alone |
| skill | roofs; 3 years beside somebody who can |
| one job | a roof leaks or a house is new: 2 people, 3 to 9 days, takes roof tiles, boards, nails |
| paid | by the job, a hand by the day |
| leaves behind | a whole roof, for 30 years. Badly done: 8 years, and the owner remembers who did it |
| danger | a fall: rare, twice as often in rain or when tired; breaks a leg or kills |
| drawn to it | bold, hard-working |
| meets, and learns | whoever lives there: sees who has money, who is ill, who lives alone |
| in the game | a ladder at the eaves, on the roof by day, the cart in front |
| once the dead walk | closes roofs and boards windows; gets along over the roofs |

## The professions
*today*: **works**: a business of the kind is there, for the place as a whole. **title**: only the word is there. **planned**: a trade on the list of `LIVING_WORLD.md`. **new**: not there at all.

### Land and animals
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| farmer, ploughman, farm hand, farm worker, tractor driver | 1 | works | sows a field and brings it in; a full barn | drought, pests, debts on the land, an arm in the machine | the ones with food; worth guarding, worth robbing |
| herder, herdsman, stock farmer | 1 | works | raises a herd, sells at the autumn market | cattle plague, wolves, a bull | animals still give milk and draw the dead by noise |
| shepherd | 1 | title | weeks alone on the hills with dog and flock | lonely, a storm, a lost dog | far from everything: hears of it last |
| milker, dairy worker | 1 | title | milk every morning, butter and cheese | sick cows make sick towns | food that spoils in days |
| fruit grower, wine grower | 1 | new | an orchard planted for the children | late frost takes a year | fruit without anybody tending it |
| market gardener | 1 | new | vegetables for the town, every week | theft, hail | shows how to grow food behind a wall |
| beekeeper | 1 | planned | honey, wax, better harvests around | stung, hives stolen | sugar, candles |
| hunter | 1 | planned | game brought in, wolves kept off | shot by mistake, a boar | knows guns, tracks, quiet |
| trapper | 1 | new | pelts from fox and marten | the first to be bitten by a mad fox | traps work on the dead too |
| gamekeeper, ranger | 60 | new | keeps poachers and fires out of a wood | a fight in the dark with a neighbour | huts, maps, lookouts |
| dog breeder, dog trainer | 1 | new | a litter with the temper it was bred for | bred too fierce: bites in town ten years on | dogs that warn |
| horse breeder, groom, stable hand | 1 | title | a horse broken in, stables kept | a kick, a fall | travel without fuel |
| vet | 60 | planned | a calf turned, a sick herd stopped | bitten; has to put down what somebody loves | stitches people as well |
| dog catcher, knacker | 40 | new | strays and carcasses taken away | hated for it, bitten | catching poles, a yard with a fence |
| butcher | 1 | planned | an animal becomes meat, hide and fat | a cut that festers, bad meat | knives, a cold room, a strong stomach |
| tanner, saddler | 1 | planned | leather, harness, straps | poisoned water below the tannery | leather that teeth do not get through |
| herb gatherer | 1 | title | baskets of herbs for the apothecary | the wrong plant | medicine from the woods |
| woodcutter, master woodcutter, forester, forest worker, sawyer, saw operator | 1 | works | a stand felled, planks cut | a tree falls wrong | axes, timber for barricades |
| charcoal burner | 1 | title | a kiln watched for ten days | asleep beside it: fire or fumes | lives in the woods |

### Sea and river
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| fisher, skipper, deckhand | 1 | works | a day's catch | a storm: a boat and all on it | a boat is the safest home there is |
| net maker, fish packer | 1 | title | nets mended, fish salted | idle when the boats stay in | nets as traps |
| boatbuilder | 1 | new | a boat, months of work, known by its name | it sinks, and all know who built it | everybody wants one |
| sailor, captain | 1 | new | goods and letters between the harbours | wrecks, a sickness on board | carries it from coast to coast |
| ferryman | 1 | new | people over the river where there is no bridge | current, ice, too many on board | decides who crosses |
| lighthouse keeper | 40 | new | the light, every night | alone too long; the light is out one night | a tower with one door |
| docker, harbour master | 60 | new | a ship emptied, dues taken | crushed; smugglers pay him to look away | sees what comes ashore |
| salt maker | 1 | planned | pans of sea water boiled down to salt | burns; a wet summer without any | nothing keeps over the winter without it |
| diver, salvager | 150 | new | something brought up from a wreck | air runs out | sunken supplies |

### Out of the ground
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| quarry master, quarry manager, quarryman, quarry worker, stonecutter, digger driver | 4 | works | stone for one house or bridge; the pit grows | a slide, dust in the lungs | explosives, a digger |
| miner, mine captain, mine manager, ore washer, machine operator | 6 | works | a gallery driven further | cave-in, water; the town loses twenty men in a day | tunnels: a refuge or a grave |
| collier, pit captain, colliery manager, hauler, hoist operator | 62 | works | coal | gas, fire, black lung at fifty | lamps, helmets |
| prospector | 5 | new | finds ore, or walks for years and finds none | dies alone out there | knows the wild |
| well digger | 1 | new | a well that a street drinks from for a century | bad air; dug beside a cesspit it makes a street ill | clean water |
| blaster | 100 | new | rock opened | one mistake | very wanted |

### Making things
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| miller, miller's hand | 1 | works | grain ground, for a share | a spark in the dust | flour |
| baker, delivery driver | 1 | works | bread before dawn, a round of doors | up at four for thirty years; a price war | first shop to be emptied |
| brewer, brewer's hand, brewery worker, bottler | 2 | works | a brew | drinks too much of it | clean drink, spirits for wounds |
| cooper | 1 | title | barrels for brewer, fisher and salter | nobody wants barrels after year 220 | stores water |
| weaver, spinner, loom operator, cutter, mill owner | 1 | works | cloth | the mill takes the work of a whole street; a strike | cloth for bandages |
| tailor, seamstress | 1 | title | a coat that fits one person, worn for ten years | blind at sixty | thick clothes |
| shoemaker | 1 | planned | shoes, and the same ones mended | poor, but knows everybody | feet decide who gets away |
| smith, smith's mate, striker, works owner, founder, metalworker, furnace hand | 1 | works | an axe, a gate, a plough mended | burns, a hammer on the hand | blades, bars, spikes |
| locksmith | 60 | new | locks for a house or a safe | the apprentice who turned burglar | opens anything |
| gunsmith | 1 | planned | a bow, later a rifle, with its maker's mark | it comes out whose gun it was | most wanted of all |
| watchmaker, jeweller | 80 | new | a ring or a watch that is handed down | robbed | things without worth now, but for the memory |
| joiner, apprentice joiner, turner, furniture maker, finisher, upholsterer | 1 | works | a cradle, a table, a coffin | a finger | boards and nails |
| wheelwright, cart maker | 1 | new | a cart | cars end the trade within one life | handcarts |
| brickmaker, potter | 1 | planned | the bricks of one house, pots | the kiln | - |
| glassmaker, glazier | 30 | planned | windows, jars | cuts, lungs | glass that breaks loud |
| papermaker, printer | 40 | planned | books, bills, the paper | prints what somebody powerful dislikes | warnings, maps |
| candle and soap maker | 1 | new | light and clean hands | fire; ends when the lamps come | light |
| rope maker | 1 | new | rope | - | rope |
| instrument maker, toy maker | 40 | new | a fiddle, a doll somebody keeps | a poor living, a happy one | a toy on an empty bed |
| boilermaker, fitter, assembler, machinist, engineer, factory owner | 92 | works | engines, pumps, cars | crushed; a strike; laid off by the hundred | makes things run |
| chemical worker | 110 | planned | fuel, plastic, rubber, fertiliser | a leak over a town | fuel, acid |
| cannery worker | 140 | planned | tins for years to come | bad tins poison many | what a survivor lives on |

### Building
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| master builder, building contractor | 1 | works | a house from the order to the key; keeps a crew | two orders fall through and wages are due | knows how every house stands |
| architect, surveyor | 80 | new | a plan; the plot measured; the style of a street | it cracks, and people die in it | plans of every large building |
| mason, bricklayer | 1 | title | walls, a metre a day | the back at fifty | walls |
| carpenter | 1 | title | frame, stairs, doors | a fall | barricades |
| thatcher, roofer | 1 | title | a roof for 30 years | a fall | over the roofs |
| plumber | 140 | title | water in a house | a leak that ruins a floor | water |
| electrician | 192 | title | light in a house | a shock; a fire years later | generators, fences |
| house painter | 60 | new | a house in the colour its owner chose | lead in the paint | - |
| crane operator | 180 | title | the heavy lift | it drops | a high cabin |
| labourer | 1 | title | digs, carries | first to be let go | strong, and used to it |
| road builder, street keeper | 40 | title | a paved street, a way kept clear | heat, bloody flux in the camp | clears or blocks a road |
| bridge builder | 60 | new | a bridge that joins two towns | it falls | can take it down again |
| chimney sweep | 60 | new | a chimney cleaned; a fire that never happens | lungs, a fall | gets in from above |
| demolition worker | 120 | new | an old house gone, its beams sold | something valuable in the wall | - |
| who builds their own house | 1 | new | a log house, two summers with kin helping | it is never finished | a lone house to find |

### Homes and streets
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| estate agent | 120 | new | a sign in a garden, a buyer found | hides the damp; talks of it follow | keys and a list of empty houses |
| landlord | 20 | new | rooms let, repairs put off | puts somebody out in winter | tenants settle it |
| caretaker | 160 | title | a building kept | sees too much | master keys |
| cleaner, housemaid, innservant | 1 | title | a house kept, its secrets known | blamed for what is missing | knows the back stairs |
| cook in a house, butler | 90 | new | a rich house run | the house goes broke | - |
| gardener | 60 | new | a garden for somebody else | - | grows food |
| dustman | 150 | new | the bins, weekly | a strike in summer brings rats | sees what is thrown away |
| waterworks and sewer worker | 150 | new | clean water for a town | one mistake and a street is ill | tunnels |

### Selling and money
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| storekeeper, storekeeper's help, shop owner, shop assistant, cashier, storeroom hand | 1 | works | shelves filled, credit for those he trusts | the supermarket opens | empties in a day |
| pedlar | 1 | title | goods and news from village to village | robbed; brings a sickness | carries word, or the bite |
| market trader | 1 | new | a stall every Saturday | short weight, and found out | - |
| second-hand dealer, scrap dealer | 1 | planned | what somebody threw out finds somebody | buys stolen things without asking | parts |
| pawnbroker | 80 | new | money for a ring, for thirty days | she comes back for it a day late | a cage, a gun under the counter |
| auctioneer | 80 | new | a bankrupt's house, piece by piece | the family stands and watches | - |
| banker, clerk, bookkeeper, accountant, director, secretary | 82 | works | a loan: a business opens because of it | bad loans; people run on the bank; the savings of a town are gone | a vault |
| insurer | 150 | title | pays for a fire | a man burns his own shop | - |
| debt collector | 90 | new | gets it back | beaten, hated; has a family too | - |
| tax collector | 60 | new | pays for the street, the school, the police | takes some | - |
| lawyer, notary, scribe | 82 | title | a will, a sale, a defence | the wrong man hangs on it | - |
| programmer, telephone worker, radio engineer | 210 | title | calls and news between towns | - | the last to know what goes on elsewhere |

### On the road
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| carter, haulier, driver, porter, loader, packer, dispatcher | 1 | works | a load from town to town | a wreck, ice, robbers; away from home too much | lorries; often the first who is bitten |
| bus driver, taxi driver, coachman | 60 | new | people to where they want to be | an accident with ten aboard | gets a street out, or not |
| postman | 105 | title | letters: joins families that moved apart | bitten by dogs; reads one letter too many | knows who lives where, and who left |
| mechanic, apprentice mechanic, parts clerk | 198 | works | a car that runs again | brakes done badly | cars |
| filling station keeper | 200 | new | fuel | robbed at night | fuel |
| tow driver | 205 | new | wrecks off the road | sees the dead of the road | clears wrecks |

### Eating out and staying the night
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| innkeeper, restaurant owner, waiter | 1 | works | the evening of a whole street | a brawl, a guest who does not wake up | full of strangers |
| cook | 1 | title | meals people come back for | many ill from one pot | makes little go far |
| barkeeper | 1 | title | hears everything | tells one thing to the wrong one | hears first |
| hotel keeper | 115 | title | beds for those passing through | an affair in room six | many doors, all locked |

### Health and the end of life
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| healer, bonesetter | 1 | works | a set bone, a fever watched | blamed; called a witch | - |
| midwife | 1 | title | half the town was born into her hands | loses mother and child in one night | - |
| doctor, receptionist | 90 | works | one patient at a time, who gets well or not | a wrong guess; worn out in a plague year; catches it | sees the first bites and does not understand |
| head physician, surgeon | 95 | title | an operation | dies under the knife; drinks | takes an arm off in time |
| nurse, orderly | 95 | title | nights beside the dying | weary, then numb, then a mistake | inside when the hospital falls |
| dentist | 100 | new | a tooth out | - | pain is a real thing to trade |
| apothecary, apothecary's assistant, chemist, laboratory assistant | 48 | works | the right bottle | the wrong one; the habit of taking it himself | medicine |
| ambulance driver | 200 | new | there in ten minutes, or fifteen | arrives too late for somebody he knows | brings them all to one place |
| counsellor | 200 | new | grief fades faster | carries it home | people who go on |
| carer for the old | 1 | new | a last few good years | nobody comes for her own | who stays behind with them? |
| undertaker, gravedigger | 1 | new | a grave with a name that stays there | buries a child | sees one move |
| health inspector | 120 | new | a well closed in time | not listened to | the one who was right |

### Teaching, faith and the word
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| schoolmaster, head teacher, teacher | 6 | works | thirty children who can do more than their parents | crushes one who could have been much | a school full of them at ten in the morning |
| librarian, professor | 120 | new | what is known is kept | - | how to do everything, on paper |
| scientist, inventor | 90 | new | a thing nobody had before; it spreads | the laboratory burns | - |
| priest, preacher | 1 | new | weddings, burials, comfort; brings enemies to one table | loses the faith; preaches hate | a church with thick walls; a flock |
| journalist | 60 | new | what the mayor did, in print | prints a lie; is beaten | the truth, too early |
| photographer | 110 | new | a family on one picture, kept for ever | - | pictures on the walls |
| radio presenter | 210 | new | one voice in every kitchen | - | the voice that goes on |
| writer, painter, sculptor | 60 | new | a book, a statue on the square | famous after death | - |
| musician, actor | 1 | new | a night the town talks of | poor, drinks, moves on | loud |
| sportsman, trainer | 120 | new | the town wins | a knee, at twenty-six | fast |

### Law and order
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| mayor, councillor | 2 | works | decides: school or bridge | bought; voted out; does not listen | opens or shuts the gates |
| constable, watchman, police officer | 2 | title | walks a round; a thief caught | shoots somebody; takes money; knows the thief from school | first to fight, first to fall |
| detective | 110 | new | finds out who, by who knew what | never finds it, and never lets go | sees the pattern |
| judge | 60 | new | years in prison, or not | the wrong one | - |
| prison guard | 60 | new | a prison run | a riot | walls, and who is behind them |
| fire fighter | 40 | title | one house burns and not the street | does not come out again | axes, ladders, a tall engine |
| private guard, bodyguard | 80 | new | sleeps where the money is | bought by the other side | armed |

### Power
| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| station engineer, technician, stoker | 192 | works | light in every window | the town goes dark; the hospital with it | how long do the lights stay on? |
| line worker | 192 | new | a broken line mended in a storm | a shock, a fall | brings a street back |

### Outside the law
Nobody is born to it. It comes from need, temper, company and a chance (rules 2, 7 and 10), and most who do it have other work as well.

| who | from | today | one job, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| thief, burglar | 1 | new | something gone, somebody afraid at night | seen by a neighbour | gets in anywhere |
| robber | 1 | new | a cart stopped in the wood | the carter had a gun | nobody stops them now |
| poacher | 20 | new | meat for the family | the gamekeeper is his cousin | feeds himself |
| smuggler | 40 | new | cheap spirits, a night boat | betrayed for a reward | knows the unseen ways |
| moonshiner | 20 | new | a still in the barn | it blows up; blinds a customer | spirits, fire |
| receiver of stolen goods | 60 | new | a ring changes its past | the owner sees it in the window | trade |
| loan shark | 40 | new | help at a price | somebody has nothing left to lose | - |
| swindler, forger | 60 | new | a mine that does not exist, sold to forty people | meets one of them years later | false papers |
| gang, and who leads it | 100 | new | a street pays to be left alone | betrayed from inside | holds a street, for good or ill |

### No work, but a life
| who | from | today | what they do, and what it leaves | what can go wrong | once the dead walk |
|---|---|---|---|---|---|
| parent at home | 1 | works | children who are warm, or bold, or neither | alone all day | will not leave without them |
| pupil, apprentice | 1 | title | learns, from whom matters | a master who beats | talked about, not shown (under eighteen) |
| out of work | 1 | works | looks, waits, helps kin | shame, drink, the wrong friends | - |
| old and done working | 1 | works | tells what was; looks after grandchildren | forgets; is forgotten | slow, but remembers how things were done by hand |
| heir | 40 | new | lives off what others built | spends it in ten years | - |
| homeless | 1 | new | sleeps behind the bakery, where it is warm | a cold night | has lived like this for years |
| hermit | 1 | new | a hut in the woods, for a reason | - | does not know, or knew all along |
| convict, and one let out | 60 | new | nobody hires him | goes back to what he knows | - |
| wanderer | 1 | new | two weeks here, two there | nobody asks when he is gone | knows the land |

**Left open:** soldiers (only if there are wars, see the end) and railway workers (only if the land gets a railway).

## Life beside the work
What happens to people, from the same rules. Each line is a cause for others.

| what happens | comes from | what it changes |
|---|---|---|
| falls in love, courts, is turned down | ties, time together, character, a little chance | joy or shame; moves for them; a rival |
| marriage goes well or badly; parting | character, money, grief, an affair, away too much | who lives where; half of the purse; the children's memory of it |
| an affair | loneliness, chance, a tie that grew at work | a secret, then word gets round |
| a child is born, wanted or not | as today | joy, weariness, one income less |
| a child is like its parents, and unlike | what is inherited, and what it saw at home | character that forms until twenty; a father's fear handed on |
| a parent, child, partner or friend dies | everything | grief, by how close; whoever is blamed |
| falls ill, is hurt, stays lame, loses an eye | work, sickness, violence, age | which work is left to them |
| drinks, gambles | weariness, grief, company, an inn next door | money, temper, accidents; it can be got over |
| gives up drinking | a child, a fright, somebody who helps | pride |
| wants something: a house, a shop, a boat, to be somebody, to get away | character, what they saw as a child, what the neighbour has | saves, risks, moves; joy or bitterness later |
| gets there, or never does | luck and skill | pride, or a feud with whoever did |
| buys, builds, does up, sells, loses a house | purse, family, fear, a job elsewhere | the street itself |
| borrows, lends, cannot pay | rule 7 | a tie that turns; work one would not take otherwise |
| inherits, or is left out | a death, a will, who was liked | feud among brothers and sisters |
| makes a friend for life; falls out with one | a rescue, a joke, a betrayal | who comes when it matters |
| takes revenge, or forgives | anger, time, faith, a word from somebody trusted | the next link, or the end of it |
| steals, lies, is caught, gets away with it | need, chance, who was looking | shame, prison, a name in the town |
| does something brave | somebody close in danger | pride, a scar, a story people tell |
| gets a dog, a cat, a horse; loses it | loneliness, children, fear of burglars | company; fear; grief too |
| is bitten, thrown, gored | temper of the animal, how it was treated, rabies | fear of the kind; an animal put down |
| fire, flood, storm, hard winter, failed harvest | land and weather, as today, but with people who fight it | homes gone, debts, heroes, blame |
| a town booms or dies | a mine opens or shuts, a road moves | rents, strangers, empty streets |
| election, strike, quarrel between two towns | wages, prices, a mayor who does not listen | who has a say |
| feasts: harvest, weddings, the day of the founding | the calendar | ties; a fight; somebody meets somebody |
| moves away and writes, or never does | work, shame, love | family over many towns; news from elsewhere |
| finds or loses faith | grief, luck, a preacher | comfort, or none |
| grows old | time | skill stays, strength goes; what is told to whom |

## Stories to test it with
Nobody writes these. They are what has to turn up **by itself**, or something like it, in worlds made from the rules. `worldsim tell <folder> stories` is to look for long chains of "because"
and print them.

1. **The builder.** Rich, a fine house, a dog bitten by a fox, his wife dead, no dog ever near him again, the company gone, twelve people without work.
2. **The miner.** His brother dies in a cave-in. He cannot go down any more, earns half, runs up debts, runs a still. The constable who takes him is his wife's cousin.
3. **The nurse.** A winter with too many dead. Weary, then numb, then the wrong bottle. The son of the dead man blames her, she leaves, and the next winter the town has no nurse.
4. **The fisherman.** A boat on credit, a storm, two drowned. The bank takes the house. His daughter never goes near the sea and becomes a clerk in that bank.
5. **Two bakers.** A price war, one burns down the other and with it three houses. A fire fighter dies. The town votes for a fire station.
6. **The vet.** Sees the first mad fox and warns the mayor. It is market week, so nothing is said. Four are bitten, and the mayor loses the election.
7. **The landlord.** Buys a street cheap when the mine shuts. It opens again and the rents treble. A family goes into a shed, and their son breaks a window.
8. **The teacher.** One warm teacher in a small place. Twenty years on, three of her pupils are doctors, and one comes back.
9. **The cradle.** Made for a first child, four generations in one house, pawned in a bad year, bought back by somebody who knew it.
10. **The locksmith.** Teaches a clever boy everything. Years later he is asked to look at a lock that somebody opened without a scratch.
11. **The breeder.** Guard dogs sell better the fiercer they are. Ten years on, more people of the town have been bitten than anywhere else.
12. **The postman.** On day nine he knows which houses stand empty, and who will not open.

## Running while the game is played
**What the clock means.** A day of the game is an hour of play. In the test world, an ordinary day in the *whole* land has 2.2 births, 1.5 deaths, 0.9 weddings, 1.6 new homes and a new business
every eighth day. So whole lives are lived before the game begins, and while it is played one sees days of them: a wall that is higher than last time, a quarrel, a funeral,
a shop that does not open.

**There is time for it.** By the rules of `risen.rs`, nobody stepping in, 44,276 of 51,487 are alive after 30 days, 34,408 after 45, 15,254 after 60. That is 45 hours of play with
most of the land still living. And afterwards the same rules go on: grief, fear, skill, ties and word are what a band of survivors is made of.

**The world is worked out ahead, but only as a draft** (2026-12-23). The yearly step already gives everything it does a day. So the game works out the year it is in as a whole and shows
of it only what has been up to this morning. Nothing in it is settled: when the player does something that matters, the year is worked out again from its beginning, with the deed in it on
its day. What was before that day stays as it was, what comes after it follows from the deed. No rule is changed for it, so all 118 jobs go on as they are balanced.

Two things had to be true first:
- **Everybody has their own luck.** All chance used to come out of one row of numbers, so that one child more changed every life after it. Now each throw belongs to a person (or a business,
  a home, a place), a matter and a day (`Sim::dice`), and people keep a number of their own (`key`) however many are born before them.
- **Life has no end.** Every new world also gets `living.bin`: all the simulation knew at the end of year 300, and where every plot lies. The game goes on from there, for as many years as
  somebody plays. A saved game only holds its day and what the player did (`deed` lines, `src/saves.rs`).

| | measured (seeds 4711, 11, 222, 3333) |
|---|---|
| nothing changed, run twice | exactly the same |
| one person more dies: who lives another life a year later | 3 to 56 of 51,000, most of them nearby (before: everybody) |
| ... and after two years | 10 to 170 |
| read from `living.bin` and gone on, against gone on without it | exactly the same, four years long |
| a year more | about 2 s on four cores; `living.bin` has 45 MB |
| a new morning, from reading to the finished book | 3 s, on a thread of its own |
| houses of before that stand elsewhere four years later | none; every new one found a plot that was kept free |
| from the end of history to June | 322 born, 286 died, 326 married, 544 moved, 248 homes new, 16 businesses opened and 14 closed |
| the balance of the 300 years | births +1 %, deaths +2 %, people -1 %, as far apart as seeds are anyway |

What follows from it:
- **It is June.** The history ends on the last of December, the game begins on day 165 of a year. The first half of year 301 has then happened when the player comes.
- **A place keeps plots free** (3 and a twelfth of what it has, and all that the first two years need), at streets that are there. Building sites will stand there.
- **One today for everything.** The book has it (`Book::today`); talk, work, the map and the homes go along. Whoever is not born yet has a number in it already, but nobody knows of them.
- **Buildings do not grow** when more people work in them, and no house moves.
- **Worlds from before** have no `living.bin`: there life stands still, as it did. And the same seed makes another history than before.
- What the rest of a year brings to weddings, births and hiring is decided at its beginning. A deed changes what *happens* to people from its day on, and all of that from New Year on.

To look at while building: a small kindness (a good day, half a year's pay) changes no life in a year. What does is trouble that is met or not: who came in time, who did not.

**Somebody in trouble** (`Open` and `Deed` in `lives.rs`). In the years while the game is played, a call that nobody comes for is not over at once: whoever it is waits, as long as its
card says (`wait`, 60 days at most), and only then comes of it what comes when nobody helps. All that time it stands in the book (`Past::open`), and they tell whoever asks them. When the
player sees to it, the card's good end follows instead, on that day. On a morning in June 370 to 460 people wait in the whole land, in two places of three. Most of them cannot pay, some
are afraid to ask, for the others nobody has the time.
- What takes one who knows how more than six days (a house, a harvest) is nothing for one stranger, and nobody asks them for it. 115 are left for the player in the land on a morning, and
  new ones every day.
- What has to be learnt first (a doctor, a lawyer) the player does not do: they go and get somebody who can.
- It costs time, up to four hours of the game, for the sun, the weather and the stomach too. There is no money yet for either side.
- A deed needs no rule of its own: it only chooses between ends that every card has. So all 118 jobs can be helped with.
- Most help changes one memory and nothing else within the year, now and then many lives: a house that got built in June was 83 other lives a year and a half later, a pit that was dug 5.
- The day of a deed is the day the books are of. If somebody is helped while midnight is being worked out, it is worked out again.
- **An update that changes cards or rules changes what came of old deeds**, because the years since 300 are worked out anew whenever a game is loaded. What is on the ground stays.

**What today brings** (built 2026-12-23). The year is worked out ahead, so on every morning it is known who marries today, who moves, what is being built and whose house is mended.
The book hands that to the game (`Book::ahead`, `worldsim/src/people/ahead.rs`); in the book itself nobody hears of it before it has been.
- **A building site** (`src/works.rs`) is worked out from the house that will stand there: its size, windows, roof and colours. It is staked out with pegs and string, gets a footing, a floor, walls
  a course at a time with scaffolding round them, rafters, tiles, windows and paint, while the heaps before it dwindle. 60 days or so, not on Sundays, faster only for what is done early in January:
  next year is not known before it begins. 25 to 40 are open in the land at a time. The hands of the building firm are at work there, or those who will live in it
- **It is never swapped for a house while one looks**: what is finished stays a finished shell with its door shut, and becomes a house one can go into the next time the world is loaded
- **A burial**, three days after a death: people gather at the home of the dead, walk to the graveyard together in black, stand round the grave, and go back. Somebody dug it in the morning and fills
  it afterwards. Every place has a graveyard with the grown-ups who died there last, a stone or in the first weeks a cross for each, with the name to be read. Children are not shown
- **A wedding**: an arch of flowers on some green near the hall, the couple under it, families and friends before it, then the inn until the evening
- **Moving house**: a hand cart before the old door is loaded in the morning, pulled through the streets and unloaded before the new one. Who leaves goes down the road with it and is gone; who comes
  from elsewhere arrives in the afternoon
- **Whoever mends a roof** has a ladder at the eaves and tiles beside it
- Who takes part, where they stand and what they wear follows from the book alone (`src/doings.rs`): whoever goes away and comes back finds the same day. Everything is made on a thread of its own
- **The player** can stand by: whoever does at a wedding or a burial for a while is not forgotten by those who are there. Everybody says what the day is about for them when talked to
- Checked on two worlds, eight days each (`out_of_the_ordinary`): everybody who takes part has a dry and free place of their own, nobody is in two places at once, and no way leads through a wall or a building
  site. 3 of 2,846 ways are not found, all across water. What is new adds 150 to 480 pieces to the 24,000 to 63,000 of the yards within 200 m; what that costs on a real graphics card has still to be measured
- **Given up**: what was begun for somebody who has been killed since stays as it is, without a crew, until the year is over (`Site::over`)
- Not yet: a coffin that is carried, a graveyard for a whole village that has died out, children who are seen, music

**A death that was not to be** (built 2026-12-23, `worldsim/src/people/fallen.rs`). When somebody is killed the year has been worked out already, with them in it. It is worked out again, just the same up to
that day; the day begins with taking back what they would still have done, and then they die like anybody else.
- Taken back: weddings, children, moving house, new work, a business of their own, buying and selling, illnesses they would have caught or given on, what others would have remembered of it, what was in the news
- What follows is what follows any death: who inherits, who takes over, who mourns, who is called to them, who takes in the children. Whoever was to marry them mourns, too
- `By::Stranger`: the player. `By::Risen`: a bite, for the outbreak; nothing in the game calls it yet
- **In the game**: in the fighting stance the shove is a blow (`Folk::beaten`). Each takes 0.16 to 0.20 of the 1 that anybody can take, more when they are on the ground; it wears off within a day. At 0.55 they go
  down, at 1 they die. Nobody under eighteen has a body in the game, so it can only be grown-ups. No blood, no wounds
- Who sees it (26 m, no wall between) thinks as badly of the player as can be, and if anybody has seen it so does the family. If nobody has, nobody knows. How word of it gets round is mission 4
- The books of that day are worked out again at once (`today::fell`, some seconds on a thread of its own). A saved game holds a line for each: `fallen <day> <who> killed|bitten <late>`
- Checked on two worlds (`a_death_leaves_a_gap`, `sane.rs`): people of 13 kinds, from "was to marry" to "has children and nobody else", and hundreds on one day; each looked at a day, forty days, half a year and a
  year and a half later. In a town as it is played: `beaten_to_death` (`folk.rs`)
- Not yet: running away, hitting back, a constable who comes, weapons

**In steps**, each with something to see:

| | step | what is to be seen | done when |
|---|---|---|---|
| a | own luck, `living.bin`, plots kept free | nothing yet | read again it goes on the same; no house moves |
| b | a today that moves, and is saved (`src/today.rs`) | the date on the map; who died is gone, who was hired is at work; new houses stand the next time the world is loaded | every check holds on seven days over two years (`sane.rs`, `DAYS=`), and the game shows it |
| c | what the player does changes what comes, first by helping somebody in trouble (below) | they are thankful and remember it, and what was going to happen does not | the same world with and without the deed: the same until then, and another life after |
| d | towns that change while one is there (above) | building sites on the free plots with the crew at work, moving house, a funeral, a wedding, graves with names | no house changes in sight, and no slower frame |
| e | what the outbreak (as far as the world goes) and a death at the player's hand do. In since 2026-12-23 | a death that leaves a gap | whoever is dead does nothing any more, and nothing that hung on them happens |

## Order of work
Each step ends with something to see in the game, works at every speed, and is tried by the user before the next begins.

| | step | what is to be seen | done when |
|---|---|---|---|
| 0 | **Life goes on** while the game is played: steps a to e above | a today that moves on | as above |
| 1 | **Memory, feelings, because** (rules 1 to 4) | people say what weighs on them, and why; the life page says "because" | leaders in grief fail more often, as in the try; most people get over it; 50 lives read and believed |
| 2 | **Cards and skill** (rule 5). The 25 kinds and 144 titles become cards, nothing new yet | a roofer is a roofer, and good or bad at it | nobody leads a practice without having learnt it |
| 3 | **Houses, money, jobs** (rules 6 to 8), with the cards of *Building* and *Homes*. Houses with owners, prices and rent, the boards in front of them, and building sites with the crew at work: in since 2026-12-23 | building sites with the crew at work; signs in gardens; a rich house belongs to somebody rich | every home has a builder and an owner; what is paid is what is got; the land still ends near 50,000 people |
| 4 | **Danger, health, the end of life** (rule 9), with *Health* and the cards that get people hurt | graves with names; somebody with a limp | deaths at work follow the work; doctors who are good lose fewer |
| 5 | **Animals with people, rabies** (rule 12), animals and people in the same years | a man with his dog; a man who crosses the street because of one | the builder's story can be found |
| 6 | **Ties, word, wrongdoing** (rules 10 and 11), with *Law* and *Outside the law* | feuds one can walk into; a thief; talk about the player | word reaches the next town at the speed of whoever carries it |
| 7 | **The rest of the cards**, in packs of about ten: *Land*, *Sea*, *Ground*, *Making*, *Selling*, *Road*, *Eating out*, *Teaching*, *Power* | each pack brings its places, tools and things to see | every card has people in three test worlds, or a reason why not |
| 8 | **After the towns fall**: the last column of the tables | what somebody was decides what they can do | a held town holds because of who lives in it |

The rules come before the many professions on purpose: a card added in step 7 gets memory, money, danger and gossip on its first day. Added now, it would be one more title.

## What keeps it honest
`report` has to say it for every new world:
- **People**: the land ends near 50,000, as many find work as today (98 % between 16 and 67 in year 300).
- **Money**: what everybody has together is what there was plus what came by ship. No more than one in ten counts as rich (today four in ten).
- **Houses**: nobody without a roof for longer than a season unless they are homeless for a reason; 2 to 6 % stand empty.
- **Feelings**: most days most people are well. If a tenth of the land is in deep grief without a plague, the numbers are wrong.
- **Work**: no card with nobody in it, none that eats up all the others.
- **Stories**: no rule names one. How often each kind of chain turns up is counted, so that a change that kills them is noticed.
- **Same seed, same world**, on any number of threads.

What can go wrong: builders who cannot keep up choke the growth of towns; debts that spiral; everybody ending up sad, or a thief. Each step changes one thing and is measured before the next.

## Still to decide
1. **How long is it normal?** Now the outbreak begins on day one. Proposed: a choice for each new game: day one, after some weeks, or never. With "never" one can simply live there.
2. **Is the player one of them?** Order a house, rent a room, take a job, own the company, have a name in the town. Proposed: yes, and from step 0 on
   the rules treat the player as a person like any other, so that it needs no second set.
3. **How dark?** Affairs, drink, violence and crime are in the lists. What should stay out?
4. **Wars?** Open since 2026-12-20. Proposed: none. Two towns can quarrel, and that is enough for now.
5. **What is missing from the lists?**
