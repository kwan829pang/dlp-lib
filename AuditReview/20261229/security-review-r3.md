# dlp_logic security review (round 3)

Date: 2026-12-29  
Scope: native library, CLI (`cli` feature), WASM ABI, optional JS loader  
Standard: `project.md` obfuscation engine  
Baseline: `20261228/security-review.md`, `20261228/security-review-r2.md`  
Code state: after High-item handling

## Required deployment controls

This project requires TLS on every connection that carries payloads or config.

`dlp_logic` only obfuscates data if that data is disclosed. Obfuscation raises the cost of casual inspection of a leaked copy. Confidentiality and integrity of data in transit belong to TLS. Storage encryption and access control belong to the host.

The library does not implement TLS. A deployment that sends plaintext or obfuscated bytes without TLS is outside the required operating model.

## Verdict

`dlp_logic` is a reversible printable-ASCII obfuscator for disclosed copies. Round 2 High items were handled as decided: the two inherent algorithm limits are documented spec limits, and the public secret surface was reduced. Remaining issues are Medium/Low operational and host-boundary items.

Use this library only together with TLS on the connection. Do not treat obfuscated output as encrypted.

## Prior findings

| Prior finding | Round 3 status | Evidence |
|---|---|---|
| High — obfuscation, not encryption | Accepted spec limit | Cascade unchanged. Docs in `README.md` and `docs/USAGE.md` state the limit. TLS is required on the connection. |
| High — config secrets in the clear | Reduced | `Clone` removed. `LevelTable` is crate-private and not exported. `DlpConfig::keywords` is `pub(crate)`. Config file and `to_text()` remain clear text by design. |
| High — no integrity | Accepted spec limit | `deobfuscate` still returns a printable result for any input. TLS supplies in-transit integrity. Storage integrity is a host control. |
| Medium — residual memory and WASM ABI | Open | Last payload remains in `buf_a`/`buf_b` until `Drop`. Wipe is best-effort. C ABI is trusted-caller only. |
| Medium — unbounded input | Partial | WASM and keyword sources are capped. Native engine and CLI `load_config` remain uncapped. |
| Low — JS loader fetch | Partial | URL fetch requires `{ allowUrl: true }`. Opt-in fetch has no integrity check. TLS is still required if that URL is remote. |
| Low — weak keyword policy | Partial | Whitespace-only and line-break keywords rejected. One-character keywords still accepted. |

## Role split

| Layer | Owner | Purpose |
|---|---|---|
| TLS on the connection | Host / deployment, required | Protect payloads and config in transit |
| Storage encryption and ACLs | Host | Protect stored copies and config files |
| `dlp_logic` obfuscation | This library | Make a disclosed copy harder to read casually |
| Config secrecy | Host | Keywords and reverse mask stay on trusted hosts |

## Use-case levels

| Use case | Level | Notes |
|---|---|---|
| Trusted backend embed, config server-side, TLS on the connection | Moderate | Disclosed copies are obfuscated. Config theft still recovers plaintext. |
| Trusted backend without TLS | Insufficient | Required connection control is missing. |
| Local CLI config tool | Low to moderate | Keywords come from file or stdin. Config file remains clear text. Unix `0600`; Windows ACL is host-owned. |
| Shared archives with distributed config | Low | Intended reverse path. No tamper detection in the library. |
| Browser WASM with client config | Very low | Keys and buffers are inspectable. |
| Edge host with sealed config and TLS | Low to moderate | Same transform; isolation plus TLS are the extra controls. |

## Findings

### Required — TLS on the connection

Any network path that moves payloads or config must use TLS. `dlp_logic` does not provide transport confidentiality or integrity. Docs currently say TLS is outside this crate; that remains true for implementation. Deployment still requires TLS.

### Accepted spec limit — obfuscation of disclosed data

The cascade is deterministic and keyed by 6–12 keywords plus a reverse mask. Identical plaintext yields identical output. Control bytes and length stay visible. This is the intended disclosure control, not a substitute for TLS.

### Accepted spec limit — no library integrity check

`deobfuscate` accepts any byte string. Modified obfuscated bytes yield a different printable output with no error. In-transit tampering is a TLS concern. At-rest tampering is a host concern.

### Medium — config file remains clear text

- CLI `config set` writes `keyword=` lines through `DlpConfig::to_text`.
- Live hosts read that file to embed the engine.
- `to_text()` still returns secret text. Callers must not log it.
- Public API no longer exposes `keywords()`, `Clone` on secret types, or `LevelTable` fields.

### Medium — residual secret memory

- `Engine::run_cascade` leaves the last payload in `buf_a` / `buf_b` until `Drop`.
- Wipe uses `fill(0)` / `replace_range`.
- CLI `config set` does not wipe the in-memory keyword `Vec` after write.
- WASM `dlp_free` deallocates without wiping. JS `loadConfig` leaves config bytes in linear memory until `free()`.

### Medium — remaining unbounded host input

- Native `obfuscate` / `deobfuscate` accept any slice length.
- CLI `load_config` uses `read_to_string` with no size cap.
- `DlpConfig::parse` stores every `keyword=` line before the `6..=12` count check.
- WASM engine table can grow if handles are not freed.

### Medium — WASM ABI remains trusted-caller only

Pointer, length, and handle checks exist. A hostile host can still pass invalid linear-memory pointers. `dlp_last_error_ptr` must be copied before the next error-recording ABI call.

### Low — JS loader integrity

Default `load` rejects URL sources. `{ allowUrl: true }` fetches and instantiates with no byte integrity check.

### Low — Windows config permissions

`restrict_config_permissions` is a no-op off Unix.

### Low — keyword strength

A one-character keyword is still valid if it is not empty, not whitespace-only, and has no line break.

### Low — reverse mask still rendered in some paths

`DlpConfig` / `Engine` `Debug` include `reverse_mask`. `ConfigError::ReverseMask` display includes the provided mask. CLI validate prints `N` only.

## Positive controls

- Default library build has no CLI and no filesystem I/O.
- CLI is gated behind `--features cli` and limited to local config set/validate and `perf`.
- Keywords are loaded from file or stdin, not argv.
- Parse and CLI errors do not echo keyword text or raw config lines.
- Public `Debug` output is redacted. Tests cover this.
- `LevelTable` is not part of the public embed API.
- Config validation enforces `N` in `6..=12`, non-empty / non-whitespace / no line-break keywords, and mask width.
- Native cascade is safe Rust. Zero third-party dependencies.
- WASM module declares no imports. Input sizes are capped.
- Docs state that output is obfuscated and that hosts apply TLS.

## Recommended operational controls

1. Require TLS on every connection that carries payloads or config.
2. Use `dlp_logic` only as disclosure obfuscation for copies that may leak.
3. Keep config on trusted hosts only.
4. Restrict config file permissions on every OS, including Windows ACLs.
5. Do not log `to_text()`, config file contents, or payloads.
6. Encrypt stored copies and apply access control on the host.
7. Cap native payload and config-file size at the host.
8. Do not ship keywords to browsers or other untrusted runtimes.
9. Do not describe output as encrypted.
10. Drop `Engine` promptly after use if process memory may be inspected.
