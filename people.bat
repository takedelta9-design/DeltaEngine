@echo off
rem Opens the people of the newest world in the browser: everybody who lived there in 300 years, with family and life.
cd /d "%~dp0"
for /f "delims=" %%w in ('dir /b /ad /o-d worlds') do if exist "worlds\%%w\people.html" (
    start "" "%~dp0worlds\%%w\people.html"
    exit /b 0
)
if exist "assets\world\42\people.html" (
    start "" "%~dp0assets\world\42\people.html"
    exit /b 0
)
echo No world has people yet. Make a new one: start.bat, New world.
pause
