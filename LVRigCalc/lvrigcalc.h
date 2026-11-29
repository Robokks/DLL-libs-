/*
 * LVRigCalc - drivetrain test rig calculations for LabVIEW.
 * Behaviour: SPEC.md. Usage: README.md.
 *
 * All clusters are DBL only (no padding on any platform). Whole-number settings
 * and flags are DBL too. All functions return an error code (0 = OK).
 */
#ifndef LVRIGCALC_H
#define LVRIGCALC_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define LRC_OK                     0
#define LRC_ERROR_INVALID_ID       1
#define LRC_ERROR_INVALID_CONFIG   4
#define LRC_ERROR_NULL_POINTER     6
#define LRC_ERROR_ARRAY_SIZE       8
#define LRC_ERROR_NOT_INITIALIZED  9
#define LRC_ERROR_INTERNAL         10

/* Shaft slots: index in every per-shaft array (8 per station). */
#define LRC_SHAFT_IP     0
#define LRC_SHAFT_OP     1
#define LRC_SHAFT_MID    2
#define LRC_SHAFT_FA_LH  3
#define LRC_SHAFT_FA_RH  4
#define LRC_SHAFT_RA_LH  5
#define LRC_SHAFT_RA_RH  6
#define LRC_SHAFT_PTO    7

/* Rig types 1..12: see SPEC.md section 3. Torque source: 0 none, 1 RTS, 2 motor. */

/* One shaft: 29 DBL. */
typedef struct {
    double torque_source;        /* 0 not available, 1 RTS, 2 motor torque          */
    double torque_sign;          /* +1 / -1: power positive in the drive direction   */
    double speed_sign;           /* +1 / -1: speed positive for forward rotation      */
    double sgb_count;            /* 0 = no slave gearbox, 1..8 ratios                 */
    double sgb_ratio[8];         /* n_motor / n_UUT                                   */
    double sgb_eff_to_motor[8];  /* efficiency, power UUT -> motor (0.5..1)           */
    double sgb_eff_to_uut[8];    /* efficiency, power motor -> UUT (0.5..1)           */
    double friction_torque;      /* Nm, subtracted from motor torque                  */
} LrcShaftConfig;

/* One station: 40 DBL + 8 x LrcShaftConfig = 272 DBL (2176 bytes). */
typedef struct {
    double rig_type;             /* 1..12                                             */
    double pto_present;          /* 1 = PTO used (rig types 8..12)                    */
    double gear_count;           /* 0..12                                             */
    double gear_ratios[12];      /* transmission ratio per gear, reverse negative     */
    double downstream_ratio;     /* axle x AGB after the transmission, 0 = 1          */
    double expected_front_ratio; /* n_IP / mean front wheels, 0 = no check            */
    double expected_rear_ratio;  /* n_IP / mean rear wheels,  0 = no check            */
    double expected_pto_ratio;   /* n_IP / n_PTO,             0 = no check            */
    double ratio_tolerance_pct;  /* e.g. 2                                            */
    double min_speed_rpm;        /* e.g. 50                                           */
    double min_power_kw;         /* e.g. 0.5                                          */
    double averaging_samples;    /* 1..100, 1 = off                                   */
    double mid_speed_measured;   /* back-to-back: 1 = MID speed input is measured     */
    double b2b_first_ratio;      /* back-to-back: ratio of transmission 1             */
    double agb_rear_share_pct;   /* AGB 4x4, diff lock off: rear power share %, 0 = 70 */
    double split_tolerance_pct;  /* AGB 4x4: allowed split deviation, % points, 0 = 5  */
    double gear_count_2;         /* back-to-back: entries in gear_ratios_2 (0..12)     */
    double gear_ratios_2[12];    /* back-to-back: gear table of transmission 2         */
    LrcShaftConfig shafts[8];
} LrcStationConfig;

/* Results of one station: 36 DBL (flags 0 / 1). */
typedef struct {
    double power_in, power_out, power_loss;            /* kW                          */
    double efficiency, efficiency_valid, efficiency_plausible;
    double flow_mode;                                   /* 0 idle, 1 drive, 2 coast   */
    double efficiency_1, efficiency_2, efficiency_estimated;  /* back-to-back        */
    double ratio_valid, ratio_overall;
    double detected_gear, gear_ratio_error;             /* gear table index, %        */
    double ratio_front, ratio_front_error;
    double ratio_rear, ratio_rear_error;
    double ratio_pto, ratio_pto_error;
    double diff_speed_front, diff_speed_rear;           /* rpm, LH - RH               */
    double split_left_front, split_left_rear, split_front;   /* %                     */
    double pto_power, pto_share;                        /* kW, % of input             */
    double torque_ratio;
    double ratio_t1, ratio_t2;                          /* back-to-back: IP/MID, OP/MID */
    double detected_gear_2, gear_ratio_error_2;         /* back-to-back: transmission 2 */
    double expected_split_front, split_error;           /* AGB 4x4: %, % points       */
    double split_check;                                 /* 0 none, 1 OK, 2 outside    */
    double configured;
} LrcResult;

int32_t LRC_Init(int32_t count);                          /* 1..16 stations */
int32_t LRC_Configure(int32_t id, const LrcStationConfig *config);
int32_t LRC_Reset(int32_t id);                            /* clear averaging */
int32_t LRC_SetDiffLock(int32_t id, int32_t locked);      /* AGB 4x4: 0 off, 1 on */
int32_t LRC_Close(void);

/* One call per loop. Shaft arrays: count x 8, results: count. */
int32_t LRC_Execute(
    int32_t count,
    const double *speed, const double *motor_torque,
    const double *rts_torque, const double *sgb_gear,
    double *shaft_torque, double *shaft_speed, double *shaft_power,
    uint8_t *shaft_source, uint8_t *sgb_gear_used,
    LrcResult *results);

int32_t LRC_GetErrorText(int32_t code, char *buffer, uint32_t size); /* text for any code */
int32_t LRC_GetVersion(uint32_t *major, uint32_t *minor, uint32_t *patch);

#ifdef __cplusplus
}
#endif

#endif /* LVRIGCALC_H */
