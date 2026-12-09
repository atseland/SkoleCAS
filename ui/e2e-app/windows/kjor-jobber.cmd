@echo off
rem Startes med dobbeltklikk i Shared i VM-en (skrivebordsokta). Se runner.ps1.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0runner.ps1"
pause
