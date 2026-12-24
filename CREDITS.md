# Credits: who has to be named when the game is given away

- **People** (bodies, faces, bones, skins, eyes, teeth): made with Humanoit, https://github.com/azakhary/humanoit, MIT licence, from MetaHuman data of Epic Games. Its data comes under the Unreal Engine
  End User License Agreement, https://www.unrealengine.com/eula/unrealengine (a copy is in Humanoit's `public/licenses/Unreal-Engine.txt`). For the game that means:
  - It may be used with this engine too, and there is no share of the income to pay outside Unreal Engine. From 1 million US dollars of yearly income on, Epic asks for paid seats.
  - These two lines have to be in the credits of the game:
    > DeltaEngine uses Unreal® Engine. Unreal® is a trademark or registered trademark of Epic Games, Inc. in the United States of America and elsewhere.
    >
    > Unreal® Engine, Copyright 1998 – 2026, Epic Games, Inc. All rights reserved.
  - The licence players agree to has to say that Epic gives no warranty and is not liable. That licence is not written yet.
  - The people may be given away as part of the game, not as files for others to build with: `body.bin` and the pictures stay out of the repository.
  - They must not be used to build a database or to train or test an AI.
- **Clothes "cut and sewn from real patterns"** (`assets/clothes/`): sewn by the clothing workshop in Humanoit's program, MIT licence, Copyright (c) 2026 Avetis Zakharyan and
  Humanoit contributors, on the bodies above. Its private "After Hours" fabric pictures and the stocking package are not MIT and are not used.
  - The starting faces in `src/creator_pages.rs` are slider values copied from Humanoit's program: MIT licence, Copyright (c) 2026 Avetis Zakharyan and Humanoit contributors, https://github.com/azakhary/humanoit/blob/main/LICENSE.
- **FSR 4**: AMD FSR SDK 2.4.0, Copyright (C) Advanced Micro Devices, Inc. Its licence text has to lie beside the two files in `fsr/`.
- Scans of ground, rock and wood: Poly Haven, CC0. No naming needed, but kind.

Still open: the recorded movements in `../animations` have no licence file beside them. Clear that up before anything is shipped.

## Walls and roofs

Poly Haven scans, all CC0 (https://polyhaven.com/license), packed by `tools/bake_walls.py`; `assets/walls.json` names the ones in use and their authors.

- Brick: `red_brick_03`, https://polyhaven.com/a/red_brick_03, CC0.
- Plaster: `white_plaster_02`, https://polyhaven.com/a/white_plaster_02, CC0.
- Boards: `old_planks_02`, https://polyhaven.com/a/old_planks_02, CC0.
- Stone: `stone_brick_wall_001`, https://polyhaven.com/a/stone_brick_wall_001, CC0.
- Slate: `roof_slates_02`, https://polyhaven.com/a/roof_slates_02, CC0.
- Tile: `clay_roof_tiles_02`, https://polyhaven.com/a/clay_roof_tiles_02, CC0.
- Thatch: `thatch_roof_angled`, https://polyhaven.com/a/thatch_roof_angled, CC0.
- Corrugated iron: `corrugated_iron_02`, https://polyhaven.com/a/corrugated_iron_02, CC0.
- Stand-ins if one of these cannot be fetched: `red_bricks_04`, `plastered_wall_02`, `weathered_planks`, `rustic_stone_wall_02`, `roof_slates_03`, `clay_roof_tiles_03`, `reed_roof_04`, `corrugated_iron_03`, each at https://polyhaven.com/a/ followed by its name, CC0.
