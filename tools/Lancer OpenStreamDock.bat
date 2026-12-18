@echo off
rem Launches OpenStreamDock in development mode (compiles what changed, then opens the window).
rem Works from any place (the Desktop shortcut copy calls this file). Logs: %TEMP%\osd-dev.log
cd /d "%~dp0.."
where npx >nul 2>&1
if errorlevel 1 (
  echo Node.js ^(npx^) was not found in PATH. Install Node.js or open Laragon's terminal first.
  pause
  exit /b 1
)
tasklist /FI "IMAGENAME eq opendeck.exe" 2>nul | find /I "opendeck.exe" >nul
if %ERRORLEVEL%==0 (
  echo OpenStreamDock is already running.
  timeout /t 3 >nul
  exit /b 0
)
start "OpenStreamDock (dev)" /min cmd /c "npx tauri dev --config "{\"build\":{\"beforeDevCommand\":\"npx vite dev\"}}" > "%TEMP%\osd-dev.log" 2>&1"
