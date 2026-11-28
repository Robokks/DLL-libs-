"""Physical model of a hydraulic / pneumatic actuator ("the plant").

The DLL drives the solenoids; this model moves the piston and produces the
limit switch feedback, so the DLL can be tested without hardware.

Stroke: 0 % = disengaged, 100 % = engaged, 50 % = mid.

Valve behaviour
- Single acting: solenoid ON -> moves to engaged; OFF -> spring returns it.
- Double acting, 2 feedbacks: latching 2-position valve. A solenoid pulse
  switches the valve; the piston keeps moving to the end after the pulse.
- Double acting, 3 feedbacks: 3-position closed-centre valve. The piston moves
  only while a solenoid is ON and stops where it is when both are OFF. Use
  Solenoid Mode "Hold until feedback" for engage / disengage on these.

Fault injection (to test the DLL fault handling)
- jammed:            piston does not move
- slow_factor:       travel takes N times longer (e.g. low pressure)
- stuck_switches:    a switch forced ON or OFF ("engaged": True / False)
- broken_solenoid:   a solenoid has no effect ("engage" / "disengage")
- sticky_attempts:   the next N solenoid / motor activations do not move
                     (sticky valve; to test the DLL retry)
- sensor_broken:     position sensor wire broken (0 mA, out of range)
- sensor_stuck:      position sensor output frozen at its current value

Position sensor: 4-20 mA by default (4 mA = disengaged, 20 mA = engaged), with
a small random noise.

This file has no dependencies, so it can also be called from the LabVIEW
Python Node (see LABVIEW_TESTING.md and the `labview_*` functions below).
"""

import random

END_TOLERANCE = 2.0   # % of stroke: switch window at each end
MID_WINDOW = 3.0      # % of stroke: mid switch window around 50 %


class ActuatorPlant:
    def __init__(self, double_acting=True, travel_time_ms=1000, feedback_count=2,
                 start_percent=0.0, sensor_raw_range=(4.0, 20.0), sensor_noise_pct=0.2,
                 seed=1):
        self.double_acting = double_acting
        self.travel_time_ms = travel_time_ms
        self.feedback_count = feedback_count
        self.position_percent = start_percent
        # Latching valve direction: +1 to engaged, -1 to disengaged, 0 stopped.
        self.direction = 0
        self.sensor_raw_range = sensor_raw_range
        self.sensor_noise_pct = sensor_noise_pct
        self._random = random.Random(seed)
        # Fault injection
        self.jammed = False
        self.slow_factor = 1.0
        self.stuck_switches = {}
        self.broken_solenoid = None
        self.sensor_broken = False
        self.sensor_stuck_at = None   # frozen raw value, or None
        self.sticky_attempts = 0
        self._stuck_activation = False
        self._output_was_on = False

    # -- one simulation step -----------------------------------------------

    def _sticky_blocks(self, engage_solenoid, disengage_solenoid):
        """TRUE while a sticky activation ignores the output."""
        output_on = engage_solenoid or disengage_solenoid
        if output_on and not self._output_was_on and self.sticky_attempts > 0:
            self.sticky_attempts -= 1
            self._stuck_activation = True
        if not output_on:
            self._stuck_activation = False
        self._output_was_on = output_on
        return self._stuck_activation

    def step(self, dt_ms, engage_solenoid, disengage_solenoid):
        """Moves the piston for `dt_ms` and returns the feedback dictionary."""
        if self.broken_solenoid == "engage":
            engage_solenoid = False
        if self.broken_solenoid == "disengage":
            disengage_solenoid = False
        if self._sticky_blocks(engage_solenoid, disengage_solenoid):
            return self.feedback()

        self._update_direction(engage_solenoid, disengage_solenoid)

        if not self.jammed and self.direction != 0:
            speed = 100.0 / (self.travel_time_ms * self.slow_factor)  # % per ms
            self.position_percent += self.direction * speed * dt_ms
            if self.position_percent >= 100.0 or self.position_percent <= 0.0:
                self.position_percent = min(100.0, max(0.0, self.position_percent))
                if self.double_acting:
                    self.direction = 0

        return self.feedback()

    def _update_direction(self, engage_solenoid, disengage_solenoid):
        if not self.double_acting:
            # Spring return: the solenoid decides the direction at every moment.
            self.direction = 1 if engage_solenoid else -1
        elif engage_solenoid:
            self.direction = 1
        elif disengage_solenoid:
            self.direction = -1
        elif self.feedback_count == 3:
            # Closed-centre valve: no solenoid -> piston stops.
            self.direction = 0
        # Latching valve: keeps the last direction until the end of stroke.

    # -- switches -----------------------------------------------------------

    def _switch_disengaged(self):
        return self.position_percent <= END_TOLERANCE

    def _switch_engaged(self):
        return self.position_percent >= 100.0 - END_TOLERANCE

    def _switch_mid(self):
        return self.feedback_count == 3 and abs(self.position_percent - 50.0) <= MID_WINDOW

    def sensor_raw(self):
        """Position sensor output in raw units (mA by default)."""
        if self.sensor_broken:
            return 0.0
        if self.sensor_stuck_at is not None:
            return self.sensor_stuck_at
        noisy = self.position_percent + self._random.gauss(0.0, self.sensor_noise_pct)
        low, high = self.sensor_raw_range
        return low + (high - low) * noisy / 100.0

    def feedback(self):
        switches = {
            "disengaged": self.feedback_count > 0 and self._switch_disengaged(),
            "engaged": self.feedback_count > 0 and self._switch_engaged(),
            "mid": self._switch_mid(),
        }
        switches.update(self.stuck_switches)
        return switches


