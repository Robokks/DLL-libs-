"""Runs test scenarios against the real DLL + plant model and writes an HTML report.

Usage:
    python run_scenarios.py [--report report.html] [--library path/to/dll]

Each scenario is a script of timed operator actions plus checks. The report
shows PASS / FAIL for every check and a timing diagram of every scenario.
Exit code 1 if any check fails, so it can run in CI.
"""

import argparse
import html
import json
import os
import sys

from lvactuator_dll import (DISENGAGE, DOUBLE_ACTING, ENGAGE, FEEDBACK_AND_TIME, FEEDBACK_ONLY,
                            HOLD_UNTIL_FEEDBACK, MID, MOMENTARY, SENSOR_AND_SWITCHES, SENSOR_ONLY,
                            SINGLE_ACTING)
from simulator import ActuatorSetup, Simulator

WEB_FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web")


# ---------------------------------------------------------------------------
# Scenario definition
# ---------------------------------------------------------------------------

class Scenario:
    """One actuator, a list of (time_ms, action) steps and (time_ms, check) checks."""

    def __init__(self, title, description, setup, duration_ms):
        self.title = title
        self.description = description
        self.setup = setup
        self.duration_ms = duration_ms
        self.actions = []   # (time_ms, text, function(sim))
        self.checks = []    # (time_ms, text, function(state) -> bool)

    def at(self, time_ms, text, action):
        self.actions.append((time_ms, text, action))
        return self

    def expect(self, time_ms, text, check):
        self.checks.append((time_ms, text, check))
        return self

    def run(self, library_path):
        sim = Simulator([self.setup], cycle_ms=10, library_path=library_path)
        start_ms = sim.now_ms
        pending_actions = sorted(self.actions, key=lambda item: item[0])
        pending_checks = sorted(self.checks, key=lambda item: item[0])
        results = []
        try:
            while sim.now_ms - start_ms <= self.duration_ms:
                elapsed = sim.now_ms - start_ms
                while pending_actions and pending_actions[0][0] <= elapsed:
                    _, text, action = pending_actions.pop(0)
                    sim.log(text)
                    action(sim)
                sim.step()
                while pending_checks and pending_checks[0][0] <= elapsed:
                    _, text, check = pending_checks.pop(0)
                    state = sim.actuator_state(0)
                    results.append({"time_ms": elapsed, "text": text, "passed": bool(check(state)),
                                    "actual": summary(state)})
            return {
                "title": self.title,
                "description": self.description,
                "results": results,
                "passed": all(result["passed"] for result in results),
                "rows": [[row[0] - start_ms] + row[1:] for row in sim.history[0]],
                "show_mid": self.setup.config.feedback_count == 3,
                "show_sensor": self.setup.sensor is not None,
                "events": [{"time_ms": e["time_ms"] - start_ms, "text": e["text"]} for e in sim.events],
            }
        finally:
            sim.close()


def summary(state):
    text = (f"position {state['position']}, task over {state['task_over']}, "
            f"fault {state['fault_id']}, engage {state['engage']}, disengage {state['disengage']}")
    if state["has_sensor"]:
        text += f", actual {state['actual_position']} %, sensor fault {state['sensor_fault']}"
    return text


def command(value):
    return lambda sim: sim.set_command(0, value)


def plant_fault(fault, value=1):
    return lambda sim: sim.inject_fault(0, fault, value)


def fault_is(n):
    """Check: actuator 0 has fault type n (FaultID = 0 * 8 + n)."""
    return lambda state: state["fault_id"] == n


# ---------------------------------------------------------------------------
# Scenarios
# ---------------------------------------------------------------------------

def double_acting(**overrides):
    values = dict(acting_type=DOUBLE_ACTING, feedback_count=2, feedback_mode=FEEDBACK_ONLY,
                  solenoid_on_time_ms=500, feedback_delay_ms=2000)
    values.update(overrides)
    travel = values.pop("travel_time_ms", 1200)
    return ActuatorSetup("Double acting", travel_time_ms=travel, **values)


