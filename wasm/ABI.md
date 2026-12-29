# dlp_logic WASM ABI

Target: `wasm32-unknown-unknown`. The module imports nothing. Hosts instantiate `dlp_logic.wasm` and call the C exports below. Linear memory is exported as `memory`.

## Status codes

- `0` success
- non-zero failure; read `dlp_last_error_ptr` / `dlp_last_error_len`

## Exports

| Export | Signature | Notes |
|---|---|---|
| `dlp_alloc` | `(len: usize) -> ptr` | Host copies bytes into this buffer. `len` must be `<= 16 MiB` |
| `dlp_free` | `(ptr, len)` | Wipes, then frees buffers from `dlp_alloc` or transform calls |
| `dlp_engine_new` | `(config_ptr, config_len) -> handle` | `0` on failure. `config_len` must be `<= 16 MiB`. At most 64 live handles |
| `dlp_engine_free` | `(handle)` | Releases and wipes engine tables and workspace |
| `dlp_obfuscate` | `(handle, in_ptr, in_len, out_ptr_ptr, out_len_ptr) -> status` | Writes a newly allocated output buffer. `in_len` must be `<= 16 MiB` |
| `dlp_deobfuscate` | same as obfuscate | Inverse cascade |
| `dlp_last_error_ptr` | `() -> ptr` | UTF-8 message, not NUL-terminated. Valid until the next ABI call that records an error; copy immediately |
| `dlp_last_error_len` | `() -> len` | Message length |

Pointer width follows the WASM module (`i32` on `wasm32`).

The module rejects pointer ranges that fall outside current linear memory. The C ABI remains trusted-caller: a hostile host can still pass in-range pointers that do not match the intended buffer. `dlp_last_error_ptr` must be copied before the next error-recording ABI call.

## Call sequence

1. Instantiate `dlp_logic.wasm`.
2. `cfg = dlp_alloc(config_len)` and copy the shared config text into memory.
3. `engine = dlp_engine_new(cfg, config_len)`. Abort if `engine == 0`. Free or wipe the config buffer after a successful load.
4. Allocate the input buffer, call `dlp_obfuscate` or `dlp_deobfuscate`.
5. Copy `out_len` bytes from `out_ptr`, then `dlp_free(out_ptr, out_len)`.
6. `dlp_engine_free(engine)` and free remaining host-allocated buffers.

Config text is the same line-oriented format used by the native library:

```text
reverse_mask=21
keyword=alpha
keyword=bravo
keyword=charlie
keyword=delta
keyword=echo
keyword=foxtrot
```

The optional JS loader in `dlp_logic.js` wraps this ABI. Hosts may skip the loader and call the exports directly. See `examples/raw_instantiate.js` and `examples/raw_host.c`.

`config_len`, `in_len`, and `dlp_alloc` lengths above `16 MiB` are rejected. Error messages never include keyword text, reverse mask values, or payload bytes. Do not ship config text to untrusted WASM hosts. TLS is required on every connection that carries payloads or config. This module does not implement TLS. Hosts still apply storage encryption outside this module.
