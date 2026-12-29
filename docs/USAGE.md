# dlp_logic usage

## Overview

`dlp_logic` obfuscates printable ASCII (`0x20`–`0x7E`) with a cascade of 6–12 keyword tables. The crate is a library first: other Rust projects embed `DlpConfig` and `Engine` in memory. Live hosts load a CLI-generated config file and call the library or WASM ABI. The CLI is a local operator tool for writing and validating config, plus native `perf`. Live mode does not enable the CLI.

Control bytes and other non-alphabet bytes (`\n`, `\t`, `\r`, `0x7F`, and values `>= 0x80`) pass through unchanged so logs and JSON keep their structure. Obfuscation is reversible with the same config.

## Spec limits

These limits are required by the algorithm in [`project.md`](../project.md). They are not defects to close inside this crate.

- Output is reversible obfuscation, not encryption. Identical plaintext yields identical obfuscated output. Control bytes and payload length stay visible.
- `deobfuscate` does not detect tampering. Modified obfuscated bytes restore a different printable result with no error.
- TLS is required on every connection that carries payloads or config. This crate does not implement TLS. Storage encryption and access control remain host controls.
- Do not describe the output as encrypted in product or compliance language.
- Do not ship keywords or config to browsers or other untrusted runtimes.

## Prerequisites

- Rust toolchain (`rustc` / `cargo`)
- Optional WASM build: target `wasm32-unknown-unknown`
- Optional WASM smoke tests: Node.js 18+ (`WebAssembly.instantiate`)

## Setup

Default build produces the library only:

```text
cargo build -p dlp_logic --release
```

Build the local CLI binary with the `cli` feature:

```text
cargo build -p dlp_logic --release --features cli
```

Run functional tests:

```text
cargo test
cargo test --release
cargo test -p dlp_logic --features cli
```

Build the WASM module:

```text
rustup target add wasm32-unknown-unknown
cargo build -p dlp_logic_wasm --target wasm32-unknown-unknown --release
```

Copy the release artifact to the documented host path:

```text
target/wasm32-unknown-unknown/release/dlp_logic_wasm.wasm  ->  wasm/dlp_logic.wasm
```

Native `cargo build` and `cargo test` do not require the WASM target.

## Config

Rules:

- 6 to 12 keywords
- every keyword has at least 2 characters, is not whitespace-only, and contains no `\n` or `\r`
- `reverse_mask` is in `0 .. (1 << N)`, where `N` is the keyword count

Shared text format (CLI, library, and WASM):

```text
reverse_mask=21
keyword=alpha
keyword=bravo
keyword=charlie
keyword=delta
keyword=echo
keyword=foxtrot
```

Write keywords to a local file, one keyword per line, then set and validate config with the CLI binary:

```text
cargo run -p dlp_logic --release --features cli -- config set --out dlp.cfg --mask 21 --keywords-file keywords.txt
cargo run -p dlp_logic --release --features cli -- config validate --config dlp.cfg
```

`--keywords-stdin` is accepted in place of `--keywords-file`. Keywords must not be passed on argv. `--mask` accepts decimal or `0x` hex. Invalid keyword counts, empty, short, or whitespace-only keywords, line breaks, and out-of-range masks exit non-zero with a clear error that does not echo keyword text or the provided reverse mask.

CLI config files and keyword sources are capped at 64 KiB. On Unix the CLI writes the config with mode `0600`. On Windows the CLI disables inheritance and grants the current user read/write only. Keep the config file on trusted hosts only. The file and `DlpConfig::to_text` contain keywords in clear text; embedders must not log them. `DlpConfig`, `Engine`, and the internal level tables do not implement `Clone`. Public `Debug` output is redacted, including the reverse mask. `LevelTable` is not part of the public embed API.

## Use from another Rust project

Add a path dependency:

```toml
[dependencies]
dlp_logic = { path = "../rust_dlp/crates/dlp_logic" }
```

Embedders call the library only. The CLI, filesystem, and WASM crate are optional. Live hosts read the generated config file themselves; the library parses the text in memory and does not open files.

```rust
use dlp_logic::{DlpConfig, Engine};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string("dlp.cfg")?;
    let config = DlpConfig::parse(&text)?;
    let mut engine = Engine::new(&config)?;
    let cipher = engine.obfuscate(b"secret log line\nuser=alice")?;
    let plain = engine.deobfuscate(&cipher)?;
    assert_eq!(plain, b"secret log line\nuser=alice");
    Ok(())
}
```

Convenience helpers `dlp_logic::obfuscate` and `dlp_logic::deobfuscate` accept `&[&str]` keywords directly. Native `Engine` transforms reject payloads larger than `16 MiB` (`dlp_logic::MAX_PAYLOAD_LEN`). Drop `Engine` promptly after use if process memory may be inspected.

Workspace demo:

```text
cargo run -p dlp_logic --example embed
```

