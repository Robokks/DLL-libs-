"""The DLLs under test: where each library file is, its version, its tests.

A library is looked for, in this order:
  0. exe only: bin/<platform>/<release name> next to DLLTestBench.exe (to test newer DLLs)
  1. testbench/bin/<platform>/<release name>   (e.g. bin/windows-x64/LVActuator_x64.dll)
  2. <library>/target/release/<built name>    (cargo build --release on this machine)
Platform = windows-x64 / windows-x86 (from the Python bitness) or linux-x64.
"""

import ctypes as C
import os
import struct
import sys

# Frozen (DLLTestBench.exe): files are unpacked to sys._MEIPASS with the repository layout.
FROZEN = getattr(sys, "frozen", False)
if FROZEN:
    ROOT = sys._MEIPASS
    HERE = os.path.join(ROOT, "testbench")
    # DLLs placed next to the exe (bin/<platform>/...) win over the bundled ones.
    BESIDE_EXE = os.path.join(os.path.dirname(sys.executable), "bin")
else:
    ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    HERE = os.path.dirname(os.path.abspath(__file__))
    BESIDE_EXE = None
WINDOWS = sys.platform == "win32"
BITS = struct.calcsize("P") * 8
PLATFORM = f"windows-x{64 if BITS == 64 else 86}" if WINDOWS else "linux-x64"

# key: (folder, crate, release base name, version function, simulator page, description)
LIBRARIES = {
    "actuator": ("LVActuator", "lvactuator", "LVActuator", "LVA_GetVersion", None,
                 "Hydraulic / pneumatic actuators: commands, feedback, faults, retry, probe"),
    "drive": ("LVDrive", "lvdrive", "LVDrive", "LDR_GetVersion", None,
              "Ramp function generator for speed / torque set points"),
    "rigcalc": ("LVRigCalc", "lvrigcalc", "LVRigCalc", "LRC_GetVersion",
                "LVRigCalc/simulator/rig_simulator.html",
                "Test rig power, efficiency, gear ratio, gear detection, split"),
    "rgs": ("LVRgs", "lvrgs", "LVRgs", "RGS_GetVersion", "LVRgs/simulator/rgs_simulator.html",
            "Robotic gear shifter: path, homing, auto / manual, retry, torque, probe"),
    "filter": ("LVFilter_V2", "lvfilter_v2", "LVFilter_V2", None, None,
               "Signal filters (low / high / band pass, moving average, EMA, RMS)"),
}


def candidates(key):
    folder, crate, release, *_ = LIBRARIES[key]
    if WINDOWS:
        suffix = "x64" if BITS == 64 else "x86"
        names = [f"{release}_{suffix}.dll", f"{crate}.dll"]
        built = [os.path.join(ROOT, folder, "target", t, "release", f"{crate}.dll") for t in
                 (("x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu") if BITS == 64 else
                  ("i686-pc-windows-msvc", "i686-pc-windows-gnu"))]
        built.insert(0, os.path.join(ROOT, folder, "target", "release", f"{crate}.dll"))
    else:
        names = [f"lib{release}_linux_x64.so", f"lib{crate}.so"]
        built = [os.path.join(ROOT, folder, "target", "release", f"lib{crate}.so")]
    beside = [os.path.join(BESIDE_EXE, PLATFORM, n) for n in names] if BESIDE_EXE else []
    return beside + [os.path.join(HERE, "bin", PLATFORM, n) for n in names] + built


def locate(key):
    """Path of the library file, or None."""
    return next((p for p in candidates(key) if os.path.isfile(p)), None)


def version(key, path):
    """'1.5.0', or None when the library has no version function."""
    function = LIBRARIES[key][3]
    if not function:
        return None
    lib = C.CDLL(path)
    values = [C.c_uint32() for _ in range(3)]
    getattr(lib, function)(*[C.byref(v) for v in values])
    return ".".join(str(v.value) for v in values)


def test_script(key):
    return os.path.join(ROOT, LIBRARIES[key][0], "tests", "test_api.py")


def stress_script(key):
    return os.path.join(HERE, "stress", f"{key}.py")
