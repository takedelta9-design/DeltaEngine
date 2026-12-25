@echo off
rem Builds the current source if anything changed, then opens the character creator. It can run alongside the game world.
rem Grab the body and pull to shape it. Drag beside the body to turn, wheel comes closer, right drag up and down, middle drag moves the lamp.
rem The panel has a page for body, face, hands, feet, skin and pose. Click a number to type it, double-click a name (or right-click) to reset it, Shift: small steps, Ctrl+F: find.
rem Ctrl+Z / Ctrl+Y undo and redo, C films by itself, F opens the lens, R random, M mix parts, 1-6 moves, F5 save, F9 load, Tab panel, Esc back from hair, then quits.
rem H hair creator: pick a brush and draw on the hair (Shift: the opposite, Ctrl+wheel: brush size). P grab points, V views, E both sides.
rem T the board: draw pieces of clothing flat beside the person, on their own outline, and see them as cloth. S sews two edges together. Every change is saved in patterns\.
rem G walk the person around: WASD, mouse looks, Shift sprint, X walk or run, Q face the camera, V path on the floor, G or Esc back.
rem   While walking: E takes the thing with the ring, puts it down again where the camera points, opens the door. Space jumps, also up onto things.
rem   C crouches and stands up again.
rem   B shows a plain doll instead of the person. The room has a table, shelves, stairs, ledges of 0.55 / 1.05 / 1.95 m, a wall, a beam to creep under and a door.
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
    echo.
    echo Rust is not installed, or this window does not know of it yet.
    echo Install it from https://rustup.rs, then run this file again.
    pause
    exit /b 1
)
cargo build --release --features studio --bin treeworld-studio
if errorlevel 1 (
    echo.
    echo Build failed. If the creator is already open, close it and try again.
    pause
    exit /b 1
)
target\release\treeworld-studio.exe creator --w 1600 --h 900
if errorlevel 1 pause
