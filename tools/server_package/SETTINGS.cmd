@echo off
setlocal
cd /d "%~dp0"
title Silver's Multiplayer Mod server
set PYTHONDONTWRITEBYTECODE=1
set PYTHONUTF8=1
app\python\python.exe -s app\repo\tools\x4ls.py server-start --settings
pause
