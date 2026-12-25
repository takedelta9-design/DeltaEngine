@echo off
rem What a picture costs on this computer, for one player and for two: in a street by day and by night, from above, without FSR, three kilometres apart.
rem It takes about five minutes, ends by itself and writes out\speed.txt. The game must be closed. It uses the settings of the game
rem (light by rays, FSR, textures, how much is really drawn) at 1920 x 1080; another size: speed.bat --w 2560 --h 1440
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
"%~dp0target\release\treeworld.exe" speed %*
echo.
pause
