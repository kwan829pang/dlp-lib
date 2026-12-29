# dlp_logic

Keyword-keyed printable-ASCII DLP obfuscation engine.

- Native library: [`crates/dlp_logic`](crates/dlp_logic)
- Local CLI (`--features cli`): config set/validate and `perf`
- General-use WASM: [`wasm/dlp_logic.wasm`](wasm/dlp_logic.wasm)

Default `cargo build -p dlp_logic` ships the library only. Live hosts load the CLI-generated config and call the library or WASM ABI.

Output is reversible obfuscation, not encryption. Identical plaintext yields identical output. Control bytes and length stay visible. `deobfuscate` does not detect tampering. TLS is required on every connection that carries payloads or config. This crate does not implement TLS. Hosts that need storage confidentiality still wrap stored copies themselves. Do not describe the output as encrypted.

Setup and usage: [`docs/USAGE.md`](docs/USAGE.md). Integration cases: [`example/`](example/).

Algorithm and acceptance rules: [`project.md`](project.md).
