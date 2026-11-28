/*
 * LVDrive - drive axis blocks for LabVIEW. Behaviour: SPEC.md. Usage: README.md.
 * Available now: the ramp block (SPEC.md section 5).
 *
 * All functions return an error code (0 = OK), see LDR_ERROR_*.
 * Booleans in arrays are LabVIEW Booleans (U8: 0 = FALSE, other = TRUE).
 */
#ifndef LVDRIVE_H
#define LVDRIVE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---------- Error codes ---------- */
#define LDR_OK                     0
#define LDR_ERROR_INVALID_ID       1
#define LDR_ERROR_INVALID_CONFIG   4
#define LDR_ERROR_NULL_POINTER     6
#define LDR_ERROR_ARRAY_SIZE       8
#define LDR_ERROR_NOT_INITIALIZED  9
#define LDR_ERROR_INTERNAL         10

/* ---------- Ramp time modes ---------- */
#define LDR_RAMP_RATE            0   /* acceleration / deceleration in units/s     */
#define LDR_RAMP_FULL_RANGE      1   /* seconds for a change of max_value          */
#define LDR_RAMP_TIME_TO_TARGET  2   /* seconds to reach each new set point        */

/* ---------- Ramp state (state[] output) ---------- */
#define LDR_RAMP_REACHED          0
#define LDR_RAMP_ACCELERATING     1  /* magnitude increasing */
#define LDR_RAMP_DECELERATING     2  /* magnitude decreasing */
#define LDR_RAMP_QUICK_STOP       3
#define LDR_RAMP_HELD             4
#define LDR_RAMP_TRACKING         5  /* held back by the tracking window */
#define LDR_RAMP_BYPASS           6  /* ramp disabled: output = set point */
#define LDR_RAMP_INVALID_SETPOINT 7  /* NaN / Inf set point: output held */

/* Ramp settings: a LabVIEW cluster of 10 DBL (80 bytes, no padding). */
typedef struct {
    double ramp_time_mode;   /* LDR_RAMP_RATE / _FULL_RANGE / _TIME_TO_TARGET          */
    double acceleration;     /* rate or time, used while the magnitude increases       */
    double deceleration;     /* rate or time, used while the magnitude decreases       */
    double quick_stop_rate;  /* units/s, > 0                                            */
    double jerk;             /* S-curve, units/s^2; 0 = linear ramp                     */
    double rate_limit;       /* max units/s for every mode; 0 = no limit                */
    double max_value;        /* full scale, e.g. 3000 (rpm) or 1400 (Nm), > 0           */
    double max_count;        /* drive counts at full scale, e.g. 16384, 1..32767        */
    double fly_catch;        /* 1 = start from the actual value on enable / sync        */
    double tracking_window;  /* max lead of the output over the actual; 0 = off         */
} LdrRampConfig;

/* ---------- Ramp block ---------- */

int32_t LDR_RampInit(int32_t count);                       /* 1..256 channels */
int32_t LDR_RampConfigure(int32_t id, const LdrRampConfig *config);
int32_t LDR_RampPreset(int32_t id, double value);          /* set the output   */
int32_t LDR_RampClose(void);

/* One call per loop. Every array has `count` elements, index = channel ID. */
int32_t LDR_RampExecute(
    uint32_t time_ms, int32_t count,
    /* inputs */
    const double *setpoint, const double *actual,
    const uint8_t *enable, const uint8_t *quick_stop,
    const uint8_t *hold, const uint8_t *sync,
    /* outputs */
    double *value, int16_t *counts, uint8_t *ramp_over,
    uint8_t *state, double *rate);

int32_t LDR_GetVersion(uint32_t *major, uint32_t *minor, uint32_t *patch);

#ifdef __cplusplus
}
#endif

#endif /* LVDRIVE_H */
