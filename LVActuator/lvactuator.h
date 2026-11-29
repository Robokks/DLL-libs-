/*
 * LVActuator - hydraulic / pneumatic actuator control library for LabVIEW.
 * Behaviour: see SPEC.md. Integration: see README.md.
 *
 * All functions return an error code (0 = OK), see LVA_ERROR_*.
 * All structures contain only 32-bit fields: no padding on any platform.
 * Booleans in arrays are LabVIEW Booleans (U8: 0 = FALSE, other = TRUE).
 */
#ifndef LVACTUATOR_H
#define LVACTUATOR_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---------- Error codes ---------- */
#define LVA_OK                       0
#define LVA_ERROR_INVALID_ID         1
#define LVA_ERROR_INVALID_CMD        2
#define LVA_ERROR_CMD_NOT_SUPPORTED  3
#define LVA_ERROR_INVALID_CONFIG     4
#define LVA_ERROR_POSITION_UNKNOWN   5
#define LVA_ERROR_NULL_POINTER       6
#define LVA_ERROR_PERMISSIVE_MISSING 7
#define LVA_ERROR_ARRAY_SIZE         8
#define LVA_ERROR_NOT_INITIALIZED    9
#define LVA_ERROR_INTERNAL           10

/* ---------- Commands (Cmd[] input) ---------- */
#define LVA_CMD_NO_ACTIVITY -1
#define LVA_CMD_DISENGAGE    0
#define LVA_CMD_ENGAGE       1
#define LVA_CMD_MID          2

/* ---------- Position[] output ---------- */
#define LVA_POS_UNKNOWN    0
#define LVA_POS_DISENGAGED 1
#define LVA_POS_ENGAGED    2
#define LVA_POS_MID        3
#define LVA_POS_MOVING     4

/* ---------- Fault types: FaultID = ID * 8 + n ---------- */
#define LVA_FAULT_ENGAGE_TIMEOUT    1
#define LVA_FAULT_DISENGAGE_TIMEOUT 2
#define LVA_FAULT_MID_TIMEOUT       3
#define LVA_FAULT_MULTIPLE_FEEDBACK 4
#define LVA_FAULT_MISMATCH          5
#define LVA_FAULT_POSITION_LOST     6
#define LVA_FAULT_MAX_ON_TIME       7
#define LVA_FAULT_INTERLOCK         8

/* ---------- Position sensor (SPEC.md section 15) ---------- */
#define LVA_SOURCE_SWITCHES            0
#define LVA_SOURCE_SENSOR              1
#define LVA_SOURCE_SENSOR_AND_SWITCHES 2   /* switches drive the logic */

#define LVA_SENSOR_FAULT_OUT_OF_RANGE  1   /* SensorFault[] codes */
#define LVA_SENSOR_FAULT_NO_MOVEMENT   2
#define LVA_SENSOR_FAULT_DISAGREEMENT  3

/* ---------- Configuration ---------- */

/* Settings for one command. Index in commands[]: 0 disengage, 1 engage, 2 mid. */
typedef struct {
    uint32_t solenoid_on_time_ms;   /* pulse length, also Bypass completion time */
    uint32_t feedback_delay_ms;     /* feedback timeout                          */
    uint32_t feedback_mode;         /* 0 Bypass, 1 Feedback only, 2 Feedback+Time */
    uint32_t feedback_check_enable; /* 0 = behaves as Bypass                      */
    uint32_t fault_enable;          /* 0 = no fault for this command              */
    uint32_t solenoid_mode;         /* 0 Pulse, 1 Hold until feedback             */
    uint32_t simulated_travel_ms;   /* simulation mode only                       */
    uint32_t feedback_type;         /* 0 Continuous, 1 Momentary (SPEC.md 16)     */
    uint32_t retry_count;           /* extra attempts before the fault, 0..10    */
    uint32_t retry_delay_ms;        /* pause with outputs OFF between attempts    */
} LvaCommandSettings;

typedef struct {
    uint32_t medium;              /* 0 Hydraulic, 1 Pneumatic              */
    uint32_t acting_type;         /* 0 Single (spring return), 1 Double    */
    uint32_t feedback_count;      /* 0, 2 or 3                             */
    uint32_t max_solenoid_on_ms;  /* coil protection, 0 = disabled         */
    uint32_t fault_type_enable;   /* bit 0 = fault 1 ... bit 7 = fault 8   */
    uint32_t interlock_latch;     /* 1 = interlock trip latched as fault 8 */
    LvaCommandSettings commands[3];
} LvaActuatorConfig;

