# Fire fighter

## 1. The job
At the town hall from year 130: long waiting, then all at once. Before that a fire at night is the watchman's (his card says what comes of it), and fires that other cards ask for are
fought by whoever is near. Without the job more houses burn down, more fires reach the next house, and nobody goes in.

## 2. What turns up
A year, in years 251 to 300. The rates are guesses, set against one or two real numbers.
- **house fire** 64, from 130 (until 129 night fires are the watchman's). Old days, worn, old and full homes, dry places, grief, old age. About 0.35 % of homes; USA about 0.28 %
  (354,000 a year, NFPA 2014 to 2018; homes from memory). Cooks, innkeepers, farmers, masons, roofers, electricians, plumbers and others ask for more.
- **chimney fire** 36. Old days, worn homes, cold places. Can become a house fire.
- **fire from next door** 3. Only when a fire jumps, likelier if fought badly or not at all. Can jump again.
- **trapped in a fire** 4. Only out of a fire. The very young and the old more often.
- **people in a wreck** 39, from 130, far more with cars; carts before that when another card asks. 2.3 die, about 5 in 100,000: what roads kill in much of Europe.
- **cat on the roof** 12, from 130. Homes with children, old people alone.

## 3. What it does to people
- **Helped:** the house stands. Who is carried out is bound to who carried them, and still wakes thinking of smoke. A child watches the climb for the cat.
- **Not helped, or badly:** the house burns; fear, weariness, anger at the brigade, asking whether it was one's own fault; somebody takes them in. Some die.
- **Fire fighters:** pride; shame at being too slow. Only when somebody died that they came for: grief, nights awake, the family sits up with them, the inn or the bar, and some freeze at the next fire
  (by the rules a few then leave). A falling roof, smoke, the heart, the back. 0.04 to 0.1 die a year among about 100, several times the rate in the USA today (62 to 90 among about
  a million). Meant so: they do not always come out.

## 4. Threads
It asks: doctor (burn, broken bone, deep wound, worn lungs, weak heart), bonesetter, carpenter (new floor), master builder (house to build), mason (chimney), furniture maker,
mechanic (wreck to repair), joiner (coffin), innkeeper (before 190) or barkeeper (from 190) after a death. Many cards ask for its house fire and its wreck; the street keeper asks
for the wreck when ice is left lying.

## 5. Measured
With the street keeper, electrician and plumber beside it: 102 fire fighters, busy 5 %. Deaths a year: in fires 0.6 (about 1 for 100 house fires), in wrecks 2.3, fire fighters 0.04.
Low busy is left: a brigade mostly waits. The notes on `who.age` under 15 are left: the check looks at grown-ups, children are reached.
- Sigurd Bjork, a fire fighter at 16 (216): loses a house to the fire, gets Erik Bjork out of a wreck, at 18 carries Signe Moe out of a burning house, at 20 "could not stop seeing
  Thora Jensen in the wreck".
- Vesna Dvorak, 51: "froze at the door of the next burning house, thinking of Natalia Bergstrom. Behind it: Natalia Bergstrom, was caught inside a burning house." (154)
- Johan Duffy, 58: "carried Rosa Torres out of a burning house", and behind it, at the start, "the wiring at home sparked and smelled of burning". (260)

## 6. In the game
Morning: hoses drying, a drill in the yard. Day: polishing, cards. Night: one lamp, one awake. A bell, later a siren; a hand pump, horses, a motor; a ladder under a cat.
Once the dead walk: ladders and roofs as ways out, tools that open cars and doors, an engine to bar a road. The siren calls the dead.

## 7. What the rules cannot do yet
1. The world's great fires (`hardship` in people.rs) take homes and lives whether there is a brigade or not. They should ask who is there to fight them.
2. No fact says whether a place has somebody of a job. So no rate is higher without a brigade, and nothing done prevents a fire (checked chimneys, taught children).
3. No standby: waiting and drill are not work, so fire fighters are idle on paper and learn slowly.
4. A home cannot burn down or take goods and money with it. Wear goes up; nobody is homeless or ruined.
5. Distance costs no time: horses or motor, next street or next valley, all come alike.
6. No house next door: the fire jumps to any grown-up's home. What a case asks for comes 1 to 5 days later, so somebody is "trapped" days after the fire.
7. Effects are thrown one by one (only `case.dead` ties them), and a case cannot be told how big the fire was, or what started it.
8. Who dies has no work any more, so nobody is reached as `mates` or `boss` after a `kill`: a crew cannot mourn one of its own.
9. A liking draws nobody to a job: the child who was carried out is no likelier to join. A life does not say that somebody left out of fear.
