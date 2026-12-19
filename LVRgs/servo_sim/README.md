# RGS servo simulator and web console (DataSocket)

A Python stand-in for the three servo drives of the RGS (robotic gear shifter), plus a browser console.
The RGS DLL runs in the LabVIEW host loop. Everything else goes over DataSocket:

```
Browser  <-HTTP/SSE->  Python: servo sim + web server  <-DataSocket (cwdss)->  LabVIEW host (RGS DLL, Execute loop)
```

* **Servo simulator** (`rgs_servo_sim.py`, model in `servo_model.py`): reads the RGS command and
  moves three simulated axes. It reports actual position and torque back.
* **Three neutrals** (DLL 0.2.0+): the gear buttons have one **N** and the toggles **Low** / **High**
  (both may be off): N alone sends target range 2 = default neutral **N-D**, N + Low = N-L (0),
  N + High = N-H (1); with a gear the toggles show its table range and are locked. Status shows
  `N (default) · default range` at N-D (current range 2). N-D is drawn in the views and named in the
  planned path (row 17). `reference_configs.json` still holds 289 DBL: `rgs_info.load_config` pads
  it to 293. `machine` gets the N-D `MACHINE_NEUTRAL_DEFAULT` = (67.5, 140, 85) entered by the user,
  enabled, and home mode 2 (homing ends at N-D); other keys get N-D disabled. Change it to the
  measured position if needed. Like the table rows, N-D is only checked for finite values, not
  against the software limits (the Z maximum in that file is 60, below N-D Z 85: accepted).
* **DLL**: `rgs_info.DEFAULT_DLL` = `LVRgs/target/release/lvrgs.dll` when built (0.2.0), else
  `LVRgs/labview/lvrgs.dll`. The stand-in needs 0.2.0+ for home mode 2 (`--dll` to choose).
* **Web console** (`--web PORT`): a 3D view and X–Y / Y–Z views of the gear table (Machine preset)
  with commanded vs actual position and the trail. It has the RGS controls (mode, gear, Start, Stop,
  Home, Operator ack, Fault reset, manual set position), the simulator controls (speed %, blocked
  engage, reset), RGS status with the DLL's own texts, and connection indicators. Panels:
  * **3D view** and **X–Y / Y–Z** views: gear table, planned path (polyline through the path rows,
    current step dot in the commanded colour; faded once the move has ended), commanded and actual
    position, trail.
  * **Planned path** (under the 3D view): the path of `RGS_GetPath` from `rgs/path`, as in the DLL
    Test Bench. Badge `N STEPS` (start row not counted, `· LAST` once the move has ended, `IDLE`
    before any path). Columns `#` (`start`, 1..N), Phase (Disengage, Select, Engage, Homing, Manual;
    `–` for the start), Position (table row 1..12, R1, R2, N-L, N-H, 17 N-D; `–` for none), X / Y / Z mm with
    1 decimal. The row of the current step (RgsOutputs[1] `step`) is highlighted while the move runs.
    The last path stays shown after the move until a different one arrives.
  * **Axes**: per axis Cmd (commanded position), **Actual** (feedback position), Vel (commanded
    velocity), **Act vel** (actual velocity = change of the actual position over the last 50 ms of
    simulated time, mm/s; `servo_model.VelocityEstimator`), Torque, Limit.
* **LabVIEW stand-in** (`labview_standin.py`): plays the LabVIEW host loop in Python with the real
  `lvrgs.dll`, so the whole chain can be checked without LabVIEW.

The model is the same as `LVRgs/tools/lvrgs_dll.py` `Robot`. Each axis moves toward the commanded
position by at most `velocity * dt * speed factor`. While an injected block is active and the phase
is engage (3), the axes stall and every axis reports torque 95. Otherwise every axis reports torque
10. The block counter counts down once per step, engaging or not. With the same commands the
positions are bit-identical to `Robot` (unit test). `tests/scenarios.rs` `Rig::cycle` moves the same
way but reports the stall torque only on Y (`[0, 95, 0]`) and keeps its block until cleared. The
simulator follows `Robot`.

## Protocol

All items are **1-D DBL arrays**: LabVIEW's DataSocket Write of a `1D array of DBL`, which is
`nw.Array(nw.DBL)` in nwstreams (verified type). Arrays are used rather than clusters. Every name is
configurable (CLI options below). A reader opens with mode 3 (read + updates, no write bit), so it
never blocks a writer.