/* Position sensor settings (LabVIEW: SGL for float, U32 for the others). */
typedef struct {
    uint32_t feedback_source;          /* LVA_SOURCE_*                        */
    float    raw_at_disengaged;        /* raw mA / V at 0 % stroke            */
    float    raw_at_engaged;           /* raw mA / V at 100 % stroke          */
    float    disengaged_limit_pct;     /* e.g. 2                              */
    float    engaged_limit_pct;        /* e.g. 98                             */
    float    mid_center_pct;           /* e.g. 50 (3-position only)           */
    float    mid_window_pct;           /* e.g. 3                              */
    float    range_low_pct;            /* e.g. -5, below = out of range       */
    float    range_high_pct;           /* e.g. 105, above = out of range      */
    uint32_t out_of_range_delay_ms;    /* e.g. 200                            */
    float    no_movement_distance_pct; /* e.g. 2                              */
    uint32_t no_movement_time_ms;      /* e.g. 500, 0 = check disabled        */
    uint32_t disagreement_delay_ms;    /* e.g. 300 (source 2 only)            */
    uint32_t sensor_fault_enable;      /* bit 0 range, 1 movement, 2 disagree */
} LvaSensorConfig;

/* Status as of the last LVA_Execute. */
typedef struct {
    int32_t  last_command;
    uint32_t position;
    uint32_t task_over;
    uint32_t engage;
    uint32_t disengage;
    uint32_t solenoid_timer_ms;
    uint32_t feedback_timer_ms;
    uint32_t travel_time_ms;
    uint32_t cycle_count;
    uint32_t fault_id;
    uint32_t command_error;
} LvaStatus;

/* ---------- Functions ---------- */

int32_t LVA_Init(int32_t count);   /* 1..256 actuators */
int32_t LVA_Close(void);
int32_t LVA_Configure(int32_t id, const LvaActuatorConfig *config);

/* One call per loop. Every array has `count` elements, index = actuator ID.
   fault_reset is common: a rising edge clears the faults of all actuators. */
int32_t LVA_Execute(
    uint32_t time_ms, uint8_t system_health, uint8_t fault_reset, int32_t count,
    /* inputs */
    const int8_t *command,
    const uint8_t *engaged_feedback, const uint8_t *disengaged_feedback,
    const uint8_t *mid_feedback,
    const uint16_t *interlock, /* interlock number: 0 = OK, 1..65535 = active */
    const uint8_t *permissive,
    /* outputs */
    uint8_t *engage, uint8_t *disengage, uint8_t *task_over,
    uint32_t *solenoid_timer_ms, uint32_t *feedback_timer_ms,
    uint8_t *position, uint32_t *travel_time_ms, uint32_t *cycle_count,
    uint16_t *fault_id, uint8_t *command_error,
    uint8_t *retry_attempt, uint32_t *retry_total, uint8_t *retry_warning,
    uint16_t *first_out_fault_id);

/* Position sensor functions (SPEC.md section 15). LVA_ExecuteSensor works for
   all actuators; actuators without sensor ignore position_raw. */
int32_t LVA_ConfigureSensor(int32_t id, const LvaActuatorConfig *config,
                            const LvaSensorConfig *sensor);

int32_t LVA_ExecuteSensor(
    uint32_t time_ms, uint8_t system_health, uint8_t fault_reset, int32_t count,
    /* inputs */
    const int8_t *command,
    const uint8_t *engaged_feedback, const uint8_t *disengaged_feedback,
    const uint8_t *mid_feedback,
    const uint16_t *interlock, /* interlock number: 0 = OK, 1..65535 = active */
    const uint8_t *permissive,
    const float *position_raw,
    /* outputs */
    uint8_t *engage, uint8_t *disengage, uint8_t *task_over,
    uint32_t *solenoid_timer_ms, uint32_t *feedback_timer_ms,
    uint8_t *position, uint32_t *travel_time_ms, uint32_t *cycle_count,
    uint16_t *fault_id, uint8_t *command_error,
    uint8_t *retry_attempt, uint32_t *retry_total, uint8_t *retry_warning,
    float *actual_position_pct, float *speed_pct_per_s, uint8_t *sensor_fault,
    uint16_t *first_out_fault_id);

int32_t LVA_Reset(int32_t id);
int32_t LVA_ResetAll(void);
int32_t LVA_GetStatus(int32_t id, LvaStatus *status);
int32_t LVA_SetCycleCount(int32_t id, uint32_t value);
int32_t LVA_SetSimulation(uint8_t enabled);
int32_t LVA_GetVersion(uint32_t *major, uint32_t *minor, uint32_t *patch);

/* Diagnostics (SPEC.md 18, DLL 2.0.0). Call after LVA_Execute. Arrays of count.
   interlock_source = interlock number that stops each actuator (latched with fault 8). */
int32_t LVA_GetProbe(int32_t count, uint32_t *location, uint32_t *interlock,
                     uint32_t *time_in_location_ms, uint16_t *interlock_source);
int32_t LVA_GetTrace(double *rows, uint32_t row_count, uint32_t *written); /* 5 DBL per row:
                     time ms, actuator ID, location ID, event ID, value; oldest first */
int32_t LVA_GetLocationText(uint32_t id, char *buffer, uint32_t size);
int32_t LVA_GetInterlockText(uint32_t id, char *buffer, uint32_t size);
int32_t LVA_GetEventText(uint32_t id, char *buffer, uint32_t size);

#ifdef __cplusplus
}
#endif

#endif /* LVACTUATOR_H */