def build_scenarios():
    scenarios = []

    scenarios.append(
        Scenario("Engage and disengage", "Double acting, 2 feedbacks, Feedback only, 500 ms pulse.",
                 double_acting(), 4000)
        .at(200, "Command Engage", command(ENGAGE))
        .expect(300, "Engage solenoid ON", lambda s: s["engage"] == 1)
        .expect(800, "Pulse ended after 500 ms", lambda s: s["engage"] == 0)
        .expect(1500, "Engaged, Task Over TRUE", lambda s: s["position"] == "Engaged" and s["task_over"])
        .expect(1500, "Travel time about 1200 ms", lambda s: 1150 <= s["travel_time_ms"] <= 1260)
        .at(2000, "Command Disengage", command(DISENGAGE))
        .expect(3500, "Disengaged, no fault",
                lambda s: s["position"] == "Disengaged" and s["task_over"] and s["fault_id"] == 0))

    scenarios.append(
        Scenario("Mid position", "3-position valve, hold until feedback. Mid from both end positions.",
                 ActuatorSetup("3 position", travel_time_ms=2000, acting_type=DOUBLE_ACTING,
                               feedback_count=3, feedback_mode=FEEDBACK_ONLY,
                               solenoid_mode=HOLD_UNTIL_FEEDBACK, feedback_delay_ms=3000), 7000)
        .at(200, "Command Mid (from disengaged)", command(MID))
        .expect(400, "Engage solenoid drives to mid", lambda s: s["engage"] == 1)
        .expect(1400, "At mid, solenoid OFF", lambda s: s["position"] == "Mid" and not s["engage"])
        .at(1600, "Command Engage", command(ENGAGE))
        .expect(3000, "Engaged", lambda s: s["position"] == "Engaged" and s["fault_id"] == 0)
        .at(3200, "Command Mid (from engaged)", command(MID))
        .expect(3400, "Disengage solenoid drives to mid", lambda s: s["disengage"] == 1)
        .expect(4500, "At mid again", lambda s: s["position"] == "Mid" and s["task_over"]))

    scenarios.append(
        Scenario("Single acting, spring return", "Solenoid ON while Engage is commanded; Feedback + Time.",
                 ActuatorSetup("Single acting", travel_time_ms=800, acting_type=SINGLE_ACTING,
                               feedback_count=2, feedback_mode=FEEDBACK_AND_TIME,
                               feedback_delay_ms=1500), 5000)
        .at(200, "Command Engage", command(ENGAGE))
        .expect(1200, "Feedback arrived but Task Over waits for the delay", lambda s: not s["task_over"])
        .expect(1800, "Task Over after 1500 ms", lambda s: s["task_over"] and s["position"] == "Engaged")
        .expect(2800, "Solenoid still ON (held)", lambda s: s["engage"] == 1)
        .at(3000, "Command Disengage (spring returns)", command(DISENGAGE))
        .expect(3100, "Solenoid OFF", lambda s: s["engage"] == 0)
        .expect(4700, "Disengaged", lambda s: s["position"] == "Disengaged" and s["task_over"]))

    scenarios.append(
        Scenario("Jammed actuator: engage timeout", "Plant jammed; fault 1 after the 2000 ms delay, then reset.",
                 double_acting(), 5000)
        .at(100, "Plant fault: jammed", plant_fault("jam"))
        .at(200, "Command Engage", command(ENGAGE))
        .expect(2100, "No fault before the delay", lambda s: s["fault_id"] == 0)
        .expect(2300, "Engage timeout (fault 1), solenoids OFF",
                lambda s: s["fault_id"] == 1 and not s["engage"] and not s["task_over"])
        .at(2600, "Clear plant fault and reset", lambda sim: (sim.inject_fault(0, "clear"), sim.reset(0)))
        .at(2800, "Command Disengage", command(DISENGAGE))
        .expect(2900, "Fault cleared", lambda s: s["fault_id"] == 0)
        .expect(4800, "Disengaged", lambda s: s["position"] == "Disengaged"))

    scenarios.append(
        Scenario("Stuck switch: multiple feedbacks", "Engaged switch stuck ON while disengaged.",
                 double_acting(), 1500)
        .at(300, "Plant fault: engaged switch stuck ON", plant_fault("stuck_engaged"))
        .at(500, "Command Engage", command(ENGAGE))
        .expect(700, "Multiple feedbacks (fault 4)", fault_is(4)))

    scenarios.append(
        Scenario("Actuator drifts: position lost", "After engaging, the engaged switch drops out.",
                 double_acting(), 5000)
        .at(200, "Command Engage", command(ENGAGE))
        .expect(1600, "Engaged", lambda s: s["position"] == "Engaged")
        .at(2000, "Plant fault: engaged switch stuck OFF", plant_fault("stuck_engaged", 0))
        .expect(2200, "Position Unknown, still no fault",
                lambda s: s["position"] == "Unknown" and s["fault_id"] == 0)
        .expect(4200, "Position lost (fault 6)", fault_is(6)))

    scenarios.append(
        Scenario("Low pressure: slow travel", "Slow ×3: 3600 ms travel exceeds the 2000 ms delay.",
                 double_acting(), 3000)
        .at(100, "Plant fault: slow ×3", plant_fault("slow", 3))
        .at(200, "Command Engage", command(ENGAGE))
        .expect(2300, "Engage timeout (fault 1)", fault_is(1)))

    scenarios.append(
        Scenario("Interlock", "Interlock drops while engaging; latched as fault 8.",
                 double_acting(interlock_latch=1, solenoid_mode=HOLD_UNTIL_FEEDBACK), 2000)
        .at(200, "Command Engage", command(ENGAGE))
        .at(600, "Interlock 5 active", lambda sim: sim.set_input(0, "interlock", 5))
        .expect(700, "Solenoid OFF and fault 8", lambda s: not s["engage"] and s["fault_id"] == 8))

    scenarios.append(
        Scenario("Coil protection", "Single acting held ON longer than the 3000 ms max ON time.",
                 ActuatorSetup("Single acting", travel_time_ms=800, acting_type=SINGLE_ACTING,
                               feedback_count=2, feedback_mode=FEEDBACK_ONLY,
                               feedback_delay_ms=1500, max_solenoid_on_ms=3000), 4500)
        .at(200, "Command Engage", command(ENGAGE))
        .expect(3000, "Still ON", lambda s: s["engage"] == 1)
        .expect(3400, "Max ON time (fault 7), solenoid OFF", lambda s: s["fault_id"] == 7 and not s["engage"]))

    # -- Retry (SPEC.md section 17) ------------------------------------------

    def retry_cylinder():
        return double_acting(solenoid_mode=HOLD_UNTIL_FEEDBACK, retry_count=2, retry_delay_ms=500)

    scenarios.append(
        Scenario("Sticky valve: retry succeeds",
                 "The valve does not move on the first try. Retry after 500 ms works.",
                 retry_cylinder(), 4500)
        .at(100, "Plant fault: sticky valve (fails once)", plant_fault("sticky", 1))
        .at(200, "Command Engage", command(ENGAGE))
        .expect(2300, "Attempt 1 timed out: outputs OFF, retrying, no fault",
                lambda s: not s["engage"] and s["retry_attempt"] == 1 and s["fault_id"] == 0)
        .expect(2800, "Attempt 2 in the same direction", lambda s: s["engage"] == 1)
        .expect(4200, "Engaged, no fault, retry warning set",
                lambda s: s["position"] == "Engaged" and s["fault_id"] == 0
                and s["retry_warning"] == 1 and s["retry_total"] == 1))

    scenarios.append(
        Scenario("Jammed with retries: fault after the last attempt",
                 "2 retries: 3 attempts of 2000 ms with 500 ms pauses, then the fault.",
                 retry_cylinder(), 7600)
        .at(100, "Plant fault: jammed", plant_fault("jam"))
        .at(200, "Command Engage", command(ENGAGE))
        .expect(4800, "Second retry running, no fault yet",
                lambda s: s["retry_attempt"] == 2 and s["fault_id"] == 0)
        .expect(7300, "Engage timeout after the third attempt",
                lambda s: s["fault_id"] == 1 and s["retry_total"] == 2 and not s["engage"]))

    # -- Momentary feedback: up/down conveyor (SPEC.md section 16) -----------

    def conveyor():
        # Full stroke 3000 ms; proximity sensors at 5 / 50 / 95 % (+/- 0.5 %).
        # Bottom -> top sensor = 2700 ms; the stopper (100 %) is reached at 2850 ms,
        # so the max run time (feedback delay) is set to 2800 ms.
        return ActuatorSetup("Up/down conveyor", plant="conveyor", travel_time_ms=3000,
                             start_percent=5.0, acting_type=DOUBLE_ACTING, feedback_count=3,
                             feedback_mode=FEEDBACK_ONLY, solenoid_mode=HOLD_UNTIL_FEEDBACK,
                             feedback_delay_ms=2800, feedback_type=MOMENTARY)

    scenarios.append(
        Scenario("Up/down conveyor: stop on the proximity edge",
                 "Momentary feedback: output OFF in the cycle the small sensor is seen; "
                 "the carrier coasts past it and the position stays latched.",
                 conveyor(), 9000)
        .at(200, "Command Engage (up)", command(ENGAGE))
        .expect(1600, "Passing the mid sensor does not stop the motor", lambda s: s["engage"] == 1)
        .expect(2950, "Stopped at the top sensor", lambda s: s["task_over"] and not s["engage"])
        .expect(3500, "Coasted past the sensor (sensor OFF), position latched",
                lambda s: s["fb_engaged"] == 0 and s["position"] == "Engaged")
        .expect(3500, "Stopper not reached", lambda s: s["stroke"] < 100 and not s["overloaded"])
        .at(4000, "Command Mid", command(MID))
        .expect(4100, "Motor runs down to mid", lambda s: s["disengage"] == 1)
        .expect(5800, "Stopped at mid, latched", lambda s: s["position"] == "Mid" and not s["disengage"])
        .at(6000, "Command Disengage (down)", command(DISENGAGE))
        .expect(8800, "Stopped at the bottom, no fault, no overload",
                lambda s: s["position"] == "Disengaged" and s["fault_id"] == 0
                and not s["overloaded"]))

    scenarios.append(
        Scenario("Conveyor: missed proximity sensor",
                 "Top sensor broken: the max run time (2800 ms) stops the motor before "
                 "the stopper (3050 ms).",
                 conveyor(), 3500)
        .at(100, "Plant fault: top sensor stuck OFF", plant_fault("stuck_engaged", 0))
        .at(200, "Command Engage (up)", command(ENGAGE))
        .expect(3020, "Engage timeout (fault 1) at 3000 ms, motor OFF",
                lambda s: s["fault_id"] == 1 and not s["engage"])
        .expect(3400, "Stopper not hit, motor not overloaded",
                lambda s: s["stroke"] < 100 and not s["overloaded"]))

    def conveyor_at(start_percent):
        setup = conveyor()
        setup.start_percent = start_percent
        return setup

    scenarios.append(
        Scenario("Conveyor start-up: mid search from above",
                 "Power-up at 70 % between sensors (position unknown). Mid searches down.",
                 conveyor_at(70.0), 2500)
        .expect(100, "Position unknown at start-up", lambda s: s["position"] == "Unknown")
        .at(200, "Command Mid", command(MID))
        .expect(300, "Search runs down", lambda s: s["disengage"] == 1 and s["command_error"] == "OK")
        .expect(1200, "Stopped at mid", lambda s: s["position"] == "Mid" and not s["disengage"])
        .expect(2400, "No fault", lambda s: s["fault_id"] == 0))

    scenarios.append(
        Scenario("Conveyor start-up: mid search from below",
                 "Power-up at 30 %: down to the bottom sensor, reverse up, stop at mid.",
                 conveyor_at(30.0), 3500)
        .at(200, "Command Mid", command(MID))
        .expect(300, "Search runs down", lambda s: s["disengage"] == 1)
        .expect(1100, "Bottom sensor reached: reversed up",
                lambda s: s["engage"] == 1 and not s["disengage"])
        .expect(2600, "Stopped at mid, no fault",
                lambda s: s["position"] == "Mid" and not s["engage"] and s["fault_id"] == 0)
        .expect(3400, "Stoppers not hit", lambda s: not s["overloaded"]))

    # -- Position sensor (SPEC.md section 15) ---------------------------------

    def sensor_valve(**sensor):
        values = {"feedback_source": SENSOR_ONLY}
        values.update(sensor)
        return ActuatorSetup("Sensor valve", travel_time_ms=2000, sensor=values,
                             acting_type=DOUBLE_ACTING, feedback_count=3,
                             feedback_mode=FEEDBACK_ONLY, solenoid_mode=HOLD_UNTIL_FEEDBACK,
                             feedback_delay_ms=3000)

    scenarios.append(
        Scenario("Position sensor: engage and mid",
                 "4-20 mA sensor only, no limit switches. Signals derived from the position.",
                 sensor_valve(), 5000)
        .at(200, "Command Engage", command(ENGAGE))
        .expect(1200, "Moving, actual position about 50 %",
                lambda s: s["position"] == "Moving" and 40 <= s["actual_position"] <= 60)
        .expect(1200, "Speed about 50 %/s", lambda s: 40 <= s["speed"] <= 60)
        .expect(2400, "Engaged (sensor ≥ 98 %)", lambda s: s["position"] == "Engaged" and s["task_over"])
        .at(2600, "Command Mid", command(MID))
        .expect(3400, "Disengage solenoid drives back", lambda s: s["disengage"] == 1)
        .expect(4000, "At mid (50 ± 3 %)", lambda s: s["position"] == "Mid" and not s["disengage"])
        .expect(4000, "No sensor fault", lambda s: s["sensor_fault"] == 0))

    scenarios.append(
        Scenario("Sensor wire broken", "Sensor drops to 0 mA: out of range after 200 ms.",
                 sensor_valve(), 2500)
        .at(200, "Command Engage", command(ENGAGE))
        .at(800, "Plant fault: sensor wire broken", plant_fault("sensor_broken"))
        .expect(950, "Not yet (200 ms delay)", lambda s: s["sensor_fault"] == 0)
        .expect(1100, "Sensor fault 1, solenoid OFF",
                lambda s: s["sensor_fault"] == 1 and not s["engage"]))

    scenarios.append(
        Scenario("Jam detected by the sensor",
                 "Jammed actuator: no movement after 500 ms, long before the 3000 ms timeout.",
                 sensor_valve(), 4000)
        .at(100, "Plant fault: jammed", plant_fault("jam"))
        .at(200, "Command Engage", command(ENGAGE))
        .expect(600, "No fault yet", lambda s: s["sensor_fault"] == 0)
        .expect(800, "No movement (sensor fault 2), solenoid OFF",
                lambda s: s["sensor_fault"] == 2 and not s["engage"])
        .expect(3500, "No engage timeout fault", lambda s: s["fault_id"] == 0))

    scenarios.append(
        Scenario("Switch / sensor disagreement",
                 "Sensor + switches: engaged switch fails, the sensor shows 100 %.",
                 ActuatorSetup("Press", travel_time_ms=1500,
                               sensor={"feedback_source": SENSOR_AND_SWITCHES},
                               acting_type=DOUBLE_ACTING, feedback_count=2,
                               feedback_mode=FEEDBACK_ONLY, solenoid_mode=HOLD_UNTIL_FEEDBACK,
                               feedback_delay_ms=2500), 3000)
        .at(100, "Plant fault: engaged switch stuck OFF", plant_fault("stuck_engaged", 0))
        .at(200, "Command Engage", command(ENGAGE))
        .expect(1750, "Sensor at the end, switch OFF: no fault yet",
                lambda s: s["actual_position"] >= 98 and s["sensor_fault"] == 0)
        .expect(2100, "Disagreement (sensor fault 3)", lambda s: s["sensor_fault"] == 3))

    return scenarios