| Item | Writer → reader | Length | Content (index: meaning) |
|---|---|---|---|
| `dstp://localhost/rgs/command` | LabVIEW → sim | 10 | 0–2 commanded position X/Y/Z mm (RgsOutputs 3–5), 3–5 velocity X/Y/Z mm/s (6–8), 6–8 torque limit X/Y/Z (9–11), 9 phase (23: 0 none, 1 disengage, 2 select, 3 engage, 4 homing, 5 manual) |
| `dstp://localhost/rgs/feedback` | sim → LabVIEW | 7 | 0–2 actual position X/Y/Z mm (→ RgsInputs 12–14), 3–5 actual torque X/Y/Z (→ RgsInputs 18–20), 6 simulated time ms |
| `dstp://localhost/rgs/hmi` | web (Python) → LabVIEW | 12 | RgsInputs 0–11 in `lvrgs.h` order: mode (0 auto, 1 manual), target gear ID (1..12, −1 R1, −2 R2, 0 N), target range (0 low / 1 high / 2 default: gear 0 + 2 = N-D), manual set X, Y, Z, start, stop, fault reset, home, operator ack, last range |
| `dstp://localhost/rgs/status` | LabVIEW → web (Python) | 28 | the complete RgsOutputs, `lvrgs.h` order |
| `dstp://localhost/rgs/path` | LabVIEW → web (Python) | 1 + 5·count (≤ 96) | planned path from `RGS_GetPath` (buffer 19 rows × 5 DBL = start + 18 steps), written every 10th cycle: 0 count (rows incl. the start row), then per row X, Y, Z mm, phase (0 for the start row, 1 disengage … 5 manual), table row (1..16, 17 = N-D, 0 none). `[0]` when no move is planned. The web side discards the value pushed right after open (possibly from an earlier run) and ignores malformed arrays |
| `dstp://localhost/rgs/sim_control` (optional) | HMI / CLI → sim | 1–6 | 0 drive speed % (100 = as commanded), 1 block engage N steps, 2 reset (rising edge), 3–5 start X/Y/Z for the reset. Missing trailing elements take defaults |

`hmi` buttons (start, stop, fault reset, home, operator ack) are **levels**. A web button press holds
1 for `--pulse-ms` (default 300 ms, many 10 ms cycles), then writes 0. The DLL detects the edges.
`hmi` is written only when a value changes. The web side writes all zeros once at start-up, so a
stale `start = 1` from an earlier run can't trigger a shift.

`sim_control` semantics: speed is applied on every sample. Block N is applied when the value
**changes**: N > 0 blocks the next N steps, and 0 clears an active block. Reset acts on its rising
edge. An HMI that rewrites the same array every cycle therefore does not re-inject anything. The web
console sets the same things directly (`POST /api/sim`).

On start-up the simulator and the stand-in **discard the value the server pushes right after open**.
That is the item's retained value, possibly a stale command from an earlier run. Only fresh writes
count.

## Install

```powershell
cd "D:\Karthikeyan\Block development\RGS\LVRgs\servo_sim"
py -3.12 -m venv .venv
.venv\Scripts\python -m pip install "D:\Karthikeyan\New Development\NT Stream\nwstreams" pytest
# or: .venv\Scripts\python -m pip install -r requirements.txt   (release wheel)
```

64-bit Python is needed for the DLL texts and the stand-in, because `lvrgs.dll` is x64. The
simulator itself has no other dependency. The web server uses the standard library, and the page
is local files only (no CDN, works offline).

## Run

1. **DataSocket Server**: start `C:\Program Files (x86)\National Instruments\DataSocket\cwdss.exe`
   if it isn't running (TCP 3015). If items behave oddly, restart it.
2. **Simulator + web console** (start it **before** the LabVIEW host VI, see "Limits"):
   ```powershell
   .venv\Scripts\python rgs_servo_sim.py --web 8780 --start 122 145 0
   ```
   Then open http://localhost:8780. Port 8765 and 8080 are taken on this PC. The server binds
   exclusively, so a busy port fails at start.
3. **The RGS host**: either the LabVIEW host VI `LVRgs/labview/Examples/RGS Host Example.vi` (Servo Source =
   DataSocket (Python servo sim), HMI Source = Web (rgs/hmi) to operate it from the browser) or the Python stand-in:
   ```powershell
   .venv\Scripts\python labview_standin.py            # Machine preset, 10 ms
   ```

