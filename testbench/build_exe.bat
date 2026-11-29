@echo off
rem ---------------------------------------------------------------------------
rem Builds DLLTestBench_x64.exe (or _x86.exe) with PyInstaller.
rem Needs Python 3.8+ on THIS PC only; the exe then runs on PCs without Python.
rem   64-bit Python -> DLLTestBench_x64.exe tests the x64 DLLs (LabVIEW 64-bit)
rem   32-bit Python -> DLLTestBench_x86.exe tests the x86 DLLs (LabVIEW 32-bit)
rem Result: testbench\dist\DLLTestBench_<arch>.exe
rem ---------------------------------------------------------------------------
setlocal
cd /d "%~dp0"
rem "build_exe.bat --no-pause" for automatic builds (GitHub Actions).
set PAUSE=pause
if /i "%~1"=="--no-pause" set PAUSE=rem

python --version >nul 2>&1 || (echo Python not found. Install it from python.org with "Add to PATH". & goto :error)
for /f %%b in ('python -c "import struct;print(struct.calcsize('P')*8)"') do set BITS=%%b
if "%BITS%"=="64" (set ARCH=x64) else (set ARCH=x86)
echo Building DLLTestBench_%ARCH%.exe with %BITS%-bit Python...

python -m pip install --quiet --upgrade pyinstaller || goto :error

python -m PyInstaller --noconfirm --clean --onefile --console --name DLLTestBench_%ARCH% ^
  --hidden-import unittest --hidden-import concurrent.futures --hidden-import random ^
  --hidden-import json --hidden-import ctypes --hidden-import math --hidden-import time ^
  --hidden-import argparse --hidden-import collections --hidden-import importlib.util ^
  --add-data "web;testbench/web" ^
  --add-data "stress;testbench/stress" ^
  --add-data "bin;testbench/bin" ^
  --add-data "..\LVActuator\tests\test_api.py;LVActuator/tests" ^
  --add-data "..\LVDrive\tests\test_api.py;LVDrive/tests" ^
  --add-data "..\LVRigCalc\tests\test_api.py;LVRigCalc/tests" ^
  --add-data "..\LVRigCalc\tools\lvrigcalc_dll.py;LVRigCalc/tools" ^
  --add-data "..\LVRgs\tests\test_api.py;LVRgs/tests" ^
  --add-data "..\LVRgs\tools\lvrgs_dll.py;LVRgs/tools" ^
  --add-data "..\LVFilter_V2\tests\test_api.py;LVFilter_V2/tests" ^
  --add-data "..\LVActuator\simulator\simulator.py;LVActuator/simulator" ^
  --add-data "..\LVActuator\simulator\plant.py;LVActuator/simulator" ^
  --add-data "..\LVActuator\simulator\lvactuator_dll.py;LVActuator/simulator" ^
  --add-data "..\LVActuator\simulator\server.py;LVActuator/simulator" ^
  --add-data "..\LVActuator\simulator\web;LVActuator/simulator/web" ^
  server.py || goto :error

echo.
echo Done: %~dp0dist\DLLTestBench_%ARCH%.exe
echo Copy it to any PC and double-click it; the browser opens http://localhost:8765
echo To test newer DLLs, put them in a "bin\windows-%ARCH%" folder next to the exe.
%PAUSE%
exit /b 0

:error
echo.
echo Build FAILED (see the messages above).
%PAUSE%
exit /b 1
