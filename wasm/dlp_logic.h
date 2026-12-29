#ifndef DLP_LOGIC_H
#define DLP_LOGIC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Allocate `len` bytes in module linear memory. Returns NULL on failure.
 * `len` must be <= 16 MiB. */
uint8_t *dlp_alloc(size_t len);

/* Wipe, then free a buffer returned by dlp_alloc or an obfuscate/deobfuscate call. */
void dlp_free(uint8_t *ptr, size_t len);

/* Parse config text and create an engine. Returns 0 on failure.
 * `config_len` must be <= 16 MiB. At most 64 live handles. Pointer ranges
 * must lie in current linear memory. The ABI remains trusted-caller. */
uint32_t dlp_engine_new(const uint8_t *config_ptr, size_t config_len);

/* Drop an engine handle and wipe its tables and workspace. */
void dlp_engine_free(uint32_t handle);

/* Status 0 = success. On success, *out_ptr / *out_len describe a host-owned buffer.
 * `in_len` must be <= 16 MiB. Input and output pointer ranges must lie in
 * current linear memory. */
int32_t dlp_obfuscate(uint32_t handle,
                      const uint8_t *in_ptr,
                      size_t in_len,
                      uint8_t **out_ptr,
                      size_t *out_len);

int32_t dlp_deobfuscate(uint32_t handle,
                        const uint8_t *in_ptr,
                        size_t in_len,
                        uint8_t **out_ptr,
                        size_t *out_len);

/* UTF-8 error bytes, not NUL-terminated. Valid until the next ABI call that
 * records an error. Copy immediately. */
const uint8_t *dlp_last_error_ptr(void);
size_t dlp_last_error_len(void);

#ifdef __cplusplus
}
#endif

#endif