Host integration cases (HTTP API, Rust embed, web/JS, C#, C++): [`example/README.md`](../example/README.md).

## Use the CLI

After `cargo build -p dlp_logic --release --features cli`, the binary is `dlp_logic` (`dlp_logic.exe` on Windows). The CLI writes and validates config and runs `perf`. Live obfuscate/deobfuscate stay in the library and WASM.

Performance mode is opt-in and native-only:

```text
dlp_logic perf --config dlp.cfg [--case P4] [--iters 100] [--warmup 10] [--strict-perf]
```

Defaults: `--iters 100`, `--warmup 10`. Omitting `--case` runs P1–P8. Output is a compact table:

```text
case  N  bytes     median_ns    MB/s   roundtrip
P4    12 1048576   18234000     54.8   PASS
```

Exit codes:

- `0` every selected case passed correctness and allocation gates
- `1` correctness/allocation failure or invalid arguments/config
- `2` `--strict-perf` was set and one or more cases were `BELOW_TARGET`

`BELOW_TARGET` prints a warning and still exits `0` unless `--strict-perf` is set. Throughput floors apply only to the spec cases (`P4`/`P5` at `N=12`, `P1` at `N=12`, `P7` at `N=6`).

CLI stdout and stderr print metadata only: output path, `N`, and timings.

## Use WASM without JS

Instantiate `wasm/dlp_logic.wasm` in any WASM runtime. The module imports nothing. Call the C ABI documented in [`wasm/ABI.md`](../wasm/ABI.md) and [`wasm/dlp_logic.h`](../wasm/dlp_logic.h):

1. `cfg = dlp_alloc(config_len)` and copy the config text into linear memory
2. `engine = dlp_engine_new(cfg, config_len)` (`0` means failure; read `dlp_last_error_*` and copy immediately)
3. Free the config buffer after a successful load
4. Allocate input, call `dlp_obfuscate` or `dlp_deobfuscate`
5. Copy the output buffer, then `dlp_free`
6. `dlp_engine_free(engine)`

`config_len`, `in_len`, and `dlp_alloc` lengths above `16 MiB` are rejected. At most 64 live engine handles are accepted. Pointer ranges outside current linear memory are rejected. The C ABI remains trusted-caller.

Raw examples:

- [`wasm/examples/raw_instantiate.js`](../wasm/examples/raw_instantiate.js) — Node `WebAssembly.instantiate`, no loader
- [`wasm/examples/raw_host.c`](../wasm/examples/raw_host.c) — non-JS host sketch against the C header

```text
node wasm/examples/raw_instantiate.js
```

## Use WASM with the optional JS loader

[`wasm/dlp_logic.js`](../wasm/dlp_logic.js) wraps the same ABI. It is optional. Pass WASM bytes by default. URL fetch is allowed only with `{ allowUrl: true, expectedBytes }`. Fetched bytes must match `expectedBytes` exactly. TLS is still required if that URL is remote. The loader does not compute a digest.

```js
const { DlpLogic } = require("./wasm/dlp_logic.js");

const engine = await DlpLogic.load(wasmBytes);
engine.loadConfig(configText);
const cipher = engine.obfuscate("secret log line\nuser=alice");
const plain = engine.deobfuscate(cipher);
engine.free();
```

Browser hosts can load the script and use the global `DlpLogic`. Browser WASM is inspectable. Do not place production keywords in browser config. TypeScript declarations are in [`wasm/dlp_logic.d.ts`](../wasm/dlp_logic.d.ts).

```text
node wasm/examples/js_loader_smoke.js
```

## Errors and constraints

- Library config errors: `ConfigError` / `EngineError` (`KeywordCount`, `EmptyKeyword`, `ShortKeyword`, `WhitespaceKeyword`, `KeywordLineBreak`, `ReverseMask`, `Parse`, `InputTooLarge`)
- Parse and display errors report line numbers, keyword index, and field names; they do not echo keyword text, reverse mask values, or raw config lines
- WASM failures return a non-zero status and a UTF-8 message via `dlp_last_error_ptr` / `dlp_last_error_len`
- `dlp_last_error_ptr` is valid until the next ABI call that records an error; copy the bytes immediately
- Only bytes `0x20..=0x7E` are substituted
- Non-alphabet bytes pass through and do not advance avalanche state
- Round-trip requires the same keyword order and `reverse_mask`
- Identical plaintext produces identical obfuscated output
- Modified obfuscated bytes deobfuscate to a different printable result with no error
- Public embed types are `DlpConfig` and `Engine`; substitution tables are crate-private

## Troubleshooting

| Symptom | What to check |
|---|---|
| `keyword count must be in 6..=12` | Provide 6–12 keywords in the keywords file, stdin, or `keyword=` lines |
| `keyword at index … is shorter than 2 characters` | Each keyword must have at least 2 characters |
| `keyword at index … is whitespace-only` | Each keyword must contain a non-whitespace character |
| `keyword at index … contains a line break` | Keywords cannot contain `\n` or `\r` |
| `reverse_mask is outside 0..<(1 << N)` | Mask must fit the keyword count (`N=6` allows `0..=63`) |
| `input length … exceeds cap` | Native payloads must be `<= 16 MiB` |
| `config file … exceeds size cap` | CLI config files must be `<= 64 KiB` |
| `can't find crate for wasm32-unknown-unknown` | `rustup target add wasm32-unknown-unknown` |
| WASM instantiate fails | Use `wasm/dlp_logic.wasm` built for `wasm32-unknown-unknown` with empty imports |
| `URL wasm sources require { allowUrl: true }` | Pass WASM bytes, or opt in to URL fetch |
| `URL wasm sources require { expectedBytes }` | Pin the expected WASM bytes when fetching a URL |
| `fetched wasm bytes do not match expectedBytes` | The fetched module does not match the pinned bytes |
| Round-trip mismatch | Same config text, same keyword order, and deobfuscate the exact cipher bytes |
| `perf` prints `BELOW_TARGET` | Correctness still passed; the host missed a throughput floor |
| binary `dlp_logic` is missing | Build with `--features cli` |
