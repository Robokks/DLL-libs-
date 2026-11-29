#!/bin/sh
# Linux version of build_exe.bat (same bundle), used to check the frozen app in CI / here.
set -e
cd "$(dirname "$0")"
python3 -m pip install --quiet pyinstaller
python3 -m PyInstaller --noconfirm --clean --onefile --console --name DLLTestBench_linux \
  --hidden-import unittest --hidden-import concurrent.futures --hidden-import random \
  --hidden-import json --hidden-import ctypes --hidden-import math --hidden-import time \
  --hidden-import argparse --hidden-import collections --hidden-import importlib.util \
  --add-data "web:testbench/web" --add-data "stress:testbench/stress" --add-data "bin:testbench/bin" \
  --add-data "../LVActuator/tests/test_api.py:LVActuator/tests" \
  --add-data "../LVDrive/tests/test_api.py:LVDrive/tests" \
  --add-data "../LVRigCalc/tests/test_api.py:LVRigCalc/tests" \
  --add-data "../LVRigCalc/tools/lvrigcalc_dll.py:LVRigCalc/tools" \
  --add-data "../LVRgs/tests/test_api.py:LVRgs/tests" \
  --add-data "../LVRgs/tools/lvrgs_dll.py:LVRgs/tools" \
  --add-data "../LVFilter_V2/tests/test_api.py:LVFilter_V2/tests" \
  --add-data "../LVActuator/simulator/simulator.py:LVActuator/simulator" \
  --add-data "../LVActuator/simulator/plant.py:LVActuator/simulator" \
  --add-data "../LVActuator/simulator/lvactuator_dll.py:LVActuator/simulator" \
  --add-data "../LVActuator/simulator/server.py:LVActuator/simulator" \
  --add-data "../LVActuator/simulator/web:LVActuator/simulator/web" \
  server.py
echo "Done: dist/DLLTestBench_linux"
