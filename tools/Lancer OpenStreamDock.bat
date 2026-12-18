@echo off
rem Launches OpenStreamDock in development mode (compiles what changed, then opens the window).
rem Logs: %TEMP%\osd-dev.log
cd /d "%~dp0.."
tasklist /FI "IMAGENAME eq opendeck.exe" 2>nul | find /I "opendeck.exe" >nul
if %ERRORLEVEL%==0 (
  echo OpenStreamDock is already running.
  exit /b 0
)
start "OpenStreamDock (dev)" /min cmd /c "npx tauri dev --config "{\"build\":{\"beforeDevCommand\":\"npx vite dev\"}}" > "%TEMP%\osd-dev.log" 2>&1"
