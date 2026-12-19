/*
 * LVRgs - robotic gear shifter block for LabVIEW
 * (path planning, homing, retry, torque limit).
 * Behaviour: SPEC.md. Source of the layouts: src/config.rs, src/machine.rs, src/ffi.rs.
 *
 * All clusters are DBL only (no padding on any platform). Whole-number settings,
 * enums and flags are DBL too. In LabVIEW, pass each struct as a 1D DBL array
 * (Array Data Pointer) of exactly RGS_CONFIG_DBL / RGS_INPUTS_DBL / RGS_OUTPUTS_DBL
 * elements. All functions use the C calling convention and return an error code
 * (0 = OK). One block (one robot) per process; the DLL is thread-safe.
 *
 * Offsets in the comments are DBL indices into the flat array.
 */
#ifndef LVRGS_H
#define LVRGS_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Return codes of every function. */
#define RGS_OK                     0
#define RGS_ERROR_INVALID_CONFIG   4
#define RGS_ERROR_NULL_POINTER     6
#define RGS_ERROR_NOT_INITIALIZED  9
#define RGS_ERROR_INTERNAL         10

/* Fault codes (output fault_code, SPEC.md section 8). Faults are process states, not errors. */
#define RGS_FAULT_NONE              0
#define RGS_FAULT_INVALID_GEAR      1
#define RGS_FAULT_GEAR_DISABLED     2
#define RGS_FAULT_RANGE_MISMATCH    3
#define RGS_FAULT_HOMING_REQUIRED   4
#define RGS_FAULT_STEP_TIMEOUT      5
#define RGS_FAULT_OUTSIDE_LIMITS    6
#define RGS_FAULT_DISENGAGE_FAILED  7
#define RGS_FAULT_SELECT_FAILED     8
#define RGS_FAULT_ENGAGE_FAILED     9
#define RGS_FAULT_TORQUE_BLOCKED    10

/* State (output state). */
#define RGS_STATE_NOT_HOMED     0
#define RGS_STATE_HOMING        1
#define RGS_STATE_WAIT_OPERATOR 2
#define RGS_STATE_ENGAGING_Z    3
#define RGS_STATE_READY         4
#define RGS_STATE_MOVING        5
#define RGS_STATE_FAULT         6

/* Phase (output phase; GetPath column 3 uses 1..5). */
#define RGS_PHASE_NONE      0
#define RGS_PHASE_DISENGAGE 1
#define RGS_PHASE_SELECT    2
#define RGS_PHASE_ENGAGE    3
#define RGS_PHASE_HOMING    4
#define RGS_PHASE_MANUAL    5

/* Position table: 16 rows in this order. Gear IDs (input target_gear): 1..12, -1 R1, -2 R2, 0 neutral.
 * Neutral 0 + target_range picks the neutral: RGS_RANGE_LOW = N-L, RGS_RANGE_HIGH = N-H,
 * RGS_RANGE_DEFAULT = default neutral N-D (third neutral, not a table row: config 289..292). */
#define RGS_ROWS               16
#define RGS_ROW_R1             12   /* zero-based row index */
#define RGS_ROW_R2             13
#define RGS_ROW_NEUTRAL_LOW    14
#define RGS_ROW_NEUTRAL_HIGH   15
#define RGS_MAX_CURVE          4    /* curve points per gear and between the neutrals */
#define RGS_PHASES             5    /* torque limit phases: disengage, select, engage, homing, manual */
#define RGS_POSITION_NEUTRAL_DEFAULT 17 /* position_index / GetPath row value of N-D (rows are 1..16) */

/* Range (input target_range, output current_range). */
#define RGS_RANGE_UNKNOWN  (-1)  /* output only: position unknown (current_gear -99)                */
#define RGS_RANGE_LOW      0
#define RGS_RANGE_HIGH     1
#define RGS_RANGE_DEFAULT  2     /* input: gear 0 -> N-D, a gear -> its table range;
                                    output: at N-D (current_gear 0). Not for last_range (0 / 1). */
#define RGS_GEAR_UNKNOWN   (-99) /* output current_gear: position unknown                          */

/* Home mode (config home_mode). */
#define RGS_HOME_MODE_HOME_XY          0  /* X / Y to home X / Y, engage at the last range's neutral */
#define RGS_HOME_MODE_RANGE_NEUTRAL    1  /* X / Y to and engage at the last range's neutral         */
#define RGS_HOME_MODE_DEFAULT_NEUTRAL  2  /* X / Y to and engage at N-D (needs N-D enabled)          */

