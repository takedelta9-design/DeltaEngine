@echo off
rem Builds the current source if anything changed, then opens the endless world with the playable character + interactive ragdoll.
rem WASD: move | Shift: run | X: walk/jog | Space: jump/leap over/climb | H: hop | C: crouch | Tab or I: inventory | M: map of the world and its people | E: talk/open/take/use/hold on | G: put down | F: other hand | V: look through the bag
rem Left mouse: shove | Right mouse: fighting stance + strafe | F4: walk/fly | F3: animation overlay | Esc: pause (settings, controls, quit) | F1: debug sliders and frame times | arrow keys: sun
rem N: balance shove | U: hard knockdown | P: spawn NPC | O: clear NPCs | L: bird flock | F11: full screen | J: emote | K: fall | T: toggle ragdoll | B: mannequin | R: reset
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
    echo.
    echo Rust is not installed, or this window does not know of it yet.
    echo Install it from https://rustup.rs, then run this file again.
    pause
    exit /b 1
)
cargo build --release
if errorlevel 1 (
    echo.
    echo Build failed. If the engine is already open, close it and try again.
    pause
    exit /b 1
)
set TREEWORLD_NO_CONSOLE=1
start "" /D "%~dp0" "%~dp0target\release\treeworld.exe" fly
exit /b 0
