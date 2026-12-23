# The people of the game, made with Humanoit

[Humanoit](https://github.com/azakhary/humanoit) is a character editor. Its program is MIT; the people it opens are MetaHuman data under Epic's
Unreal Engine terms, which everybody accepts for themselves when Humanoit downloads them (about 83 MB). They may be used in a game with any engine.
**Neither they nor what is made here (`assets/humans/body.bin`) belong into a public repository, and nothing of it may be used to build a database or
to train or test an AI.**

    git clone https://github.com/azakhary/humanoit ../humanoit      (beside this folder; Node 22 or later)
    cd ../humanoit ; npm ci ; npm run setup:local                   (asks where to keep the people and shows the terms)
    cd ../treeworld ; node tools/humanoit/bake.mjs ../humanoit <the folder chosen there> assets/humans

What it does (about four minutes): opens Humanoit's own calculation, works out some 1,100 shapes with it (women and men, young and old, thin and
heavy, weak and strong, short and tall; every slider of its editor at both ends; every expression; how real faces and bodies differ), puts each onto
the coarse mesh the engine refines, and writes one file.

- `open.mjs` opens Humanoit without its window. `mesh.mjs` finds the coarse mesh whose refinement is Humanoit's skin (0.03 mm off in the middle).
- `people.mjs` says which people and which sliders. Humanoit knows no age: sixty years are a mix of its sliders. Everybody is an adult.
- `skeleton.mjs` makes the engine's 99 bones of its 342 and turns the body into the engine's own resting pose. `measure.json` lays every point onto the
  measuring body: hairline, marks, muscles and seams are looked up at places there, and so stay where they were.
- `brows.mjs` lays brows on the skin; `assemble.mjs` writes the file: what is in it stands at `Data::load` in `src/human.rs`.
