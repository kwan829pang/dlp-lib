# DLP data flow: before and after `dlp_logic`

This document shows how sensitive printable content moves **before** hosts use this project and **after** they embed `dlp_logic`.

## Before `dlp_logic`

Sensitive printable content moves as plaintext. Logs, JSON, files, and network hops keep readable secrets. Control bytes (`\n`, `\t`, `\r`) already preserve structure, and the payload itself stays readable.

```mermaid
flowchart LR
  App[Application or service] --> Plain[Plaintext logs JSON files]
  Plain --> Store[Disk cache or message bus]
  Plain --> Net[Network or shared storage]
  Store --> Reader[Any reader]
  Net --> Reader
  Reader --> Leak[Secrets visible in clear text]
```

- Application writes logs, JSON, and files as plaintext.
- Disk, cache, message bus, network, and shared storage keep the same readable payload.
- Any reader of those copies can see secrets in clear text.

## After `dlp_logic`

Config is authored once on a local CLI host. Each live host loads the same 6–12 keywords and reverse mask from that generated file, obfuscates before data leaves the trust boundary, and deobfuscates only where the config is allowed. Live mode does not enable the CLI. Control bytes still pass through so multi-line logs and JSON stay intact. Output remains obfuscated. TLS is required on every connection that carries payloads or config. Storage encryption remains a host control.

```mermaid
flowchart TD
  subgraph setup [Config setup]
    Cli[CLI config set] --> CfgFile[Config text file]
    CfgFile --> NativeHost[Rust embedder]
    CfgFile --> WasmHost[WASM host raw ABI or JS loader]
  end

  subgraph outbound [Outbound path]
    App2[Application or service] --> Plain2[Plaintext payload]
    Plain2 --> EngineObf[Engine obfuscate N-level cascade]
    NativeHost --> EngineObf
    WasmHost --> EngineObf
    EngineObf --> Cipher[Obfuscated printable ASCII]
    Cipher --> Store2[Disk cache or message bus]
    Cipher --> Net2[Network or shared storage]
  end

  subgraph inbound [Authorized read path]
    Store2 --> EngineDe[Engine deobfuscate reverse cascade]
    Net2 --> EngineDe
    NativeHost --> EngineDe
    WasmHost --> EngineDe
    EngineDe --> Plain3[Original plaintext]
    Plain3 --> AuthReader[Authorized reader]
  end
```

### Config setup

1. Local CLI `config set` writes a config text file with 6–12 keywords and a reverse mask. Keywords come from a file or stdin, not argv.
2. Live Rust embedders read that file and load the config in memory through the library API.
3. Trusted WASM hosts load the same config text through the raw C ABI, or through the optional JS loader. Do not ship the config to browsers.

### Outbound path

1. The application still produces a plaintext payload.
2. The host calls `Engine` obfuscate, which runs the N-level cascade.
3. Stored and transmitted copies are obfuscated printable ASCII.
4. `\n`, `\t`, `\r`, and other non-alphabet bytes pass through unchanged.

### Authorized read path

1. Disk, cache, bus, network, or shared storage hold the obfuscated bytes.
2. An authorized host loads the same config and calls deobfuscate.
3. The reverse cascade restores the original plaintext for the authorized reader.

## Inside one obfuscate call

```mermaid
flowchart LR
  In[Input bytes] --> BufA[buf_a]
  BufA --> L1[Level 1 table plus direction bit]
  L1 --> BufB[buf_b]
  BufB --> Ln[Levels 2 to N ping-pong]
  Ln --> Out[Obfuscated bytes]
  Out --> Rev[Deobfuscate levels N to 1]
  Rev --> Same[Original input]
```

- Input bytes copy into `buf_a`.
- Each level uses that keyword’s 95-character table and the matching reverse-mask direction bit.
- Levels ping-pong between `buf_a` and `buf_b`.
- Deobfuscate runs levels `N` down to `1` and restores the original input.

## Summary

| Stage | Stored and transmitted form | Who can read secrets |
|---|---|---|
| Before `dlp_logic` | Plaintext | Any reader of logs, files, or network copies |
| After `dlp_logic` | Obfuscated printable ASCII | Hosts that hold the same config and run deobfuscate. TLS is required on the connection. Storage encryption remains a host control |

- Before: plaintext is the stored and transmitted form.
- After: hosts persist and send the cascade output; the reverse cascade restores the original only with the same config.
