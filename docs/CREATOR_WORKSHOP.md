# Treeworld character workshop

Open `creator.bat` in the project folder. The studio builds to a separate executable so the game world can stay open. Existing character recipes are read from `characters/last.txt` with **F9**. **F5** replaces that file with the current character: new games begin with it, and the saved game you played last (or are playing) takes it on the next time it is loaded. Other saved games keep theirs. Undo and redo with **Ctrl+Z** and **Ctrl+Y**. Right-click a slider for its default.

## Body and hair

In **Whole** or **Torso**, open **Anatomy** to adjust **bust size**, **firmness** and **bust height**. Height uses the existing chest movement slider. A positive value raises the bust. Size has a smaller effect on vertical position now, so saved characters near the upper end of the size range will fit differently. Clothing refits as you edit.

**Anatomy** also changes the underlying mesh at the collarbones, shoulder blades, back, abdomen, arms, knees and calves. **Skin detail** adjusts pores, freckles, flush, sheen, veins, sun exposure, fine lines and body hair. Use the face view or zoom in to see subtle surface changes. The original body measurements and individual part controls follow those sections.

**H** opens the groom editor. Strand finish changes roots, highlights, flyaways and variation within locks. Hair motion has gravity, style hold and breeze. The weight control in the style settings shapes the resting haircut. Hair motion controls how it follows the head. Loose hair uses 17 points per guide, anchored roots, damped rotation and contact with simplified head, shoulder and upper garment shapes. The in-place run preview uses the recorded running speed for airflow. To test a real change of direction, press **G** and turn while running. A tighter style hold settles faster. Check hair in motion with a walk, twist or hop.

## Build an outfit

1. Press **T** while editing. Pick **Top**, **Bottom** or **Outerwear**. Select a starting cut on **Pattern**. Clicking the pattern again restores its original values. **Remove** clears only the current layer.
2. Change length, sleeves, fit and neckline or rise. Use **Shape** to add width at five heights. Tops also have sleeve puff and cuff controls. Long tops have a separate skirt spread. The measurement list and tape overlay refer to the body in its rest pose.
3. In **Fabric**, choose cotton, linen, silk, denim, wool or leather. Select a print, adjust its scale and strength, then set base and accent dyes. **Details** controls the front fastening, edge binding, topstitch and pockets. These are surface details. The fit, flare, pleats, creases and hem change the geometry.
4. Play a motion and adjust **Drape & motion** on the Pattern tab. Creases add volume along seams and let fabric bunch where the pose compresses it. One g is normal gravity. Swing sets the travel of the free sections. Bend stiffness limits how far linked segments flex. Damping controls settling. The breeze in Hair motion also affects fabric. **No swing** follows the pose with secondary motion disabled. **Refit** clears accumulated motion.
5. **Stretch** shows the most stretched adjacent edge at each point, from teal at zero extension to red at 20% or more. **Check fit** estimates cloth points inside the body and nearby skin points outside the cloth. Open edges and covered skin can register. Check problem areas from the side and back. Try more ease, a wider silhouette or less swing.
6. **Library** saves a piece or an outfit to `characters/wardrobe` with a new number each time. A `.garment` replaces its recorded layer. An `.outfit` replaces all three layers. Click a filename to wear it. Files can be renamed in Explorer while keeping their extension. Click **Refresh library** to see changes.

Try **Marina** for a swinging skirt, **Mulberry** for a joined dress, **Field jacket** for three layers and **Argyle** for knitwear. The **Indigo overshirt** can go over a saved look.

## Export and batch work

**Export OBJ** writes a new folder under `characters/wardrobe/exports`. Keep the OBJ, MTL and PNG atlases together. Mesh coordinates are metres, Y up. A quad has its own padded UV island. Fabric colour, print and trim are baked into the atlases. The mesh is static in the fitted rest pose. Lighting, motion constraints, skeleton and the studio's procedural material response stay in Treeworld. Use the included `design.outfit` to continue editing on another character.

These examples run in PowerShell from the project directory. Use an empty or new export folder. The video command uses FFmpeg.

```powershell
cargo build --release --features studio --bin treeworld-studio
$studio = '.\target\release\treeworld-studio.exe'
& $studio creator still out/look.png --person characters/last.txt --outfit characters/wardrobe/Marina.outfit --panel shape --export out/look-mesh
& $studio creator video out/walk.mp4 --outfit characters/wardrobe/Marina.outfit --move 1 --turn 30 --secs 4
& $studio creator cloth
cargo test --release
```

The wardrobe file contains one line per layer. Each begins with `cloth.top`, `cloth.bottom` or `cloth.outer`, a space, the pattern name with spaces changed to underscores, then optional semicolon-separated parameters. Unspecified values use the template defaults. The original eight parameters are followed by the 16 design controls, eight profile values and three motion values. The order is defined in `src/tailoring.rs`. Values are normalized to 0–1. The active runtime uses linked segments, approximate body and layer collisions, and a moving envelope around both legs. Very tight layers and extreme poses may still intersect. The workshop builds wearable game meshes from the included cuts, without production sewing patterns or arbitrary mesh import.