# ---------------------------------------------------------------------------
# HTML report
# ---------------------------------------------------------------------------

def read_web_file(name):
    with open(os.path.join(WEB_FOLDER, name), encoding="utf-8") as file:
        return file.read()


def build_report(results):
    passed = sum(result["passed"] for result in results)
    sections = []
    for index, result in enumerate(results):
        rows = "".join(
            f'<tr><td class="mono">{check["time_ms"] / 1000:.2f} s</td>'
            f'<td>{html.escape(check["text"])}</td>'
            f'<td><span class="badge {"pass" if check["passed"] else "fail"}">'
            f'{"PASS" if check["passed"] else "FAIL"}</span></td>'
            f'<td class="muted">{"" if check["passed"] else html.escape(check["actual"])}</td></tr>'
            for check in result["results"])
        sections.append(f"""
<section class="panel">
  <div class="row space">
    <h2>{index + 1}. {html.escape(result["title"])}</h2>
    <span class="badge {"pass" if result["passed"] else "fail"}">{"PASS" if result["passed"] else "FAIL"}</span>
  </div>
  <p class="muted">{html.escape(result["description"])}</p>
  <div class="timing-host" data-index="{index}"></div>
  <table class="checks">{rows}</table>
</section>""")

    data = json.dumps([{"rows": r["rows"], "show_mid": r["show_mid"],
                        "show_sensor": r["show_sensor"]} for r in results],
                      separators=(",", ":"))
    return f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Actuator Scenario Report</title>
