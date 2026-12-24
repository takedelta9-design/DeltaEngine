# Hands, things and bags

How objects are handled in the zombie survival game, and what is still open. The rules live in `src/goods.rs`, what the hands do in `src/hands.rs`,
the inventory in `src/ui_bag.rs`, the three real bags in `src/bags.rs`. Decided with the user on 2026-12-20.

## Rules

- **One use button.** E / X takes whatever is looked at. The game picks the hands: the strong one first, then the other, both for large things.
- **How heavy a thing is decides what happens.** Strength goes from 1 to 10, 5 is an ordinary adult.

| | up to | hands | examples |
|---|---|---|---|
| light | 1.5 kg, short | one | tin, torch, axe |
| medium | 9 kg | one, if that hand is strong enough, else both | crowbar, toolbox |
| large | 25 kg | both | crate, log |
| very large | 70 kg | both, and only with the strength for it | generator |
| heavier | | dragged if they are strong enough, else it stays | boulders |

- One hand lifts 4.5 kg + 0.9 kg per point of strength; the weak hand 75 % of that. Both: 22 kg + 4.8 kg per point. A bag has straps: one hand bears
  twice as much there, and a bag goes into the weak hand first, so that the strong one stays free.
- **Grabbing needs one free hand.** Things that can move are dragged along (with both hands it goes better). What cannot move, such as a tree or a big rock, is
  held on to: that steadies them against shoves.
- **Bags.** Sling 14 litres, backpack 35, duffle 50. In a hand, on the back, or on the ground. A long thing does not fit into a short bag. A bag goes into
  another bag only when it is empty. A bag on the back takes longer to get at than one in the hand.
- **Looking through a bag** (V / cross down, or in the inventory) kneels down and digs. What is ordered meanwhile is done afterwards.
- **Weight slows them down.** On the back it counts 70 %. Over a limit that grows with strength they no longer run, later they only walk.
- **Eating** is in the list of places of every food, wherever it lies within reach, and takes a free hand (or the one that holds it). It is never the best place: nobody eats by a double click. A full
  stomach is 2,400 kcal and lasts a day of the game, half as long for who runs. Below a quarter they run slower, with nothing left they do not run and bear less, after 48 hours of that they die.
  All numbers are in `src/hunger.rs`.
- **Left- or right-handed** is chosen in the character creator ("Survivor"), with the strength. The weak hand lifts less and works slower.

## Buttons

| | keyboard and mouse | controller |
|---|---|---|
| use: take, drag, hold on, let go | E | X |
| put down | G | hold X |
| into the other hand | F | Y |
| inventory | Tab (or I) | cross left |
| look through the bag | V | cross down |
| shove; in the fighting stance a blow | left mouse | RT |
| fighting stance and strafing | right mouse | LT |
| run | Shift | L3 |
| pause | Esc | Menu |
| map and its people | M | Back |

In the inventory: drag with the mouse, double click for the best place, right click for all places. On the controller the cross moves the marker, A lists the
places (A twice takes the best), X puts down, Y changes hands, LB and RB jump between the parts, B closes. The world goes on and they can walk.

## For the second player

Hands, things, bags and inventory belong to one person (`Scene`), nothing of it is global; the inventory is drawn into any part of the screen and has been
tried in both halves side by side and one above the other. Still missing: a second person with a camera and a picture of their own.

## Open, to think about together

- **Aiming by handedness:** which shoulder a gun goes to, which side one leans out on, how badly the weak hand aims. `Traits::skill` is ready for it.
- **Health for each limb:** the body picture in the inventory has 13 parts that can each show an injury. A hurt arm could lift less (`Traits::one`), a hurt leg
  walk slower.
- **Metabolism:** there is hunger, and food can be eaten; what is missing is a movement for eating, thirst, tiredness, warmth, food that spoils, and cooking.
- **Weapons:** left mouse / RT shoves, and in the fighting stance strikes with the bare hand (`Hands::fist`, computed). Nothing one holds counts as a weapon yet. Throwing what is in the hand would be near.
- **Steep ground:** holding on to a tree steadies against shoves; slipping on slopes is not in the game yet, so there it does nothing so far.
- **Saving:** what is where is not kept between two runs of the game.
- **Still computed:** carrying, dragging, shoving, handing over and stowing. Lifting and setting down are recorded (`src/takes.rs`, ENGINE.md). There are recordings of carrying and pushing in the Quaternius packs
  (`Walk_Carry_Loop`, `Push_Loop`), not used yet.
- **Doors** open by themselves in passing, on purpose: no key opens or closes one.
