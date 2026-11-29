@echo off
rem DLL test bench (Windows). Needs Python 3.8+ (python.org). 64-bit Python tests the x64 DLLs,
rem 32-bit Python the x86 DLLs (same as LabVIEW 64 / 32-bit).
cd /d "%~dp0"
start "" http://localhost:8765
python server.py
pause