<style>{read_web_file("style.css")}</style></head>
<body>
<header class="bar"><h1>LVActuator scenario report</h1>
  <span class="badge {"pass" if passed == len(results) else "fail"}">{passed} / {len(results)} scenarios passed</span>
  <span class="muted">Real DLL + plant model, 10 ms cycle</span></header>
<main>{"".join(sections)}</main>
<script>{read_web_file("timing.js")}</script>
<script>
const SCENARIOS = {data};
function drawAll() {{
  document.querySelectorAll(".timing-host").forEach((host) => {{
    const scenario = SCENARIOS[Number(host.dataset.index)];
    drawTiming(host, scenario.rows, {{ showMid: scenario.show_mid, showSensor: scenario.show_sensor }});
  }});
}}
drawAll();
let resizeTimer;
window.addEventListener("resize", () => {{ clearTimeout(resizeTimer); resizeTimer = setTimeout(drawAll, 150); }});
</script>
</body></html>"""


def main():
    parser = argparse.ArgumentParser(description="Run LVActuator simulation scenarios")
    parser.add_argument("--report", default="scenario_report.html")
    parser.add_argument("--library", help="path to lvactuator.dll / liblvactuator.so")
    args = parser.parse_args()

    results = [scenario.run(args.library) for scenario in build_scenarios()]

    for result in results:
        print(f"{'PASS' if result['passed'] else 'FAIL'}  {result['title']}")
        for check in result["results"]:
            if not check["passed"]:
                print(f"      FAIL at {check['time_ms']} ms: {check['text']} ({check['actual']})")

    with open(args.report, "w", encoding="utf-8") as file:
        file.write(build_report(results))
    print(f"Report written to {os.path.abspath(args.report)}")
    sys.exit(0 if all(result["passed"] for result in results) else 1)


if __name__ == "__main__":
    main()