class ConveyorPlant(ActuatorPlant):
    """Up/down conveyor or lift driven by a motor, with proximity sensors.

    - The motor runs up (engage output) or down (disengage output) only while
      the output is ON.
    - Proximity sensors are small: each is ON only within +/- `sensor_window_pct`
      of its position (default 5 % bottom, 50 % mid, 95 % top).
    - After the output turns OFF, the carrier coasts `coast_pct` further.
    - Mechanical stoppers at 0 % and 100 %: reaching one with the motor ON
      sets `overloaded` (motor overload), which stays until faults are cleared.
    """

    def __init__(self, travel_time_ms=3000, feedback_count=3, start_percent=5.0,
                 sensor_positions=(5.0, 50.0, 95.0), sensor_window_pct=0.5, coast_pct=1.5,
                 **kwargs):
        super().__init__(double_acting=True, travel_time_ms=travel_time_ms,
                         feedback_count=feedback_count, start_percent=start_percent, **kwargs)
        self.sensor_positions = dict(zip(("disengaged", "mid", "engaged"), sensor_positions))
        self.sensor_window_pct = sensor_window_pct
        self.coast_pct = coast_pct
        self.coast_remaining_pct = 0.0
        self.overloaded = False

    def step(self, dt_ms, engage_solenoid, disengage_solenoid):
        if self.broken_solenoid == "engage":
            engage_solenoid = False
        if self.broken_solenoid == "disengage":
            disengage_solenoid = False
        if self._sticky_blocks(engage_solenoid, disengage_solenoid):
            return self.feedback()

        speed = 100.0 / (self.travel_time_ms * self.slow_factor)  # % per ms
        motor_on = engage_solenoid or disengage_solenoid

        if motor_on:
            self.direction = 1 if engage_solenoid else -1
            self.coast_remaining_pct = self.coast_pct
            distance = speed * dt_ms
        elif self.direction != 0:
            # Output OFF: coast to a stop.
            distance = min(self.coast_remaining_pct, speed * dt_ms)
            self.coast_remaining_pct -= distance
            if self.coast_remaining_pct <= 0.0:
                self.direction = 0
        else:
            distance = 0.0

        if not self.jammed:
            self.position_percent += self.direction * distance
        if self.position_percent >= 100.0 or self.position_percent <= 0.0:
            self.position_percent = min(100.0, max(0.0, self.position_percent))
            if motor_on:
                self.overloaded = True   # driven into the stopper
            self.direction = 0
        return self.feedback()

    def _near(self, name):
        return abs(self.position_percent - self.sensor_positions[name]) <= self.sensor_window_pct

    def _switch_disengaged(self):
        return self._near("disengaged")

    def _switch_engaged(self):
        return self._near("engaged")

    def _switch_mid(self):
        return self.feedback_count == 3 and self._near("mid")


# ---------------------------------------------------------------------------
# Functions for the LabVIEW Python Node (numeric arrays in, arrays out)
# ---------------------------------------------------------------------------

_labview_plants = []


def labview_create(count, double_acting, travel_time_ms, feedback_count):
    """Creates `count` identical plants. Call once. Returns the count."""
    global _labview_plants
    _labview_plants = [
        ActuatorPlant(bool(double_acting), float(travel_time_ms), int(feedback_count))
        for _ in range(int(count))
    ]
    return len(_labview_plants)


def labview_step(dt_ms, engage, disengage):
    """One step for all plants.

    engage, disengage: arrays (one element per actuator, 0/1) from LVA_Execute.
    Returns [disengaged[], engaged[], mid[]] as 0/1 arrays for LVA_Execute.
    """
    disengaged, engaged, mid = [], [], []
    for plant, engage_on, disengage_on in zip(_labview_plants, engage, disengage):
        feedback = plant.step(float(dt_ms), bool(engage_on), bool(disengage_on))
        disengaged.append(int(feedback["disengaged"]))
        engaged.append(int(feedback["engaged"]))
        mid.append(int(feedback["mid"]))
    return [disengaged, engaged, mid]


def labview_sensor_raw():
    """Position sensor raw values of all plants (DBL array, mA)."""
    return [plant.sensor_raw() for plant in _labview_plants]


def labview_inject_fault(actuator_id, fault, value):
    """fault: 'jam', 'slow', 'stuck_engaged', 'stuck_disengaged', 'stuck_mid',
    'broken_engage', 'broken_disengage', 'sticky' (value = failing activations),
    'sensor_broken', 'sensor_stuck', 'clear'.
    value: 0/1 or slow factor."""
    plant = _labview_plants[int(actuator_id)]
    apply_fault(plant, fault, value)
    return 0


def apply_fault(plant, fault, value=1):
    """Shared by the LabVIEW functions and the dashboard."""
    if fault == "clear":
        if hasattr(plant, "overloaded"):
            plant.overloaded = False
        plant.jammed, plant.slow_factor = False, 1.0
        plant.stuck_switches, plant.broken_solenoid = {}, None
        plant.sensor_broken, plant.sensor_stuck_at = False, None
        plant.sticky_attempts = 0
    elif fault == "sticky":
        plant.sticky_attempts = int(value)
    elif fault == "sensor_broken":
        plant.sensor_broken = bool(value)
    elif fault == "sensor_stuck":
        plant.sensor_stuck_at = plant.sensor_raw() if value else None
    elif fault == "jam":
        plant.jammed = bool(value)
    elif fault == "slow":
        plant.slow_factor = max(1.0, float(value))
    elif fault.startswith("stuck_"):
        plant.stuck_switches[fault[len("stuck_"):]] = bool(value)
    elif fault.startswith("broken_"):
        plant.broken_solenoid = fault[len("broken_"):] if value else None
    else:
        raise ValueError(f"unknown fault: {fault}")
