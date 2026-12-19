Prebuilt Windows DLLs for the test bench (cross-compiled with cargo-zigbuild, GNU target,
from this branch). They import only standard Windows system DLLs. Rebuild after a code
change, or replace them with the CI release DLLs (`LVActuator_x64.dll`, ...).

`windows-x64/LVRgs_x64.dll` is LVRgs **0.2.0** (default neutral N-D, 293-DBL configuration),
built with MSVC and a static C runtime (`RUSTFLAGS="-C target-feature=+crt-static"`), so it too
imports only Windows system DLLs. `windows-x86/LVRgs_x86.dll` is still **0.1.0** (no i686 target
on the build PC): with 32-bit Python the RGS simulator's Machine preset (N-D, home mode 2) is
rejected with INVALID_CONFIG until that DLL is rebuilt.