Simulator options: `--period-ms 10`, `--sync free|lockstep`, `--start X Y Z` (default 3 4 0 as `Robot`),
`--speed-pct 100`, `--host`, `--port`, `--command-item`, `--feedback-item`,
`--control-item` (`none` disables it), `--log run.csv`, `--duration S`, `--quiet`. Web options:
`--web PORT`, `--web-bind 0.0.0.0` (LAN), `--hmi-item`, `--status-item`, `--path-item` (`none`
disables it), `--pulse-ms`, `--dll`, `--config-json`, `--config-key machine`.
`--item-prefix PREFIX` (simulator and stand-in, default `rgs`) sets the default of every item to
`dstp://localhost/PREFIX/<name>`; an explicit `--*-item` wins. A second instance for tests then
doesn't clash with a running host: `rgs_servo_sim.py --web 8790 --item-prefix rgs_test` together
with `labview_standin.py --item-prefix rgs_test`.

* `--sync free` (default): the simulator has its own 10 ms clock. Each period it takes the newest
  command, steps by the measured elapsed time (clamped to 5 periods) and publishes feedback. This
  suits a real-time LabVIEW loop.
* `--sync lockstep`: one step of `--period-ms` per command sample received, then feedback. This is
  deterministic and equal to `Robot` cycle by cycle, if the host waits for the feedback before its
  next Execute.

The console status line shows position, velocity, phase, stalled/free, speed, command count and the
age of the last command. Ctrl+C stops it cleanly (the items are closed).

Web API (for scripts):

* `GET /api/state` (snapshot) and `GET /api/stream` (the snapshot as Server-Sent Events, 20/s).
  `sim.act_vel` is the actual velocity; `link.path` is the planned path: `rows` (formatted table
  rows `{i, label, phase, position, x, y, z, xyz}`), `steps`, `live` (the newest `rgs/path` value
  was this path, not `[0]`), `seq` (+1 per new path), `count`, `bad`, `age_ms`
* `GET /api/config`
* `POST /api/hmi` with `{"set": {"target_gear": 3, "target_range": 0}, "press": "start"}`
* `POST /api/sim` with `{"speed_pct": 50}`, `{"block_cycles": 300}` or `{"reset": true, "start": [x, y, z]}`

## What the LabVIEW host VI must do

`LVRgs/labview/Examples/RGS Host Example.vi` implements this (step 8). Measured 2026-11-30 with this
simulator and web console, driven through the HTTP API: home + ack 2.4 s, shifts 1 / 7 / R1 in
1.9 / 3.7 / 6.4 s with no fault and no retry, status 99-100/s, status age 4.5-11 ms, command age
1.7-8 ms, web press to DLL reaction 51-91 ms. Its readers open in LabVIEW mode Read: a Python writer
that opened a test item (`rgs/probe_mode3`) after a LabVIEW Read open of it was accepted (no item busy).

Before the loop: `RGS_Init` and `RGS_Configure` (e.g. the `machine` preset). Open DataSocket
connections:

* `rgs/hmi` and `rgs/feedback` for **reading**. Use a mode that doesn't include write if possible;
  otherwise start the Python side first.
* `rgs/command`, `rgs/status` and `rgs/path` for **writing**.

Set the tolerances (RgsInputs 15–17) to a constant, e.g. 0.2 mm.

Every cycle (10 ms), in this order. `labview_standin.py` does exactly this:

