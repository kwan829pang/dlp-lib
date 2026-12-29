# dlp_logic examples

Small integration cases for the native library and a trusted localhost HTTP API.

Keywords stay in [`dlp.cfg`](dlp.cfg) on the trusted host. HTTP callers send payloads only. Demo config uses the same keywords as [`docs/USAGE.md`](../docs/USAGE.md). Replace it before any real use.

Output is reversible obfuscation, not encryption. The demo binds `127.0.0.1` and uses plain HTTP. Production hosts must terminate TLS on every connection that carries payloads. This crate does not implement TLS.

## Cases

- [`server/`](server/): trusted JSON API wrapping `dlp_logic`
- [`rust-embed/`](rust-embed/): native `DlpConfig` + `Engine` round-trip
- [`web/call.js`](web/call.js): Node `fetch` client for the HTTP API
- [`csharp/`](csharp/): C# `HttpClient` round-trip
- [`cpp/`](cpp/): C++ localhost HTTP round-trip

## Server

From [`example/server`](server/):

```text
cargo run --release
```

Override the config path with `DLP_CONFIG`. Default is [`example/dlp.cfg`](dlp.cfg).

Endpoints:

- `GET /health` -> `{"ok":true}`
- `POST /v1/obfuscate` body `{"payload":"..."}` -> `{"result":"..."}`
- `POST /v1/deobfuscate` same shape

## Callers

Keep the server running, then:

```text
# Rust embed (no HTTP)
cd rust-embed
cargo run --release

# Web / Node 18+
node web/call.js

# C# (.NET 9+)
dotnet run --project csharp

# C++ (Windows, MSVC Developer Command Prompt)
cl /EHsc /std:c++17 /Fe:cpp/call.exe cpp/call.cpp /link ws2_32.lib
cpp\call.exe

# C++ (Windows, MinGW)
g++ -std=c++17 -o cpp/call.exe cpp/call.cpp -lws2_32
cpp\call.exe
```

Each caller uses `secret log line\nuser=alice` and prints `round-trip ok`.