/* Flat sizes in DBL. */
#define RGS_ROW_DBL       15
#define RGS_CONFIG_DBL    293
#define RGS_INPUTS_DBL    21
#define RGS_OUTPUTS_DBL   28
#define RGS_TRACE_COLS    4    /* GetTrace row: time ms, location, event, value       */
#define RGS_PATH_COLS     5    /* GetPath row: x, y, z, phase 1..5 (0 start), row 1..16, 17 = N-D, or 0 */
#define RGS_TEXT_SIZE     512  /* recommended text buffer size                         */

/* One position table row: 15 DBL. */
typedef struct {
    double enabled;          /* 1 = this position exists on the gearbox                 */
    double range;            /* 0 low, 1 high                                           */
    double x, y, z;          /* engaged position, mm                                    */
    double curve_count;      /* curve points used, 0..4                                 */
    double curve[8];         /* from the gate neutral towards the gear: x0,y0 .. x3,y3  */
    double engage_speed;     /* mm/s, 0 = common engage speed                           */
} RgsRow;

/* Configuration: 293 DBL (2344 bytes). Offsets 0..288 are unchanged from version 0.1. */
typedef struct {
    double shift_axis;            /*   0  0 = X (select = Y), 1 = Y (select = X)             */
    RgsRow rows[16];              /*   1  rows 1..12, R1, R2, N-L, N-H; 15 DBL each (1..240)  */
    double neutral_curve_count;   /* 241  points between N-L and N-H, 0..4                    */
    double neutral_curve[8];      /* 242  from N-L towards N-H: x0,y0 .. x3,y3                */
    double speed_disengage;       /* 250  mm/s                                                */
    double speed_select;          /* 251  mm/s                                                */
    double speed_engage;          /* 252  common engage speed, mm/s                           */
    double max_speed[3];          /* 253  X, Y, Z, mm/s                                       */
    double step_timeout_ms;       /* 256  ms                                                  */
    double manual_speed;          /* 257  mm/s                                                */
    double limit_min[3];          /* 258  software limit min X, Y, Z, mm                      */
    double limit_max[3];          /* 261  software limit max X, Y, Z, mm                      */
    double torque_limit[15];      /* 264  [phase * 3 + axis], phases disengage, select,
                                          engage, homing, manual; 0 = not monitored         */
    double torque_filter_ms;      /* 279  torque above the limit this long = blocked, ms      */
    double torque_unit;           /* 280  display only: 0 = %, 1 = Nm                         */
    double retry_count;           /* 281  retries per phase, 0..10                            */
    double retry_delay_ms;        /* 282  ms                                                  */
    double retry_speed_pct;       /* 283  % of the phase speed, 1..100                        */
    double manual_to_auto;        /* 284  0 = homing required, 1 = continue from a matched row */
    double home_mode;             /* 285  RGS_HOME_MODE_*: 0 home X / Y, 1 last range's neutral,
                                          2 default neutral N-D                              */
    double home_x;                /* 286  mm                                                  */
    double home_y;                /* 287  mm                                                  */
    double homing_speed;          /* 288  mm/s                                                */
    double neutral_default_enabled; /* 289  1 = default neutral N-D exists (gear 0 + range 2)  */
    double neutral_default_x;     /* 290  N-D X, mm (finite, like the table rows; no soft-limit check) */
    double neutral_default_y;     /* 291  N-D Y, mm                                           */
    double neutral_default_z;     /* 292  N-D Z, gripper engaged, mm                          */
} RgsConfig;

/* Inputs every cycle: 21 DBL. Edges are detected by the DLL: pass levels (0 / 1). */
typedef struct {
    double mode;              /*  0  0 Auto, 1 Manual                                    */
    double target_gear;       /*  1  Auto: 1..12, -1 R1, -2 R2, 0 neutral                 */
    double target_range;      /*  2  RGS_RANGE_*: 0 low, 1 high, 2 default (gear 0 -> N-D) */
    double set_position[3];   /*  3  Manual: set position X, Y, Z, mm                     */
    double start;             /*  6  rising edge starts a shift (Auto) or a move (Manual) */
    double stop;              /*  7  1 = stop (abort motion, velocity 0)                  */
    double fault_reset;       /*  8  rising edge clears a latched fault                   */
    double home;              /*  9  rising edge starts homing                            */
    double operator_ack;      /* 10  rising edge: operator confirms lever in neutral      */
    double last_range;        /* 11  range before power down: 0 low, 1 high               */
    double actual[3];         /* 12  actual position X, Y, Z, mm                          */
    double tolerance[3];      /* 15  in-position tolerance X, Y, Z, mm                    */
    double torque[3];         /* 18  actual torque X, Y, Z (same unit as the limits)      */
} RgsInputs;

