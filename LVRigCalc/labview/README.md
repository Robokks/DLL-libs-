# LabVIEW VIs (LabVIEW 2016)

Generated without LabVIEW. Each VI is made from a VI that LabVIEW 2016 saved
(the Hilscher cifX API VIs of the AL-RT host project): only the library, function name and labels are changed.
Checked with pylabview (byte-identical rebuild) and lvkit (interface and diagram).
**Not yet opened in LabVIEW**: the first open is the real test.

| VI | Calls | Status |
|---|---|---|
| `LRC_GetErrorText.vi` | `LRC_GetErrorText(code, buffer, size)` | First VI: proves the method |

Put `lvrigcalc.dll` (the release `LVRigCalc_x64.dll` or `_x86.dll`, renamed) **next to the VI**:
the node finds the library relative to the VI. Test: set `code` = 4 and run; `error text`
should read "LVRigCalc INVALID_CONFIG: ...".