1. **Read** `rgs/hmi` (newest value, don't wait): copy its 12 DBL into RgsInputs 0–11.
2. **Read** `rgs/feedback` (newest value): elements 0–2 → RgsInputs 12–14 (actual), 3–5 → 18–20
   (torque).
3. **`RGS_Execute(ms timer, inputs, outputs)`**.
4. **Write** `rgs/command` = outputs[3..11] (position, velocity, torque limit) followed by
   outputs[23] (phase): 10 DBL, built with Build Array.
5. **Write** `rgs/status` = all 28 outputs.
6. Every 10th cycle: **`RGS_GetPath(buffer 19×5 DBL, 19, count)`** and **write** `rgs/path` =
   [count, the first 5·count buffer values] (`[0]` when count is 0).
7. Wait until the next 10 ms.

Until the first feedback has arrived, actual = 0. The stand-in skips Execute until then. LabVIEW can
do the same, or start the simulator first, which publishes feedback immediately.

## Fault injection

* **Drive slower than commanded**: speed slider, `POST /api/sim {"speed_pct": 50}`, `--speed-pct`
  or `sim_control[0]`. The RGS then sees step timeouts and retries, as in the web simulator's "drive
  speed < 100 %".
* **Stuck engage**: "Block engage N cycles" → Inject (or `sim_control[1] = N`). The axes stall with
  torque 95 while the phase is engage. Example: N = 100000 to a shift gives 3 retries, then fault 9
  "Engage failed after all retries". Clear the block (0), then Fault reset: the RGS reports ready,
  position known, and the next shift goes via neutral (SPEC.md section 8, event 82).
* **Lever moved / power-up position**: reset the robot to a start position
  (`{"reset": true, "start": [x, y, z]}`).

## Checks

| Script | What it proves |
|---|---|
| `pytest` | Model bit-identical to `lvrgs_dll.Robot` over 3000 scripted commands at 100 %, 50 % and 37 % speed with two injected blocks (≤ 1e-9; actually 0). Also stall torque 95, speed factor, start/reset, array layouts, sim_control edges, Machine table, DLL texts, `rgs/path` parser + PLANNED PATH row formatting + keep-last, actual-velocity estimator, `--item-prefix` |
| `loopback_check.py` | Python "fake LabVIEW" ↔ simulator through the real cwdss: lockstep data path exact plus round-trip time; free-mode rate, jitter and command-to-effect latency |
| `e2e_check.py` | Stand-in (real DLL, Machine preset) + simulator + web server, driven only through the HTTP API: home (ends at N-D: gear 0, range 2) → ack → 1 → 7 → R1 → N-D → N-L without fault; blocked engage → fault 9 → clear → fault reset → shift 3 |

Measured on this PC (2026-11-29, Windows 10, Python 3.12, cwdss local):

* Lockstep round trip, command write → feedback received: median 0.42 ms, p99 0.95 ms, max 3.0 ms.
  2000 cycles, 0 mm deviation from the local model. That allows ~2400 closed-loop cycles/s.
* Free 10 ms mode: feedback 100.2/s, interval median 9.99 ms, p99 11.2 ms, max 11.4 ms. Command
  written → first feedback moving: median 9.6 ms, max 10.5 ms. The host writes right after a
  feedback, so the reaction comes with the next simulator tick.
* End to end through the web:
  * status 100/s, status age ~8 ms
  * simulator step avg 10.00 ms, max 12 ms
  * web button → DLL reacts (incl. 20 ms HTTP polling): median 55 ms, max 79 ms
  * SSE 21 events/s
  * homed in 2.4 s; shifts 1 / 7 / R1 in 1.9 / 3.7 / 6.4 s without fault or retry
  * blocked engage → fault 9 after 3 retries (3.3 s) → reset (state ready, event 82) → gear 3

## Limits

* **One extra cycle of delay.** With `--sync free` the feedback LabVIEW reads in cycle n was computed
  from the command of cycle n−1 or n−2. Raw DataSocket transport is well under 1 ms locally, so the
  delay is the two unsynchronised 10 ms clocks. The DLL's in-position / torque-filter logic copes:
  the Machine scenario passes. For cycle-exact runs use `--sync lockstep` and have the host wait for
  the new feedback (sim time advances by one period) before the next Execute.
* **Windows timing.** The loops call `timeBeginPeriod(1)`, and the step interval stays within about
  ±2 ms of 10 ms. Free mode steps by the measured elapsed time, so the robot speed stays right even
  when a tick is late.
* **One writer per item.** The DataSocket Server allows one writer per item. A LabVIEW "Read" (mode
  7) includes the write bit and holds the item's write slot. A Python writer that opens `feedback`
  or `hmi` later then gets `DataSocketItemBusy`. The simulator retries `feedback` every second; the
  web side shows "HMI writer: …" and retries every 2 s. Start the Python side first, or open the
  LabVIEW readers without the write bit.
* **Remote server.** A DataSocket Server on another PC only lets its own localhost write by default
  (`DataSocketAccessDenied`). Add the Python PC to its DefaultWriters.
* **Not for real equipment.** This is a simulator for test and lab use.
