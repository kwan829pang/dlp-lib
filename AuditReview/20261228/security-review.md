# dlp_logic security review

Date: 2026-12-28  
Scope: native library, CLI, WASM ABI, optional JS loader  
Standard: project.md obfuscation engine; not a cryptographic product

## Verdict

`dlp_logic` is a reversible printable-ASCII obfuscator. Security level depends on the use case and on keeping the 6–12 keywords secret. It is suitable for raising the cost of casual inspection. It is not suitable as encryption, DLP enforcement, or a control for untrusted clients.

## Use-case levels

| Use case | Level | Notes |
|---|---|---|
| Trusted backend embed, config server-side | Moderate | Casual readers see obfuscated logs. Config theft recovers plaintext. |
| CLI pipelines | Low | Keywords on argv; config file written in clear text. |
| Shared archives with distributed config | Low | Intended reverse path. No tamper detection. |
| Browser WASM with client config | Very low | Keys and buffers are inspectable. |
| Edge host with sealed config | Low to moderate | Same transform; isolation is the only extra control. |
| TLS / disk encryption / compliance crypto | Insufficient | Spec bans standard crypto primitives. |

## Findings

### High — obfuscation, not encryption

The cascade is deterministic and keyed only by user keywords plus a small reverse mask (`0..<(1<<N)`, at most 4096 values). Identical records produce identical ciphertext. Control bytes and length remain visible.

### High — secrets stored and rendered in the clear

- `DlpConfig` keeps keywords as `String` and derives `Debug`.
- `Engine` and `LevelTable` derive `Debug`/`Clone`, including substitution tables.
- CLI `config set` writes `keyword=` lines with `fs::write` and default permissions.
- `--keyword` values are visible in process lists and shell history.

### High — no integrity

`deobfuscate` accepts any byte string. Modified ciphertext yields a different printable output with no error.

### Medium — residual memory and WASM ABI

`Engine` retains the last payload in `buf_a`/`buf_b`. WASM `dlp_last_error_ptr` can dangle after a later ABI call. Hosts must treat the C ABI as trusted-caller only.

### Medium — unbounded input

CLI stdin uses `read_to_end`. WASM `in_len` is unchecked. Large inputs can exhaust memory.

### Low — JS loader fetch

`DlpLogic.load(url)` fetches an arbitrary URL and instantiates the module with no integrity check.

### Low — weak keyword policy

Any non-empty string is accepted, including one character or whitespace. A keyword containing a newline cannot round-trip through `to_text`.

## Positive controls

- Library path has no I/O.
- Config validation enforces `N` in `6..=12`, non-empty keywords, and mask width.
- Native cascade is safe Rust.
- Zero third-party dependencies.
- WASM module declares no imports.

## Recommended operational controls

1. Keep config on trusted hosts only.
2. Restrict config file permissions; do not pass keywords on argv.
3. Wrap transport and storage with real encryption and access control.
4. Cap payload size at the host.
5. Do not ship keywords to browsers or other untrusted runtimes.
6. Do not describe output as encrypted in product or compliance language.
