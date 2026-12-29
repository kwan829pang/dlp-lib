# dlp_logic security review (round 4)

Date: 2026-12-29  
Scope: native library, CLI (`cli` feature), WASM ABI, optional JS loader, `example/` hosts  
Standard: `project.md` obfuscation engine  
Baseline: `AuditReview/20261228/security-review.md`, `AuditReview/20261228/security-review-r2.md`, `AuditReview/20261229/security-review-r3.md`  
Code state: after round-3 remaining-item handling

## Required deployment controls

This project requires TLS on every connection that carries payloads or config.

`dlp_logic` only obfuscates data if that data is disclosed. Obfuscation raises the cost of casual inspection of a leaked copy. Confidentiality and integrity of data in transit belong to TLS. Storage encryption and access control belong to the host.

The library does not implement TLS. A deployment that sends plaintext or obfuscated bytes without TLS is outside the required operating model.

## Verdict

`dlp_logic` remains a reversible printable-ASCII obfuscator for disclosed copies. Round 3 Medium/Low library items were handled in the native crate, CLI, WASM ABI, and JS loader. Remaining issues are host-boundary, residual-memory, and example-host items. The new localhost HTTP example is a deobfuscation oracle for any local caller and is outside the required TLS model unless a production host wraps it.

Use this library only together with TLS on the connection. Do not treat obfuscated output as encrypted.

## Verification

- `cargo test --workspace`, `cargo test -p dlp_logic --features cli`, and `cargo test --release -p dlp_logic` passed.
- WASM smokes `wasm/examples/raw_instantiate.js` and `wasm/examples/js_loader_smoke.js` passed.
- Shipped `wasm/dlp_logic.wasm` SHA-256 matches the current `dlp_logic_wasm` release build. The module declares no imports.
- Fresh Windows `config set` wrote `NUCBOXM3\linux:(R,W)` only. Rewriting a file that already had `Everyone:(R)` left that ACE in place.
- `ConfigError` `Display` redacts the mask. `Debug` printed `ReverseMask { mask: 64, keyword_count: 6 }`.

## Prior findings

| Prior finding | Round 4 status | Evidence |
|---|---|---|
| High — obfuscation, not encryption | Accepted spec limit | Cascade unchanged. Docs state the limit. TLS is required on the connection. |
| High — config secrets in the clear | Reduced / accepted host control | Public `keywords()`, `Clone`, and `LevelTable` remain closed. Config file and `to_text()` stay clear text by design. |
| High — no integrity | Accepted spec limit | `deobfuscate` still returns a printable result for any input. TLS supplies in-transit integrity. |
| Medium — residual memory and WASM ABI | Partial | Workspace is wiped after each cascade. Returned buffers, `*_into` temps, WASM transform `Vec`, and example config text remain. C ABI is trusted-caller only. |
| Medium — unbounded input | Closed for engine/CLI/WASM | Native `MAX_PAYLOAD_LEN` is 16 MiB. CLI config and keyword sources are 64 KiB. WASM I/O is 16 MiB with 64 live handles. Library `DlpConfig::parse` itself is still uncapped. |
| Low — JS loader fetch | Closed for byte pin | URL fetch requires `{ allowUrl: true, expectedBytes }` and exact byte match. TLS is still required if the URL is remote. |
| Low — weak keyword policy | Closed | Keywords shorter than 2 characters are rejected. |
| Low — Windows config permissions | Partial | New files get a current-user ACL. Rewrite does not strip other explicit ACEs. |
| Low — reverse mask rendered | Partial | Public `Debug` is redacted. `ConfigError` `Debug` still prints `mask`. Public getters still return the mask. |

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
| Local CLI config tool | Low to moderate | Keywords come from file or stdin. Config file remains clear text. Fresh Windows ACL is current-user only. |
| Shared archives with distributed config | Low | Intended reverse path. No tamper detection in the library. |
| Browser WASM with client config | Very low | Keys and buffers are inspectable. |
| Edge host with sealed config and TLS | Low to moderate | Same transform; isolation plus TLS are the extra controls. |
| `example/server` localhost HTTP API | Low / demo only | Binds `127.0.0.1`, plain HTTP, no caller auth. Any local process can deobfuscate. |
| Copied HTTP API without TLS or auth | Insufficient | Deobfuscation oracle plus missing required connection control. |

## Findings

### Required — TLS on the connection

Any network path that moves payloads or config must use TLS. `dlp_logic` does not provide transport confidentiality or integrity. The example server and callers use `http://127.0.0.1:8787`. That is acceptable only as a local demo. Production hosts must terminate TLS.

### Accepted spec limit — obfuscation of disclosed data

The cascade is deterministic and keyed by 6–12 keywords plus a reverse mask. Identical plaintext yields identical output. Control bytes and length stay visible. This is the intended disclosure control, not a substitute for TLS.

### Accepted spec limit — no library integrity check

`deobfuscate` accepts any byte string. Modified obfuscated bytes yield a different printable output with no error. In-transit tampering is a TLS concern. At-rest tampering is a host concern.

### Medium — config file remains clear text

