@echo off
rem Double-click to see the pad window for action RPGs.
set SECONDS=%~1
if "%SECONDS%"=="" set SECONDS=120
"%~dp0..\..\target\x86_64-pc-windows-msvc\release\padpilot.exe" pad %SECONDS%
pause
