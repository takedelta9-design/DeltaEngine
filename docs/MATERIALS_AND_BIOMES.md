# Materials and biomes: catalog and plan

Prep for the world / map-generation overhaul. Written by the prep pass; no game code was touched.
Whoever implements this: `common.wgsl` was being edited by someone else while this was written (it already has `pv(P_...)` world parameters, an atmosphere, and `tree_dens`), so re-read the live code before wiring anything.

## 1. Where everything is

| What | Path |
|---|---|
| Extracted materials (40 folders + the original zips) | `D:\Dev\test\terrrainmaterials\<name>-pbr-2k\` and `<name>-pbr-2k.zip` |
| Contact sheet of all 40 albedos (for a quick look) | `D:\Dev\test\materials_sheet.png` |
| Raw machine-readable catalog (mean colour, roughness, relief, size per material) | `D:\Dev\test\materials_raw.json` |
| Original downloads (untouched) | `C:\Users\taked\Downloads\*-pbr-2k.zip` |

The `terrrainmaterials` folder in the project was empty when I started. The 40 zips were in Downloads (added 16:49-16:50 today), so I copied them into it and extracted each into its own folder next to its zip. Originals in Downloads were left alone.

Licence: CC0 1.0 (ambientCG ids, redistributed by Meshy). No attribution needed, commercial use fine. Each folder has a `LICENSE.txt`.

## 2. Format facts that matter for the shader

- Every folder holds JPGs named `<name>_2k_<map>.jpg`. Maps: `color` (albedo, sRGB), `normalgl` (OpenGL convention, +Y up: do not flip green for wgpu/GL-style tangent space; flip it only if the shader assumes DirectX), `roughness`, `displacement` (height, 8-bit grey; use for height-based blending and optional parallax), `ambientocclusion` (on 30 of the 40, see catalog).
- No metalness maps: all ground, so metallic = 0.
- 37 are 2048x2048. Three are 2048x1024 (non-square): `dry-stony-forest-path-ground`, `loose-rocky-dirt-ground`, `yellow-sandy-ground`. Resize to 2048x2048 for a texture array (stretch is acceptable for dirt), or tile them 1x2 and mirror.
- Tileability: a seam test (edge difference vs. neighbouring-pixel difference) puts almost all of them near 1.0, i.e. seamless. The sand-ripple set is higher (`wind-rippled-desert-sand` 1.77, `windblown-beige-sand` 1.47, `wavy-sandy-ground` 1.42, `deep-wavy-desert-sand` 1.35, `fine-wavy-desert-sand` 1.30). That is probably the long low-frequency ripple, but eyeball these before relying on them.
- The 10 materials with no AO map: `black-volcanic-sand`, `clay-soil`, `coarse-beach-sand-with-shells`, `cracked-dry-mud`, `dark-forest-humus`, `muddy-puddle`, `packed-earth`, `red-clay-soil`, `tire-rutted-mud`, `wet-mud-with-puddles`. For these, bake AO from the displacement map or leave it at 1.
- Suggested GPU packing (3 textures per material): albedo (BC7, sRGB), normal xy (BC5, rebuild z), and one packed texture with R = roughness, G = AO, B = height (BC7 or BC4 channels). 2048x2048 BC7 with mips is about 5.6 MB per texture, so 16 materials x 3 textures is roughly 270 MB. Plenty of headroom (the impostor atlases already take 364 MB). A `texture_2d_array` indexed by material id is the natural fit.

## 3. Catalog (all 40)

Columns: ambientCG id (blank = not from the numbered library), size, maps (`C` colour, `N` normal GL, `R` roughness, `D` displacement, `AO`), mean albedo colour, mean roughness, relief (std-dev of the height map; higher = bumpier, so more worth doing parallax/height-blend on).

| Material | Id | Size | Maps | Mean colour | Rough | Relief |
|---|---|---|---|---|---|---|
| black-volcanic-sand | | 2048² | C N R D | #3e3a3d | 0.75 | 0.21 |
| brown-soil | Ground103 | 2048² | C N R D AO | #7a6851 | 0.66 | 0.12 |
| clay-soil | | 2048² | C N R D | #9e6049 | 0.85 | 0.21 |
| coarse-beach-sand-with-shells | | 2048² | C N R D | #c0ad9d | 0.85 | 0.21 |
| cracked-dry-mud | | 2048² | C N R D | #938883 | 0.91 | 0.23 |
| dark-forest-humus | | 2048² | C N R D | #352825 | 0.90 | 0.19 |
| dark-rocky-soil | Ground110 | 2048² | C N R D AO | #635a4f | 0.54 | 0.11 |
| deep-wavy-desert-sand | Ground098 | 2048² | C N R D AO | #c09e76 | 0.65 | 0.21 |
| dried-mud | Ground109 | 2048² | C N R D AO | #7d6e54 | 0.68 | 0.07 |
| dry-compressed-dirt | Ground102 | 2048² | C N R D AO | #90794c | 0.57 | 0.04 |
| dry-crumbly-dirt | Ground104 | 2048² | C N R D AO | #826c43 | 0.65 | 0.15 |
| dry-eroded-ground | Ground105 | 2048² | C N R D AO | #80673e | 0.53 | 0.13 |
| dry-gravel-dirt | Ground079S | 2048² | C N R D AO | #b39771 | 0.52 | 0.06 |
| dry-rocky-forest-dirt | Ground067 | 2048² | C N R D AO | #7a6043 | 0.62 | 0.10 |
| dry-sandy-ground | Ground088 | 2048² | C N R D AO | #94805e | 0.60 | 0.05 |
| dry-stony-forest-path-ground | Ground078 | 2048x1024 | C N R D AO | #967146 | 0.57 | 0.10 |
| dry-yellow-dirt | Ground087 | 2048² | C N R D AO | #be995b | 0.69 | 0.10 |
| dusty-pebble-ground | Ground107 | 2048² | C N R D AO | #907c69 | 0.61 | 0.14 |
| fine-grey-gravel-ground | Ground091 | 2048² | C N R D AO | #b2a48f | 0.54 | 0.06 |
| fine-wavy-desert-sand | Ground096B | 2048² | C N R D AO | #e0cdaf | 0.70 | 0.16 |
| footprinted-sandy-ground | Ground080 | 2048² | C N R D AO | #b49e70 | 0.66 | 0.13 |
| gravelly-dirt | Ground108 | 2048² | C N R D AO | #786a54 | 0.52 | 0.10 |
| loose-rocky-dirt-ground | Ground081 | 2048x1024 | C N R D AO | #948761 | 0.57 | 0.10 |
| mossy-pine-needle-forest-ground | Ground086 | 2048² | C N R D AO | #7d673e | 0.55 | 0.09 |
| muddy-ground | Ground112 | 2048² | C N R D AO | #756756 | 0.50 | 0.09 |
| muddy-puddle | | 2048² | C N R D | #816656 | 0.30 | 0.24 |
| packed-earth | | 2048² | C N R D | #bd9b7f | 0.90 | 0.19 |
| patchy-grass-and-dirt | Ground037 | 2048² | C N R D AO | #989257 | 0.46 | 0.05 |
| pitted-sandy-ground | Ground054 | 2048² | C N R D AO | #9b8a6d | 0.67 | 0.10 |
| red-clay-soil | | 2048² | C N R D | #c0633d | 0.90 | 0.21 |
| red-rubble-ground | Ground111 | 2048² | C N R D AO | #917862 | 0.74 | 0.06 |
| rich-brown-soil | Ground048 | 2048² | C N R D AO | #533e33 | 0.67 | 0.09 |
| rocky-forest-dirt | Ground085 | 2048² | C N R D AO | #7a6246 | 0.57 | 0.08 |
| tire-rutted-mud | | 2048² | C N R D | #614940 | 0.60 | 0.21 |
| trodden-dirt | Ground106 | 2048² | C N R D AO | #756147 | 0.64 | 0.07 |
| wavy-sandy-ground | Ground095A | 2048² | C N R D AO | #897360 | 0.49 | 0.18 |
| wet-mud-with-puddles | | 2048² | C N R D | #5a4c4c | 0.35 | 0.21 |
| wind-rippled-desert-sand | Ground097 | 2048² | C N R D AO | #c2a077 | 0.65 | 0.18 |
| windblown-beige-sand | Ground093C | 2048² | C N R D AO | #cbb893 | 0.59 | 0.14 |
| yellow-sandy-ground | Ground090 | 2048x1024 | C N R D AO | #be955c | 0.58 | 0.11 |

## 4. Catalog grouped by terrain type

Everything here is a ground/soil/sand surface. There is no grass-only, no bare rock face, no snow, and no leaf-litter set. Those gaps are listed in section 5 and must be handled some other way.

**Forest floor (humus, needles, leaf-mould, shaded soil)**
- `dark-forest-humus` (very dark, near black-brown, rough 0.9): the deep-forest floor under dense canopy.
- `mossy-pine-needle-forest-ground` (olive-brown with green moss patches): conifer / damp forest floor. The only forest material with green in it.
- `rich-brown-soil` (dark brown, fine, smooth): loam under mixed forest and meadow edges.
- `dry-stony-forest-path-ground`, `rocky-forest-dirt`, `dry-rocky-forest-dirt` (brown with stones): forest floor on slopes and ridges, where the soil is thin.
- `brown-soil` (mid brown, a few green flecks): the general-purpose loam.

**Grass / meadow**
- `patchy-grass-and-dirt` (green moss/grass on tan dirt): the only green ground. Use it for meadows and clearings, and as the base under the lighter forest. Its green is quite saturated; tint-match it to the canopy palette.
- Anything else for grass is a gap (see section 5).

**Dry dirt / steppe / savanna / hardpan**
- `dry-yellow-dirt`, `yellow-sandy-ground`, `dry-sandy-ground`, `dry-compressed-dirt`, `dry-crumbly-dirt`, `dry-eroded-ground`, `trodden-dirt`, `packed-earth`.
- Warm tan to ochre. `dry-compressed-dirt` and `trodden-dirt` are the flattest (relief 0.04-0.07): good as paths and animal trails. `dry-crumbly-dirt` and `dry-eroded-ground` have black specks and clods, so they suit dry slopes and cut banks.

**Gravel / pebbles / scree / rocky ground**
- `dry-gravel-dirt`, `fine-grey-gravel-ground` (pale, fine, low relief): river bars, lake shores, dry washes.
- `dusty-pebble-ground`, `gravelly-dirt`, `dark-rocky-soil`, `loose-rocky-dirt-ground` (stones in soil, rougher 0.5-0.6): rocky hillsides, talus, the ground below cliffs.
- `red-rubble-ground` (reddish-brown broken stone): badlands, red mesas. `dark-rocky-soil` (dark grey, large chips) is the best low-slope "rock" stand-in; there is no true rock-face material.

**Sand**
- Beach / shore: `coarse-beach-sand-with-shells` (pale, shelly, rough 0.85), `windblown-beige-sand`, `fine-wavy-desert-sand`.
- Desert dunes: `deep-wavy-desert-sand`, `wind-rippled-desert-sand`, `wavy-sandy-ground`, `fine-wavy-desert-sand`.
- Sandy soil / dry sandy ground: `pitted-sandy-ground`, `footprinted-sandy-ground`, `dry-sandy-ground`, `yellow-sandy-ground`.
- Volcanic: `black-volcanic-sand` (near black, 0.75): volcanic coasts, ash plains, lava-field edges.

**Mud / wetland / flooded**
- `muddy-ground` (wet grey-brown, glossy 0.5), `wet-mud-with-puddles` (rough 0.35 and darker), `muddy-puddle` (rough 0.30, the shiniest, with standing water in the map), `tire-rutted-mud` (churned, dark), `dried-mud`, `cracked-dry-mud` (polygonal cracks, pale grey).
- Marsh and river-bank: the wet ones. Drought flats and dried lake beds: the cracked ones. `tire-rutted-mud` suits only worked / trampled ground (roads, animal crossings).

**Clay / red earth**
- `clay-soil` (terracotta, #9e6049), `red-clay-soil` (strong orange-red, #c0633d). Both are very saturated: use sparingly (clay banks along rivers, red-earth outcrops, mesa tops), always blended with a neutral soil so they read as a patch and not a flood.

## 5. Gaps in the set (decide how to fill them)

1. **Rock face / cliff / boulder.** None. Steep slopes need a rock material. Options: use `dark-rocky-soil` + `loose-rocky-dirt-ground` with a strong normal/height contrast; or download a CC0 rock set (ambientCG "Rock0xx" are the same family); or triplanar-project a procedural noise rock.
2. **Snow / ice.** None. Needed for mountains above the tree line (`P_TREE_LINE`, mountains up to ~1250 m high in `terrain_h`). A white albedo with low roughness is cheap: a procedural blend (snow = high altitude AND slope < threshold) with noise-broken edges works without a texture, or grab a CC0 snow set.
3. **Real grass / meadow.** `patchy-grass-and-dirt` is the only green. Grass blades/cards on top, or a flat tint of the ground texture toward green by a meadow mask, would help.
4. **Leaf litter / fallen needles in several colours.** `mossy-pine-needle-forest-ground` and `dark-forest-humus` cover it partly.
5. **Wet sand / shoreline darkening.** Make this procedural: darken albedo and lower roughness within about 1.5 m above the water line.
6. **Water.** Not in the set; the current water is shaded in `terrain.wgsl`. Keep it.

## 6. The plan: biomes, materials, blending

### 6.1 What the current world has (from `common.wgsl`)

- `terrain_h(p)`: three fbm bands (continental `c`, hills `a`, detail `b`) plus optional ridged mountains; `h - P_SEA_LEVEL`. Water is where `h < 0`.
- `forest_mask(p)`: one fbm at ~700 m wavelength, controlled by `P_FOREST_COVER`.
- `tree_dens(p, y, slope)`: forest mask x slope fade x tree line fade x above-water test.
- Ground colour in `terrain.wgsl` is a flat procedural blend of two greens, dirt patches, rock-by-slope and snow-by-altitude. There is no texture sampling. All of that is to be replaced by the material system below.

### 6.2 Inputs the biome system should use

Per-world-point inputs, all cheap and deterministic from position (the world is infinite and streamed, so no baked global maps):

- **Elevation** above sea level `y`.
- **Slope** from the height gradient (already computed in `gen.wgsl`).
- **Moisture** (new): a low-frequency fbm, plus a bonus near water (distance to sea/lake level, approximated by `y` being small) and in valleys.
- **Temperature** (new): a low-frequency fbm, minus a lapse rate per metre of elevation (colder as you climb).
- **Local noise** at two scales (about 30 m and 3 m) to break up borders and drive patchiness.

Biome = a function of (moisture, temperature, elevation, slope). Keep it to a small lookup so it is the same in the generator, the far-field passes, and the ground shader.

### 6.3 Biomes (suggested set of 9)

| Biome | Where (rule of thumb) | Trees | Main ground | Secondary / patches |
|---|---|---|---|---|
| **Temperate broadleaf forest** (default) | mid moisture, mid temp, low-mid elevation | dense (the current look) | `rich-brown-soil`, `brown-soil` | `dark-forest-humus` under dense canopy; `patchy-grass-and-dirt` in clearings; `rocky-forest-dirt` on slopes |
| **Conifer / mossy forest** | wetter and cooler, or higher elevation | dense | `mossy-pine-needle-forest-ground` | `dark-forest-humus`, `dry-stony-forest-path-ground` |
| **Meadow / grassland** | mid moisture, low forest mask | sparse | `patchy-grass-and-dirt` | `brown-soil`, `trodden-dirt` along trails |
| **Dry woodland / savanna** | low moisture, warm | sparse | `dry-yellow-dirt`, `dry-crumbly-dirt` | `dry-eroded-ground`, `dry-sandy-ground`, `trodden-dirt` |
| **Badlands / red desert** | very dry, hot, hilly | very sparse / none | `red-rubble-ground`, `red-clay-soil` | `dry-eroded-ground`, `clay-soil`, `cracked-dry-mud` in hollows |
| **Sand desert** | very dry, hot, flat | none | `wind-rippled-desert-sand`, `deep-wavy-desert-sand` | `fine-wavy-desert-sand`, `windblown-beige-sand`, `dry-sandy-ground` at edges |
| **Wetland / marsh** | high moisture, low and flat, near sea level | sparse, wet-tolerant | `muddy-ground`, `wet-mud-with-puddles` | `muddy-puddle` in the lowest cells, `dark-forest-humus` |
| **Shore (beach / gravel bar)** | band around sea level and lakes (within a few metres of `y = 0`) | none | `coarse-beach-sand-with-shells`, `windblown-beige-sand` | `fine-grey-gravel-ground`, `dry-gravel-dirt` on river/lake bars |
| **Alpine / rocky highland** | high elevation or steep slope, above the tree line | thinning to none | `dark-rocky-soil`, `loose-rocky-dirt-ground`, `gravelly-dirt` | rock face (to source), snow above the snow line |
| **Volcanic** (optional, rare patches) | noise-gated regions | none | `black-volcanic-sand` | `dark-rocky-soil` |

Tree-line / snow-line: keep the existing `P_TREE_LINE` behaviour, and put the snow line about 150-300 m above it.

### 6.4 How materials are chosen and blended

1. **Compute biome weights, not a hard biome id.** For each ground point, evaluate soft weights per biome from (moisture, temperature, elevation) with smoothstep falloffs so neighbouring biomes overlap over hundreds of metres. This gives believable gradients (forest thinning into meadow, meadow into dry steppe) instead of borders.
2. **Each biome owns a small palette of 3-4 materials** (a "primary", "secondary", and "accent") and a few rules that pick among them using local noise at 30 m and 3 m, e.g. in broadleaf forest: primary `rich-brown-soil`, secondary `dark-forest-humus` where forest density is high, accent `patchy-grass-and-dirt` where it is low.
3. **Rule overrides on top (all biomes):**
   - Slope > ~0.5: blend toward rock (`dark-rocky-soil` / `loose-rocky-dirt-ground`; a true rock face once sourced). Slope > ~0.8: full rock.
   - Near water (height within ~1.5 m of 0, or an estimated shoreline): shore materials, darker and glossier for wet sand.
   - Very low and flat: mud / wetland materials.
   - High elevation: alpine rock, then snow, with snow only on low slope.
   - Trails: `trodden-dirt` / `dry-compressed-dirt` along a few noise-lane masks, so there are believable paths for later gameplay.
4. **Height-based blending, not linear mixing.** Each material's displacement map is its height. For two materials A and B with weights wa, wb, pick by `max(ha + wa, hb + wb)` with a small softness band (about 0.1-0.2). This makes grass peek through dirt in the dips and stones stay on top of mud, instead of a smeared cross-fade. Blend at most 4 materials per pixel (the 4 largest weights); stash the weights in a small per-chunk or analytic evaluation.
5. **Break tiling.** 2048 px per tile at a world scale of about 2-4 m per tile (so ~1 mm/px up close) will visibly repeat from the air. Use: (a) two samples at different scales and rotations blended by a noise mask (a standard anti-tiling trick), (b) a low-frequency per-biome colour tint, (c) macro variation from an overlaid very low-frequency noise on albedo (+/- 12 % value). Also give each material its own world-space scale (sand ripples want ~6 m, gravel ~1.5 m, mud ~3 m).
6. **Distance handling (matters in this engine).**
   - Near (0 to ~200 m): full PBR with normal + roughness + AO, optional parallax or tessellated displacement for the highest-relief ones (relief > 0.15: sands, clays, mud).
   - Mid (200 m to ~3 km): albedo + roughness only, normals faded out, textures mip-biased so noise does not shimmer; sample the single dominant material.
   - Far (the existing far-field passes in `far.wgsl` / `finf.wgsl`): they currently shade canopy only and discard bare ground to the terrain mesh. Give the terrain mesh a per-vertex or analytic "average biome colour" (the precomputed mean colours in section 3 are exactly this) so distant ground, plus forest canopy tint, match what you see up close. This is what keeps the far horizon the same colour as the near field.
7. **Match the canopy.** Ground palette brightness under forest should stay dark (the current code uses a constant ~0.55 shade under canopy). With real textured soil, keep the ground ambient-occluded under tree crowns using the existing canopy map so the floor does not glow.

### 6.5 Suggested first-pass material budget (16 materials)

To keep memory and shader cost sane, start with these and add later:

1. `brown-soil` 2. `rich-brown-soil` 3. `dark-forest-humus` 4. `mossy-pine-needle-forest-ground`
5. `patchy-grass-and-dirt` 6. `dry-yellow-dirt` 7. `dry-eroded-ground` 8. `trodden-dirt`
9. `gravelly-dirt` 10. `dark-rocky-soil` 11. `red-rubble-ground` 12. `wind-rippled-desert-sand`
13. `coarse-beach-sand-with-shells` 14. `fine-grey-gravel-ground` 15. `muddy-ground` 16. `wet-mud-with-puddles`

Plus procedural: snow (altitude/slope), wet-sand darkening, and a rock-face placeholder until a real one is sourced. The rest (volcanic, clay, cracked mud, other sands) are second-wave biomes.

### 6.6 Order of work (suggestion for the implementer)

1. Replace the flat ground colour in `terrain.wgsl` with a single textured material (e.g. `brown-soil`) to prove the pipeline: texture array upload, sRGB/normal handling, UV from world xz, anti-tiling.
2. Add moisture and temperature noise, the biome weight function, and the palette tables; render a debug view of biome weights.
3. Add slope / shore / altitude overrides and height-based blending.
4. Hook trees to the same biome weights (density, species mix) so a forest never sits on a desert material.
5. Feed the average colours into the far field and terrain mesh so distance matches.
6. Source the missing rock-face and snow materials.

## 7. Tree-related files (location and contents only; not redesigned)

Tree generator project: `D:\Dev\test\treegen` (Rust). Source: `src\main.rs` (generator, mesher, GLB export), `src\impostor.rs` (impostor baker). Notes: `D:\Dev\test\RESEARCH.md` (tree-generation research: Weber and Penn, L-systems, space colonization, mesh and leaf approaches) and `treegen\IMPOSTORS.md`. Logs (`*.log`) at the project root.

Outputs under `D:\Dev\test\treegen\out` (868 MB total):

| Folder | What it holds |
|---|---|
| `out\models` (296 MB) | 12 final tree meshes as GLB: `tree_01.glb` to `tree_12.glb` (seeds 1000-1407, about 11-13 m tall, 150k-390k verts each, 14-25 MB each), each with a `_preview.png`, plus `models.txt` (per-tree stats and generation parameters: crown, spread, lobes, lean) and `previews.png`. |
| `out\variations` (45 MB) | 12 rendered variation images plus `sheet.png` and `params.txt` (per-tree height, trunk height, crown, spread, lobes, lean). |
| `out\impostor` (146 MB) | Octahedral impostor atlases in three sizes (`atlas_n8_f256`, `atlas_n12_f192`, `atlas_n16_f160`), each with albedo and normal+depth PNGs and a JSON. |
| `out\world` (352 MB) | The runtime asset set that `treeworld` loads (`ATLAS_DIR`, default `../treegen/out/world`): `meta.json` (6 variants, each with seed, height, centre, radius; grid 12, frame 192 px), per variant `v0..v5_albedo.rgba`, `v0..v5_ndm.rgba` (normal + depth + mask) and `v0..v5_mesh.bin` (close-up mesh), plus `bark_albedo.rgba`, `bark_normal.rgba`, `leaf.rgba`. |
| `out\*.png` | Early review renders (front, back, left, right, high three-quarter, trunk and leaf close-ups, under-canopy, `sheet.png`, `viewer.html`). |

Runtime side in `D:\Dev\test\treeworld`: `src\tree.wgsl` (impostor shading), `src\mesh.wgsl` (close-up mesh trees), `src\shadow.wgsl` + `src\scull.wgsl` (shadow casters), `src\cull.wgsl` (tree culling and near lists), `src\gen.wgsl` / `src\cgen.wgsl` / `src\inf.wgsl` (tree placement and canopy maps), `ENGINE.md`, `VOXEL_PLAN.md`. The open issue "tree shadow LOD mismatch" lives in the shadow casters (always impostor sprites) vs. the near meshes.

Only 6 of the 12 trees are used at runtime (six variants), and all are the same single broadleaf species. For the biome plan: any conifer, dead/dry tree, palm, or shrub species would need to be generated by the tree system. That is Fable's remit.
