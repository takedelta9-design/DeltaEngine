# Treeworld character workshop

Open `creator.bat` in the project folder. The studio builds to a separate executable so the game world can stay open. Existing character recipes are read from `characters/last.txt` with **F9**. **F5** replaces that file with the current character: new games begin with it, and the saved game you played last (or are playing) takes it on the next time it is loaded. Other saved games keep theirs. Undo and redo with **Ctrl+Z** and **Ctrl+Y**. Right-click a slider for its default.

## Body and hair

In **Whole** or **Torso**, open **Anatomy** to adjust **bust size**, **firmness** and **bust height**. Height uses the existing chest movement slider. A positive value raises the bust. Size has a smaller effect on vertical position now, so saved characters near the upper end of the size range will fit differently.

**Anatomy** also changes the underlying mesh at the collarbones, shoulder blades, back, abdomen, arms, knees and calves. **Skin detail** adjusts pores, freckles, flush, sheen, veins, sun exposure, fine lines and body hair. Use the face view or zoom in to see subtle surface changes. The original body measurements and individual part controls follow those sections.

**H** opens the groom editor. Strand finish changes roots, highlights, flyaways and variation within locks. Hair motion has gravity, style hold and breeze. The weight control in the style settings shapes the resting haircut. Hair motion controls how it follows the head. Loose hair uses 17 points per guide, anchored roots, damped rotation and contact with simplified head and shoulder shapes. The in-place run preview uses the recorded running speed for airflow. To test a real change of direction, press **G** and turn while running. A tighter style hold settles faster. Check hair in motion with a walk, twist or hop.

## Batch work

There are no clothes at the moment (see ENGINE.md). These examples run in PowerShell from the project directory. The video command uses FFmpeg.

```powershell
cargo build --release --features studio --bin treeworld-studio
$studio = '.\target\release\treeworld-studio.exe'
& $studio creator still out/look.png --person characters/last.txt
& $studio creator video out/walk.mp4 --move 1 --turn 30 --secs 4
cargo test --release
```