- CLI `config set` writes `keyword=` lines through `DlpConfig::to_text`.
- Live hosts read that file to embed the engine.
- `to_text()` still returns secret text. Callers must not log it.
- Public API still does not expose `keywords()`, `Clone` on secret types, or `LevelTable` fields.

### Medium — residual secret memory

Closed since round 3:

- `Engine::run_cascade` now wipes `buf_a` / `buf_b` after each call.
- CLI `config set` wipes the in-memory keyword `Vec` and `to_text` buffer.
- WASM `dlp_free` wipes before deallocate. JS `loadConfig` frees the config buffer after load.

Still open:

- Wipe uses `fill(0)` plus volatile first/last stores. It is best-effort, not a cryptographic wipe.
- `obfuscate` / `deobfuscate` return a new `Vec` that is dropped without wiping.
- `obfuscate_into` / `deobfuscate_into` build that temporary `Vec`, then `output.clear()` without wiping residual capacity.
- WASM `transform` copies the result, then drops the engine `Vec` without wiping.
- `example/server` and `example/rust-embed` leave config file text in memory after parse.
- Level tables remain in `Engine` until `Drop`.

### Medium — Windows config ACL rewrite is incomplete

- New CLI config files are restricted to the current user with `(R,W)`.
- `restrict_windows_acl` runs `/inheritance:r` and `/grant:r` for the current user. It does not reset other explicit ACEs.
- Observed: a file that already had `Everyone:(R)` kept `Everyone:(R)` after `config set` rewrote it.
- Permissions are applied after the secret write, so a short window exists on create and overwrite.
- `example/dlp.cfg` keeps inherited demo ACLs, including `BUILTIN\Users:(RX)`.

### Medium — example HTTP API is an unauthenticated deobfuscation oracle

- `example/server` loads `example/dlp.cfg` and serves `POST /v1/obfuscate` and `POST /v1/deobfuscate`.
- Bind is `127.0.0.1:8787`. There is no TLS and no caller authentication.
- Any local process that can open that port can recover plaintext for any obfuscated payload the server accepts.
- Callers honor `DLP_API` and default to plain HTTP.
- Demo docs state the bind and TLS requirement. Copying this host into a shared or remote deployment is insufficient.

### Medium — WASM ABI remains trusted-caller only

Pointer, length, handle, 16 MiB, and 64-handle checks exist. A hostile host can still pass in-range pointers that do not match the intended buffer. `dlp_last_error_ptr` must be copied before the next error-recording ABI call.

### Low — library config parse is uncapped

- Native engine payloads and WASM config lengths are capped.
- `DlpConfig::parse` accepts any `&str` length. Keyword strings have no maximum length.
- CLI and the example server cap files at 64 KiB, then read with `read_to_string`. A file that grows after `metadata` can exceed the cap.
- `example/rust-embed` reads the config with no size cap.

### Low — reverse mask still visible on some paths

- `DlpConfig` / `Engine` `Debug` omit `reverse_mask`.
- `DlpConfig::reverse_mask` and `Engine::reverse_mask` still return the value.
- `ConfigError` derives `Debug` and stores `mask`. Observed `Debug` output included `mask: 64`.
- CLI `--mask` remains on argv.

### Low — JS loader integrity is a byte pin, not a digest

Default `load` rejects URL sources. `{ allowUrl: true }` also requires `expectedBytes` and rejects a mismatch. The loader does not compute a digest. TLS is still required if that URL is remote.

## Positive controls

- Default library build has no CLI and no filesystem I/O.
- CLI is gated behind `--features cli` and limited to local config set/validate and `perf`.
- Keywords are loaded from file or stdin, not argv.
- Parse, CLI, and WASM errors do not echo keyword text or raw config lines. `Display` does not echo the reverse mask.
- Public `Debug` output is redacted, including the reverse mask. Tests cover this.
- `LevelTable` is crate-private. Secret types do not implement `Clone`.
- Config validation enforces `N` in `6..=12`, keywords of at least 2 characters, non-whitespace, no line-break, and mask width.
- Native cascade is safe Rust. The library crate has zero third-party dependencies.
- Native payloads above 16 MiB return `EngineError::InputTooLarge`.
- WASM module declares no imports. Input sizes and live handles are capped. Shipped artifact matches the current release build.
- JS URL fetch is off unless opted in and pinned to expected bytes.
- Docs state that output is obfuscated and that hosts apply TLS.

## Recommended operational controls

1. Require TLS on every connection that carries payloads or config.
2. Use `dlp_logic` only as disclosure obfuscation for copies that may leak.
3. Keep config on trusted hosts only.
4. Restrict config file permissions on every OS. On Windows, reset leftover ACEs before rewrite, including `Everyone` and broad group grants.
5. Do not log `to_text()`, config file contents, `ConfigError` `Debug`, or payloads.
6. Encrypt stored copies and apply access control on the host.
7. Cap native config-file size at the host when calling `DlpConfig::parse` directly.
8. Do not ship keywords to browsers or other untrusted runtimes.
9. Do not expose `example/server` beyond localhost, and do not treat that demo as a production API.
10. Do not describe output as encrypted.
11. Drop `Engine` promptly after use if process memory may be inspected. Wipe returned payload buffers in the host if needed.
