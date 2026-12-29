/* Sketch for a non-JS host. Link against a WASM runtime that can call the
 * exports in dlp_logic.h after instantiating dlp_logic.wasm.
 *
 * This file is documentation of the call sequence; it is not a standalone
 * native binary. Replace wasm_* helpers with the host runtime API.
 */

#include "../dlp_logic.h"
#include <stdio.h>
#include <string.h>

/* Host-provided helpers: copy into/out of WASM linear memory. */
extern uint8_t *wasm_memory(void);
extern uint32_t wasm_dlp_engine_new(uint32_t config_ptr, uint32_t config_len);
extern int32_t wasm_dlp_obfuscate(uint32_t handle, uint32_t in_ptr, uint32_t in_len,
                                  uint32_t out_ptr_ptr, uint32_t out_len_ptr);

int example_round_trip(void) {
    const char *config =
        "reverse_mask=21\n"
        "keyword=alpha\n"
        "keyword=bravo\n"
        "keyword=charlie\n"
        "keyword=delta\n"
        "keyword=echo\n"
        "keyword=foxtrot\n";
    const char *input = "secret log line\nuser=alice";

    uint32_t config_len = (uint32_t)strlen(config);
    uint8_t *cfg = dlp_alloc(config_len);
    memcpy(wasm_memory() + (uintptr_t)cfg, config, config_len);

    uint32_t engine = dlp_engine_new(cfg, config_len);
    if (engine == 0) {
        return 1;
    }

    uint32_t in_len = (uint32_t)strlen(input);
    uint8_t *in_ptr = dlp_alloc(in_len);
    memcpy(wasm_memory() + (uintptr_t)in_ptr, input, in_len);

    uint8_t *out_ptr_slot = dlp_alloc(4);
    uint8_t *out_len_slot = dlp_alloc(4);
    int32_t status = dlp_obfuscate(engine, in_ptr, in_len,
                                   (uint8_t **)out_ptr_slot, (size_t *)out_len_slot);
    if (status != 0) {
        return 1;
    }

    /* Host then copies the obfuscated bytes, calls dlp_deobfuscate, and frees. */
    dlp_engine_free(engine);
    dlp_free(cfg, config_len);
    dlp_free(in_ptr, in_len);
    dlp_free(out_ptr_slot, 4);
    dlp_free(out_len_slot, 4);
    return 0;
}
