# Far field: Voxel Space, reinvented (plan)

Decisions (from the user):
- World: procedural and infinite, so the far field is generated on the GPU from the same noise as the near field. No finite map to stream.
- Camera: free-flying (any pitch and roll). Ground-walk views are not the target for now.
- Layers: real octahedral impostors at medium to far range; a VoxelSpace-style heightfield march at super far; the two are blended.

## Layers by distance
| range | representation |
|---|---|
| < 26 m | real meshes (done) |
| 26 m to ~6 km | GPU-culled octahedral impostors (done) |
| ~3 km to infinity | canopy heightfield march (new) |
The impostor layer fades out over ~3-6 km while the march fades in, the same dither/depth-aware idea as the mesh/impostor hand-over.

## What gets built
1. Canopy field: a function (not a stored map) giving ground height, canopy top height, canopy colour (sun-independent albedo) and canopy density at any (x, z), from the same noise as `terrain_h`/`forest_mask`. Cached as a mip pyramid of tiles around the camera, re-centred as it moves, so there is no map size limit.
2. Max-height mips for empty-space skipping (replaces VoxelSpace's fixed growing step with a safe hierarchical one). Per-pixel march in a fullscreen compute/fragment pass, front to back, early-out on a per-column horizon.
3. Shading at range: normals from the height gradient, sun visibility from a horizon march on the same field (cheap on a heightfield), aerial perspective (existing), canopy colour modulated by view-dependent octahedral samples so crowns do not look baked.
4. Blend: the march writes colour and depth; impostors and terrain depth-test against it, and a depth-aware fade covers the overlap band.

## First prototype (the risky parts first)
- A: march only, flying over an infinite procedural forest, to see how the canopy sheet reads at 3-50 km.
- B: the seam: impostor to march blend in the overlap band, measured with the dolly/popscan tools already in `main.rs`.
- C: float precision at 100 km+ (camera-relative coordinates), and cost per frame.

## Known limits
- One canopy height per cell: no overhangs or trunks from below; fine for the far field, which is why impostors own the middle.
- Thin gaps and tree edges alias in a march; needs cone/interval stepping and the mip pyramid.
- Dynamic world edits mean rebuilding tiles.

## Prototype results (seam)
- Far layer built: canopy map baked from the 3.27M instances (11 ms), max-height mip pyramid, hierarchical march (far.wgsl), impostors dither out over 2.7-5 km and are culled beyond. `FAR=0` turns it off, `FAR_DEBUG=1` tints the march pink, `FAR_S0/FAR_S1` move the band.
- Cost: altitude frames 35 ms -> 9 ms; impostors drawn 3.2M -> 0 beyond 5 km altitude.
- Seam: pop detector max 1.08x baseline across the band (same as impostors only); mean colour within ~7%.
- First attempt (non-hierarchical march, 64 MB random reads) hung the GPU: the pyramid is required, not optional.
- Fog removed on request (fogged() is a pass-through). It exposed a brightness step between shadow cascades: fine cascades resolve crown-on-crown shadow, the coarse one cannot. Not yet fixed.
- Map is still the finite 18.4 km world; infinite needs tiled canopy generation (next).
