# The people of the game, made with Humanoit

[Humanoit](https://github.com/azakhary/humanoit) is a character editor. Its program is MIT; the people it opens are MetaHuman data under Epic's
Unreal Engine terms, which everybody accepts for themselves when Humanoit downloads them (about 83 MB). They may be used in a game with any engine.
**Neither they nor what is made here (`assets/humans/body.bin`) belong into a public repository, and nothing of it may be used to build a database or
to train or test an AI.**

**The short way: `humanoit.bat` in the game's folder.** It needs Node 22 or later, Git and Chrome or Edge, does everything below in one go (`setup.mjs`) and
changes the people of the game only when all of it has worked. `humanoit.bat back` brings the earlier ones back, `humanoit.bat clothes` makes only the clothes.
By hand:

    git clone https://github.com/azakhary/humanoit ../humanoit-program
    cd ../humanoit-program ; npm ci ; node scripts/local-setup.mjs --home ../humanoit-people      (shows the terms)
    cd ../DeltaEngine
    node tools/humanoit/bake.mjs ../humanoit-program ../humanoit-people assets/humans
    node tools/humanoit/pictures.mjs ../humanoit-program ../humanoit-people assets/humans
    node tools/humanoit/garments.mjs --humanoit ../humanoit-program --home ../humanoit-people --out assets/clothes

What `bake.mjs` does: opens Humanoit's own calculation, works out some 1,100 shapes with it (women and men, young and old, thin and
heavy, weak and strong, short and tall; every slider of its editor at both ends; every expression; how real faces and bodies differ), puts each onto
the coarse mesh the engine refines, and writes one file.

- `open.mjs` opens Humanoit without its window. `mesh.mjs` finds the coarse mesh whose refinement is Humanoit's skin (0.03 mm off in the middle).
- `people.mjs` says which people and which sliders. Humanoit knows no age: sixty years are a mix of its sliders. Everybody is an adult.
- `skeleton.mjs` makes the engine's 99 bones of its 342 and turns the body into the engine's own resting pose. `measure.json` lays every point onto the
  measuring body: hairline, marks, muscles and seams are looked up at places there, and so stay where they were.
- `layout.mjs` lays the skin flat for the pictures: head and neck in one piece, every seam along an edge of the coarse mesh. `bake.mjs` writes it into
  `body.bin` and, for `pictures.mjs`, into `layout.bin`.
- `teeth.mjs` makes the 28 teeth, the gums and the inside of the mouth, and thins them to what a game can draw.
- `pictures.mjs` opens Humanoit in a browser without a window and lets its own shaders paint 18 skins (three ages, three origins, both sexes), their relief,
  ten eye colours, lashes and brows; `pack.mjs` packs them for the graphics card.
- `garments.mjs` cuts and sews the garments of Humanoit's clothing workshop (its own code, MIT) on six bodies, thins them to 36,000 and 9,000 triangles and
  writes `assets/clothes/*.cut`, their fabrics (`*.tile`) and the six bodies (`bodies.bin`). Read by `src/cuts.rs`. Cut on Epic's bodies, so not for the
  repository either.
- `brows.mjs` lays brows on the skin; `assemble.mjs` writes the file: what is in it stands at `Data::load` in `src/human.rs`.
