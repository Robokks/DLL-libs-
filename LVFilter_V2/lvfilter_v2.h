#ifndef LVFILTER_V2_H
#define LVFILTER_V2_H
#include <stdint.h>
#ifdef _WIN32
#define V2_API __declspec(dllexport)
#define V2_CALL __cdecl
#else
#define V2_API __attribute__((visibility("default")))
#define V2_CALL
#endif
#ifdef __cplusplus
extern "C" {
#endif
/* mode: 0 initialize, 1 process, 2 release, 3 auto. reset: 0 or 1.
   Configuration: six DBLs per channel [type, fs, f1, f2, window, alpha].
   Lengths are element counts, not bytes. All buffers caller-owned. */
V2_API int32_t V2_CALL LVF_AutoFilter(uint32_t id, int32_t mode, int32_t reset,
    const double *input, int32_t input_len, const double *config, int32_t config_len,
    double *output, int32_t output_len);
#ifdef __cplusplus
}
#endif
#endif
