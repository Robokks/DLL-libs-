#ifndef LVPROFILE_H
#define LVPROFILE_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct Step {
    uint32_t id;
    int32_t gear;
    uint32_t interlock;
    uint32_t block;
    uint32_t repeats;
    double speed;
    double torque;
    double speed_ramp;
    double torque_ramp;
    uint64_t dwell_ms;
    uint32_t log_ramp_ms;
    uint32_t log_deramp_ms;
    uint32_t log_dwell_ms;
} Step;
typedef struct Config {
    uint32_t cycles;
    uint32_t drive_off_shift;
    double gear_rpm;
    double zero_torque;
    double gear_speed_tol;
    double gear_ramp;
    double recovery_speed_ramp;
    double recovery_torque_ramp;
    uint64_t max_gap_ms;
    uint64_t handshake_timeout_ms;
    double speed_limit;
    double torque_limit;
    double speed_tolerance;
    double torque_tolerance;
} Config;
typedef struct ProfileIn {
    uint64_t now_ms;
    uint64_t command_id;
    uint32_t command;
    uint32_t jump_step;
    int32_t actual_gear;
    double actual_speed;
    double actual_torque;
    uint32_t feedback_valid;
    uint32_t drive_ready;
    uint32_t drive_off;
    uint32_t drive_permit;
    uint32_t shift_safe;
    uint64_t ack_id;
    uint32_t ack_kind;
    uint32_t ack_ok;
    uint32_t external_fault;
    uint32_t ramp_phase;
    uint32_t speed_phase;
    uint32_t torque_phase;
    uint32_t internal_enable;
    uint32_t internal_scurve;
    double override_speed;
    double override_torque;
    uint64_t override_dwell_ms;
    double override_speed_ramp;
    double override_torque_ramp;
    uint32_t dwell_hold;
} ProfileIn;
typedef struct ProfileOut {
    uint32_t state;
    uint32_t step_id;
    uint32_t block_id;
    uint32_t block_cycle;
    uint32_t profile_cycle;
    int32_t gear;
    uint32_t interlock;
    uint64_t request_id;
    uint32_t request_kind;
    uint64_t command_ack;
    int32_t command_result;
    double speed;
    double torque;
    double speed_ramp;
    double torque_ramp;
    uint32_t valid;
    uint32_t drive_on;
    uint32_t drive_off;
    uint64_t dwell_ms;
    uint64_t remaining_ms;
    uint64_t total_dwell_ms;
    uint32_t log_trigger;
    uint64_t log_id;
    uint64_t ramp_count;
    uint64_t deramp_count;
    double speed_error;
    double torque_error;
    uint32_t monitor_valid;
    uint32_t timing_gap;
    uint32_t checkpoint_request;
    double internal_speed;
    double internal_torque;
    uint32_t internal_valid;
    uint32_t internal_over;
    uint64_t speed_ramps;
    uint64_t speed_deramps;
    uint64_t torque_ramps;
    uint64_t torque_deramps;
    double speed_avg;
    double torque_avg;
    double speed_max_error;
    double torque_max_error;
    double speed_within_pct;
    double torque_within_pct;
    uint64_t monitor_samples;
    uint64_t total_elapsed_ms;
    uint64_t loop_ms;
    uint64_t max_loop_ms;
    uint64_t missed_loops;
    double execution_us;
    double max_execution_us;
    uint32_t timeout;
    uint32_t override_active;
} ProfileOut;
typedef struct ShutdownConfig {
    double torque_ramp;
    double speed_ramp;
    double torque_tol;
    double speed_tol;
    uint64_t stable_ms;
    uint64_t timeout_ms;
    uint32_t drive_off_enable;
} ShutdownConfig;
typedef struct ShutdownIn {
    uint64_t now_ms;
    uint64_t start_id;
    uint32_t reset;
    double actual_speed;
    double actual_torque;
    double current_speed;
    uint32_t feedback_valid;
    uint32_t drive_off;
    uint32_t drive_permit;
    uint32_t emergency;
} ShutdownIn;
typedef struct ShutdownOut {
    uint32_t stage;
    double speed;
    double torque;
    double speed_ramp;
    double torque_ramp;
    uint32_t valid;
    uint32_t drive_off;
    uint32_t completed;
    int32_t error;
} ShutdownOut;
typedef struct RatioIn {
    double input_rpm;
    double output_rpm;
    double expected;
    double tolerance_pct;
    double min_rpm;
    uint32_t enabled;
    uint32_t valid;
    uint32_t shifting;
} RatioIn;
typedef struct RatioOut {
    double ratio;
    double error_pct;
    double expected_output;
    uint32_t valid;
    uint32_t within;
} RatioOut;
typedef struct PowerPoint {
    double rpm;
    double torque;
    double direction;
    uint32_t valid;
} PowerPoint;
typedef struct Boundary {
    uint32_t first;
    uint32_t count;
    double min_kw;
} Boundary;
typedef struct BoundaryPort {
    uint32_t point;
    int32_t direction;
} BoundaryPort;
typedef struct PowerOut {
    double input_kw;
    double output_kw;
    double loss_kw;
    double efficiency;
    uint32_t valid;
    uint32_t above100;
} PowerOut;
typedef struct Checkpoint {
    uint64_t fingerprint;
    uint32_t step_id;
    uint32_t cycle;
    uint32_t block_cycle;
    uint64_t dwell_ms;
    uint64_t total_dwell_ms;
    uint64_t elapsed_ms;
    uint64_t speed_ramps;
    uint64_t speed_deramps;
    uint64_t torque_ramps;
    uint64_t torque_deramps;
} Checkpoint;
typedef struct Profile Profile;
typedef struct Shutdown Shutdown;
Profile* LVP_CreateProfile(const Step*,uint32_t,const Config*,uint64_t);
void LVP_DestroyProfile(Profile*);
int32_t LVP_GetCheckpoint(const Profile*,Checkpoint*);
int32_t LVP_RestoreCheckpoint(Profile*,const Checkpoint*);
int32_t LVP_ExecuteProfile(Profile*,const ProfileIn*,ProfileOut*);
Shutdown* LVP_CreateShutdown(const ShutdownConfig*);
void LVP_DestroyShutdown(Shutdown*);
int32_t LVP_ExecuteShutdown(Shutdown*,const ShutdownIn*,ShutdownOut*);
int32_t LVP_MonitorGearRatio(const RatioIn*,RatioOut*,uint32_t);
int32_t LVP_CalculatePowerEfficiency(const PowerPoint*,uint32_t,const BoundaryPort*,uint32_t,const Boundary*,PowerOut*,uint32_t);
#ifdef __cplusplus
}
#endif
#endif