/* Outputs every cycle: 28 DBL (flags 0 / 1). */
typedef struct {
    double position_index;    /*  0  table row 1..16 (17 = N-D) approached, 0 = intermediate */
    double step;              /*  1  current step 1.., 0 = idle                          */
    double step_count;        /*  2  steps of the current motion                         */
    double position[3];       /*  3  commanded position X, Y, Z, mm                      */
    double velocity[3];       /*  6  velocity X, Y, Z, mm/s                              */
    double torque_limit[3];   /*  9  torque limit X, Y, Z for the drives                 */
    double current_gear;      /* 12  gear ID (0 at any neutral), -99 = unknown           */
    double current_range;     /* 13  0 low, 1 high, 2 = at N-D, -1 = unknown              */
    double busy;              /* 14  motion active                                       */
    double in_position;       /* 15  actual within tolerance of commanded                */
    double done;              /* 16  last shift / move finished                          */
    double home_done;         /* 17  homing steps 1-2 finished, waiting for the operator */
    double homed;             /* 18  homing complete                                     */
    double state;             /* 19  RGS_STATE_*                                         */
    double fault_code;        /* 20  RGS_FAULT_*                                         */
    double retry_count;       /* 21  retries of the current shift                        */
    double total_retries;     /* 22  retries since configuration                         */
    double phase;             /* 23  RGS_PHASE_*                                         */
    double location;          /* 24  diagnostics: location ID (SPEC.md 11.1)             */
    double interlock;         /* 25  diagnostics: interlock ID (SPEC.md 11.2)            */
    double location_time_ms;  /* 26  diagnostics: time in the current location, ms       */
    double last_event;        /* 27  diagnostics: last event ID (SPEC.md 11.3)           */
} RgsOutputs;

int32_t RGS_Init(void);                                          /* calling again clears everything */
int32_t RGS_Configure(uint32_t time_ms, const RgsConfig *config); /* motion stops; homing needed again */
int32_t RGS_Execute(uint32_t time_ms, const RgsInputs *inputs, RgsOutputs *outputs); /* one cycle */
int32_t RGS_Close(void);

/* Diagnostics (HMI loop only). buffer: rows x RGS_TRACE_COLS / RGS_PATH_COLS DBL;
 * count receives the rows written. GetPath writes 0 rows when idle. */
int32_t RGS_GetTrace(double *buffer, uint32_t rows, uint32_t *count); /* oldest first */
int32_t RGS_GetPath(double *buffer, uint32_t rows, uint32_t *count);  /* row 0 = start point */

/* Texts: buffer of size bytes, NUL-terminated, truncated if too short. */
int32_t RGS_GetLocationText(uint32_t id, char *buffer, uint32_t size);
int32_t RGS_GetInterlockText(uint32_t id, char *buffer, uint32_t size);
int32_t RGS_GetEventText(uint32_t id, char *buffer, uint32_t size);
int32_t RGS_GetFaultText(int32_t code, char *buffer, uint32_t size);  /* RGS_FAULT_* */
int32_t RGS_GetErrorText(int32_t code, char *buffer, uint32_t size);  /* any return code */

int32_t RGS_GetVersion(uint32_t *major, uint32_t *minor, uint32_t *patch); /* works without RGS_Init */

/* Compile-time size checks (C11 and C++11). */
#if defined(__cplusplus) && __cplusplus >= 201103L
static_assert(sizeof(RgsRow) == RGS_ROW_DBL * sizeof(double), "RgsRow size");
static_assert(sizeof(RgsConfig) == RGS_CONFIG_DBL * sizeof(double), "RgsConfig size");
static_assert(sizeof(RgsInputs) == RGS_INPUTS_DBL * sizeof(double), "RgsInputs size");
static_assert(sizeof(RgsOutputs) == RGS_OUTPUTS_DBL * sizeof(double), "RgsOutputs size");
#elif defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
_Static_assert(sizeof(RgsRow) == RGS_ROW_DBL * sizeof(double), "RgsRow size");
_Static_assert(sizeof(RgsConfig) == RGS_CONFIG_DBL * sizeof(double), "RgsConfig size");
_Static_assert(sizeof(RgsInputs) == RGS_INPUTS_DBL * sizeof(double), "RgsInputs size");
_Static_assert(sizeof(RgsOutputs) == RGS_OUTPUTS_DBL * sizeof(double), "RgsOutputs size");
#endif

#ifdef __cplusplus
}
#endif

#endif /* LVRGS_H */
