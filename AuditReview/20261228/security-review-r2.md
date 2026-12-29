# dlp_logic security review (round 2)

Date: 2026-12-28  
Scope: native library, CLI (`cli` feature), WASM ABI, optional JS loader  
Standard: `project.md` obfuscation engine; not a cryptographic product  
Baseline: `20261228/security-review.md`  
Code state: post-hardening tree

## Verdict

`dlp_logic` remains a reversible printable-ASCII obfuscator. Hardening closed the earlier secret-rendering, argv, parse-echo, WASM size, and default URL-fetch issues. It is still not encryption, DLP enforcement, or a control for untrusted clients. Security still depends on keeping the 6–12 keywords and reverse mask secret, plus host TLS and storage controls.

## Prior findings

| Prior finding | Status | Evidence |
|---|---|---|
| High — obfuscation, not encryption | Open | Cascade unchanged. Deterministic. Control bytes and length remain visible. |
| High — secrets stored and rendered in the clear | Partial | `Debug` is redacted. `--keyword` removed. Unix config write uses `0600`. Config file and `to_text()` still hold keywords in clear text. Windows write uses default ACL. |
| High — no integrity | Open | `deobfuscate` still accepts any byte string. |
| Medium — residual memory and WASM ABI | Partial | `Drop` wipes config, tables, and workspace. `Engine` still keeps the last payload in `buf_a`/`buf_b` until drop. `dlp_last_error_ptr` is stable until the next error-recording ABI call; lifetime is documented. C ABI is still trusted-caller only. |
| Medium — unbounded input | Partial | WASM `config_len` / `in_len` / `dlp_alloc` capped at 16 MiB. Keyword file/stdin capped at 64 KiB. Native `Engine` and CLI `load_config` still have no payload/config-file cap. |
| Low — JS loader fetch | Partial | URL fetch requires `{ allowUrl: true }`. Opt-in fetch still has no integrity check. |
| Low — weak keyword policy | Partial | Whitespace-only and newline keywords rejected. One-character keywords still accepted. |

## Use-case levels

| Use case | Level | Notes |
|---|---|---|
| Trusted backend embed, config server-side | Moderate | Casual readers see obfuscated logs. Config theft recovers plaintext. |
| Local CLI config tool | Low to moderate | Keywords no longer on argv. Config file remains clear text. Unix mode `0600`; Windows ACL is host-owned. |
| Shared archives with distributed config | Low | Intended reverse path. No tamper detection. |
| Browser WASM with client config | Very low | Keys and buffers are inspectable. |
| Edge host with sealed config | Low to moderate | Same transform; isolation is the only extra control. |
| TLS / disk encryption / compliance crypto | Insufficient | Spec bans standard crypto primitives. Host must supply these. |

## Findings

### High — obfuscation, not encryption

The cascade is still deterministic and keyed only by user keywords plus a reverse mask (`0..<(1<<N)`, at most 4096 values). Identical records produce identical output. `\n`, `\t`, `\r`, and length remain visible.

### High — config secrets persist in clear text

- CLI `config set` writes `keyword=` lines through `DlpConfig::to_text`.
- Live hosts must read that file to embed the engine.
- `DlpConfig::keywords` and `to_text` still return secret strings. Docs say not to log them; the API cannot prevent a host log.
- `Clone` on `DlpConfig`, `Engine`, and `LevelTable` copies key-derived state.
- `LevelTable` fields `forward_table` / `reverse_table` remain public.

### High — no integrity

`deobfuscate` accepts any byte string. Modified obfuscated bytes yield a different printable output with no error.

### Medium — residual secret memory

- `Engine::run_cascade` leaves the last payload in `buf_a` / `buf_b` until `Drop`.
- Wipe uses `fill(0)` / `replace_range` and is best-effort, not `write_volatile`.
- CLI `config set` does not wipe the in-memory keyword `Vec` or `to_text` buffer after write.
- WASM `dlp_free` deallocates without wiping. JS `loadConfig` leaves config bytes in linear memory until `free()`.
- `dlp_engine_new` failure paths drop `DlpConfig` (wiped) but do not wipe the host-copied config buffer.

### Medium — remaining unbounded host input

- Native `obfuscate` / `deobfuscate` accept any slice length.
- CLI `load_config` uses `read_to_string` with no size cap.
- `DlpConfig::parse` stores every `keyword=` line before the `6..=12` count check.
- WASM engine table can grow with repeated `dlp_engine_new` if handles are not freed.

### Medium — WASM ABI remains trusted-caller only

Pointer, length, and handle checks exist, but a hostile host can still pass out-of-range linear-memory pointers. `dlp_last_error_ptr` must be copied before the next error-recording ABI call.

### Low — JS loader integrity

Default `load` rejects URL sources. `{ allowUrl: true }` still fetches and instantiates with no byte integrity check.

### Low — Windows config permissions

`restrict_config_permissions` is a no-op off Unix. A Windows config file keeps the process default ACL.

### Low — keyword strength

A one-character keyword is still valid if it is not empty, not whitespace-only, and has no line break.

### Low — reverse mask still rendered in some paths

`DlpConfig` / `Engine` `Debug` include `reverse_mask`. `ConfigError::ReverseMask` display includes the provided mask. CLI validate no longer prints the mask.

## Positive controls

- Default library build has no CLI and no filesystem I/O.
- CLI is gated behind `--features cli` and limited to local config set/validate and `perf`.
- Keywords are loaded from file or stdin, not argv.
- Parse and CLI errors no longer echo keyword text or raw config lines.
- `Debug` for `DlpConfig`, `Engine`, and `LevelTable` is redacted. Tests cover this.
- Config validation enforces `N` in `6..=12`, non-empty / non-whitespace / no line-break keywords, and mask width.
- Native cascade is safe Rust. Zero third-party dependencies.
- WASM module declares no imports. Input sizes are capped. `dlp_engine_free` drops the engine and runs `Drop` wipe.
- Docs state the output is obfuscated, not encrypted, and that hosts must apply TLS.

## Recommended operational controls

1. Keep config on trusted hosts only.
2. Restrict config file permissions on every OS, including Windows ACLs.
3. Do not log `keywords()`, `to_text()`, config file contents, or payloads.
4. Wrap transport and storage with real encryption and access control.
5. Cap native payload and config-file size at the host.
6. Do not ship keywords to browsers or other untrusted runtimes.
7. Do not describe output as encrypted in product or compliance language.
8. Wipe or drop `Engine` promptly after use if process memory may be inspected.
