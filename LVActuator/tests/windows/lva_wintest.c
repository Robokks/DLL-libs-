/* Windows load test: loads the DLL like LabVIEW does (LoadLibrary +
 * GetProcAddress, C calling convention) and runs one engage cycle plus the probe.
 * Build: zig cc -target x86_64-windows-gnu lva_wintest.c -o lva_wintest.exe
 * Run:   lva_wintest.exe <path to dll>     (exit code 0 = all checks passed)  */
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "../../lvactuator.h"

#define N 4
static int failures = 0;
#define CHECK(cond, what) do { if (cond) printf("  ok    %s\n", what); \
    else { printf("  FAIL  %s\n", what); failures++; } } while (0)

typedef int32_t (*VersionFn)(uint32_t *, uint32_t *, uint32_t *);
typedef int32_t (*InitFn)(int32_t);
typedef int32_t (*ConfigureFn)(int32_t, const LvaActuatorConfig *);
typedef int32_t (*ExecuteFn)(uint32_t, uint8_t, uint8_t, int32_t, const int8_t *,
    const uint8_t *, const uint8_t *, const uint8_t *, const uint8_t *, const uint8_t *,
    uint8_t *, uint8_t *, uint8_t *, uint32_t *, uint32_t *, uint8_t *, uint32_t *,
    uint32_t *, uint16_t *, uint8_t *, uint8_t *, uint32_t *, uint8_t *, uint16_t *);
typedef int32_t (*ProbeFn)(int32_t, uint32_t *, uint32_t *, uint32_t *);
typedef int32_t (*TextFn)(uint32_t, char *, uint32_t);
typedef int32_t (*CloseFn)(void);

int main(int argc, char **argv) {
    const char *path = argc > 1 ? argv[1] : "lvactuator.dll";
    HMODULE dll = LoadLibraryA(path);
    printf("LoadLibrary(%s)\n", path);
    if (!dll) { printf("  FAIL  cannot load (error %lu)\n", GetLastError()); return 1; }
#define GET(type, name) type name = (type)GetProcAddress(dll, #name); CHECK(name != NULL, "export " #name)
    GET(VersionFn, LVA_GetVersion); GET(InitFn, LVA_Init); GET(ConfigureFn, LVA_Configure);
    GET(ExecuteFn, LVA_Execute); GET(ProbeFn, LVA_GetProbe); GET(TextFn, LVA_GetLocationText);
    GET(CloseFn, LVA_Close);
    if (failures) return 1;

    uint32_t major, minor, patch;
    LVA_GetVersion(&major, &minor, &patch);
    printf("  info  version %u.%u.%u\n", major, minor, patch);

    LvaActuatorConfig config;
    memset(&config, 0, sizeof config);
    config.medium = 1; config.acting_type = 1; config.feedback_count = 2; config.fault_type_enable = 0xFF;
    for (int c = 0; c < 3; c++) {
        LvaCommandSettings *s = &config.commands[c];
        s->solenoid_on_time_ms = 500; s->feedback_delay_ms = 2000; s->feedback_mode = 1;
        s->feedback_check_enable = 1; s->fault_enable = 1;
    }
    CHECK(LVA_Init(N) == 0, "LVA_Init(4)");
    for (int i = 0; i < N; i++) CHECK(LVA_Configure(i, &config) == 0, "LVA_Configure");

    int8_t command[N] = {-1, -1, -1, -1};
    uint8_t engaged[N] = {0}, disengaged[N] = {1, 1, 1, 1}, mid[N] = {0}, interlock[N] = {1, 1, 1, 1}, permissive[N] = {1, 1, 1, 1};
    uint8_t engage[N], disengage[N], task_over[N], position[N], error[N], retry[N], warning[N];
    uint32_t sol[N], fb[N], travel[N], cycles[N], retry_total[N];
    uint16_t fault[N], first_out;
#define RUN(t) LVA_Execute(t, 1, 0, N, command, engaged, disengaged, mid, interlock, permissive, \
    engage, disengage, task_over, sol, fb, position, travel, cycles, fault, error, retry, retry_total, warning, &first_out)
    CHECK(RUN(1000) == 0, "LVA_Execute start-up");
    RUN(1005);
    command[3] = 1;
    CHECK(RUN(1010) == 0, "LVA_Execute engage");
    CHECK(engage[3] == 1 && engage[0] == 0, "actuator 3 engage output ON");
    CHECK(sol[3] == 500 && fb[3] == 2000, "timers 500 / 2000 ms");

    uint32_t location[N], il[N], time_ms[N];
    CHECK(LVA_GetProbe(N, location, il, time_ms) == 0, "LVA_GetProbe");
    CHECK(location[3] == 1201 && il[3] == 6, "probe 1201 / interlock 6 (engage pulse, waiting feedback)");
    char text[100];
    LVA_GetLocationText(location[3], text, sizeof text);
    printf("  info  location text: %s\n", text);

    disengaged[3] = 0; engaged[3] = 1;
    RUN(1250);
    CHECK(task_over[3] == 1 && position[3] == 2 && travel[3] == 240, "task over, engaged, travel 240 ms");
    LVA_GetProbe(N, location, il, time_ms);
    CHECK(location[3] == 2001, "probe 2001 (monitoring)");
    CHECK(LVA_GetProbe(3, location, il, time_ms) == 8, "wrong count -> ARRAY_SIZE");
    CHECK(LVA_Close() == 0, "LVA_Close");
    FreeLibrary(dll);
    printf("%s (%d failures)\n", failures ? "FAILED" : "ALL CHECKS PASSED", failures);
    return failures ? 1 : 0;
}
