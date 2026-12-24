@echo off
rem Makes the people of the game out of Humanoit, on this computer. Run it once, before start.bat or creator.bat.
rem   humanoit.bat        fetches Humanoit, asks you to accept the terms of its people, makes bodies, skins, eyes and clothes, puts them into assets\humans and assets\clothes
rem   humanoit.bat clothes   makes only the clothes (after the people were made once)
rem   humanoit.bat back   brings the earlier people back (for a version of the game from before this)
rem Needs Node 22 or newer (https://nodejs.org), Git and Chrome or Edge. Your earlier people are kept in backup\people-before-humanoit.
cd /d "%~dp0"
where node >nul 2>nul
if errorlevel 1 (
    echo.
    echo Node is not installed. Install it from https://nodejs.org ^(22 or newer^), then run this file again.
    pause
    exit /b 1
)
node tools\humanoit\setup.mjs %*
pause
