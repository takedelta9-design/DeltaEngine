# Turner

## 1. The job
The turner works at the lathe in the joinery, from year 1 to 149. Early it is a pole lathe: one leg treads all day, and out come chair and table legs, handles and bowls. From about year 100 a belt drives the lathe, and the cloth mills want bobbins by the thousand. Then the furniture works takes the trade. Without a turner, tables are wedged, farms and mines lose days over snapped handles, and looms stand. A joiner, apprentice joiner or carpenter can do some of it.

## 2. What turns up
- **table legs** (a home, 1-149): more in a new or worn home, with children, for the young and the better off. Half as often by 149.
- **tool handles** (a business that works with tools, 1-149): more where many work. Fewer after 115 as bought handles come, half by 149.
- **wooden bowls** (a home, 1-130): fewer from year 40, rare after 115, when pots and tin have taken over.
- **bobbins for the looms** (a cloth business, 100-149): more for a big mill.

The sources are search summaries, not pages I read. A Chiltern chair-leg turner is remembered to have made 144 parts a day. Stott Park bobbin mill made up to 250,000 bobbins a week (Geograph). English Heritage names machine accidents and lung disease from sawdust there. I found no figure for injuries or deaths at the lathe. All rates, days and risks in the card are guesses.

## 3. What it does to people
- Helped: ties and a good name. A young household in a new house has its first own table. A child gets a spinning top, or watches the shavings.
- Badly: green legs drop out, or one is short. A handle of cross grain splits, and now and then the head flies and hurts or kills a neighbour. A split bowl makes a family ill. Bad bobbins cost the mill.
- Not at all: people eat off a tub, work with a handle bound in twine, lose days, and looms stand idle.
- To the turner: the gouge digs in, a blank bursts and takes an eye, the belt catches a sleeve (the master may then box it in), the treading wears out a hip, and after 132 legs come in from the works. Pride in four matched legs, a thin bowl, a big order in time. Shame for the handle that killed.

## 4. Threads
It asks for doctor (deep wound, broken bone, burn, worn lungs), healer (fever to watch), smith's mate (tools to sharpen), and its own work again after a bad job. The roster promises table legs and tool handles to the others. The joiner asks for table legs for a new couple; nobody asks for tool handles yet.

## 5. Measured
`try_job.py`, turner alone: nothing to be changed, nothing to look at. 9, 19 and 43 turners in the three half centuries. Busy 34 % of their days (year 101-150). A year then: 227 table legs, 588 handles, 16 bowl jobs, 87 bobbin orders, so about 5 table jobs and 14 handle jobs for each turner. 82-87 % done well, 5-8 % badly, 3-7 % not at all. To turners a year: 2.0 gouge, 0.4 burst blank, 0.5 belt, 0.4 hip, 0.8 trade gone. Dead a year: 0.04 from handles, 0.06 from the belt. With all finished cards, the joiner and the apprentice joiner: 56 turners, busy 29 %.

- "Antonio Torres, 58: what happened to Tomas Torres. Behind it: lost Tomas Torres; Tomas Torres, dragged into the shafting of the lathe; had a sleeve caught by the belt of the lathe."
- "Helga Bjork, 52: had turned the handle that killed a neighbour. Behind it: Sigrid Bjork had a handle snap at work."
- "Lada Savic, 7: stood in Andrei Horvat's door and watched the shavings curl off the lathe. Behind it: Radek Borov had a handle snap at work."

## 6. In the game
From six the treadle knocks and the pole creaks; later the belt slaps. In the morning a farmer stands there with a broken fork. At noon children are in the door. In the evening legs lie drying by the wall. When the dead walk, a pole lathe needs no power: axe and spear handles, tool handles, bowls.

## 7. What the rules cannot do yet
- An effect cannot wait. A bad handle should break weeks later, not the day it is made (only `need` has `after`).
- An effect cannot reach who works at the client's business. The flying head should hit the one swinging the tool or a mate; here it is `other`.
- No `tie` between `other` and `worker`: the one who was hit cannot blame the turner.
- One work cannot both start at `new home` and turn up by itself.
- `risk` takes no `more`: rush orders and unseasoned wood cannot make bad work likelier.
- No stock of drying wood, and no woodcutter work for turning wood.
- No fact for water or steam power: the belt comes by the year, everywhere at once.
- A lost eye counts as lameness, the only lasting harm to a body there is.
