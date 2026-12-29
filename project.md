# Technical Specification: 6–12 Level Keyword-Keyed Printable ASCII DLP Obfuscation Engine

## 1. Objective & Core Constraints
Build a high-throughput, zero-dependency Rust **library package** (`dlp_logic`) for Data Loss Prevention (DLP) obfuscation, with a required **CLI** for setting configuration.
- **Library Package:** The crate is a library first. Public API must expose obfuscate/deobfuscate against an in-memory config; consumers embed the engine without depending on the CLI.
- **Required CLI:** Provide a CLI that writes and loads engine configuration (**6–12 keywords** + matching-width reverse mask). The CLI is the official path for setting config; the library itself remains callable without the CLI.
- **WASM (Allowed):** The library **may** target WASM for **web** (`wasm32-unknown-unknown`) and **edge** devices. Native and WASM builds share the same algorithm, alphabet, and keying rules. WASM support is optional, not a replacement for the native library + CLI.
- **No External Crypto Primitives:** Do **NOT** use SHA-2, SHA-3, RSA, AES, or external cryptographic crates.
- **Alphabet Domain:** Operate strictly within the **95-character Printable ASCII Table** (`0x20` Space `' '` through `0x7E` Tilde `'~'`). Non-printable control bytes (e.g., `\n`, `\t`, `\r`) must pass through untouched so multi-line logs/JSON structures remain intact.
- **Keying Mechanism:** Configured via an ordered slice of **`N` keywords** (`N` in `6..=12`, `&[&str]`). Each keyword has at least 2 characters, is not whitespace-only, and contains no line break. Cascade depth equals `N`. Direction mask is `N` bits: `reverse_mask: u16` in `0..<(1 << N)` (max `0..=4095` when `N = 12`).
- **Performance Target:** Use **Ping-Pong Double Buffering** (`buf_a` / `buf_b`) during the `N`-level cascade so intermediate levels perform **zero heap allocations**.
- **Performance Testing Mode:** The CLI **must** expose a `perf` testing mode that runs the defined performance cases, verifies round-trip correctness, and reports throughput.

---

## 2. Architecture & Data Flow

```text
Plaintext (ASCII)
  │
  ▼  [Level 1..N Cascade, N = keywords.len() in 6..=12]
┌──────────────────────────────────────────────────────────────────────┐
│ For each Level i in 0..N:                                            │
│   Direction = (reverse_mask >> i) & 1                                │
│   ├─ 0 (ForwardLeft):  Sweep index 0 -> len-1, +offset               │
│   └─ 1 (ReverseRight): Sweep index len-1 -> 0, -offset               │
│                                                                      │
│   Per-Character Step:                                                │
│     1. Normalize byte: idx = byte - 0x20 (0..94)                     │
│     2. Compute shift:  offset = (avalanche_state + pos * stride) % 95│
│     3. Apply shift:    shifted = (idx ± offset) mod 95               │
│     4. Substitute:     out_byte = forward_table[shifted]             │
│     5. Update state:   Non-linear jump if out_byte is special char   │
└──────────────────────────────────────────────────────────────────────┘
  │
  ▼
Obfuscated Printable ASCII String (100% Reversible via Reverse Cascade)
```

---

## 3. Mathematical & Algorithmic Rules

### 3.1 Bijective 95-Character Table Generation (Per Level `L` in `1..=N`, `N` in `6..=12`)
Level `L` uses `keywords[L - 1]`. Reject config when `N < 6`, `N > 12`, or any keyword is empty, shorter than 2 characters, whitespace-only, or contains a line break.
Given `keyword: &str` and 1-based `level: usize`:
1. **Seed Parameters:**
   - `ascii_sum = sum(byte as usize * (idx + 3))` for `(idx, byte)` in `keyword.bytes()`.
   - `base_shift = (ascii_sum + level * 23) % 95`
   - `stride = ((keyword.len() * 3 + level) % 17) + 1`
   - `init_state = (ascii_sum ^ (level * 41)) % 95`
   - `special_primes = [11, 13, 17, 23, 29, 31, 37, 41, 43, 47, 53, 59]` (select `special_primes[(level - 1) % 12]`).
2. **Table Construction (`forward_table: [u8; 95]`, `reverse_table: [u8; 95]`):**
   - Insert all unique printable ASCII bytes (`0x20..=0x7E`) from `keyword` in order of appearance.
   - Fill remaining slots by iterating `i` from `0..95`, testing `candidate = (base_shift + i) % 95`, and inserting unused ASCII characters (`0x20 + candidate`).
   - Populate `reverse_table` such that `reverse_table[(forward_table[k] - 0x20) as usize] = 0x20 + k`.

### 3.2 Directional Sweep & Special-Character Avalanche Diffusion
Maintain a running `state: usize` initialized to `level.init_state` at the start of each level pass:
- **ForwardLeft (`0`):** Iterate `i` from `0` to `len - 1`. Let `pos = i`. Compute `shifted = (idx + offset) % 95`.
- **ReverseRight (`1`):** Iterate `i` from `len - 1` down to `0`. Let `pos = len - 1 - i`. Compute `shifted = (95 + idx - offset) % 95`.
- **Avalanche State Transition (after emitting `out_byte`):**
  - `out_norm = (out_byte - 0x20) as usize`
  - Check `is_special = !out_byte.is_ascii_alphanumeric()` (punctuation, symbols, space).
  - If `is_special == true`:
    `state = (state * 3 + out_norm + special_prime) % 95` *(Note: `3` is coprime to `95`, preserving determinism and reversibility).*
  - If `is_special == false`:
    `state = (state + out_norm + 7) % 95`

### 3.3 Deobfuscation (Inverse Cascade)
- Execute levels in reverse order: `Level N -> Level N-1 -> ... -> Level 1`.
- For each level, replay the **exact same sweep direction** (`0 -> len-1` for `ForwardLeft`, `len-1 -> 0` for `ReverseRight`) and initialize `state = level.init_state`.
- Invert substitution first: `shifted = (reverse_table[(cipher_byte - 0x20) as usize] - 0x20) as usize`.
- Invert shift:
  - `ForwardLeft`: `orig_idx = (95 + shifted - offset) % 95`
  - `ReverseRight`: `orig_idx = (shifted + offset) % 95`
- Advance `state` using the **input `cipher_byte`** (which equals `out_byte` from encoding) so the state trajectory matches 100%.

---

## 4. Packaging, CLI Config, and WASM

### 4.1 Library Package
- Publish as a Rust library crate (`lib`). Downstream apps link the library API.
- Config model lives in the library: `keywords: &[&str]` with `keywords.len()` in `6..=12`, `reverse_mask: u16` in `0..<(1 << N)`, each keyword at least 2 characters, not whitespace-only, and with no line break.
- The library must not require filesystem, network, or process I/O to obfuscate/deobfuscate.

### 4.2 Required CLI for Setting Config
- Ship a CLI binary alongside the library.
- CLI responsibility: **set, validate, and persist** DLP config (keywords + reverse mask). Invalid config (keyword count outside `6..=12`, empty or short keyword, mask outside `0..<(1 << N)`) must be rejected with a clear error.
- Config output must be loadable by the library (and by WASM hosts) without reinterpretation.
- Optional CLI commands may wrap obfuscate/deobfuscate for local use; config management is mandatory.
- **Required testing mode:** CLI **must** support `perf` (see §5). Default runtime mode is config/obfuscate; `perf` is opt-in and must not run unless requested.
- Example invocation: `dlp_logic perf --config <path> [--case <id>] [--iters <n>]`. Omitting `--case` runs the full performance suite.

### 4.3 WASM (Web / Edge) — Allowed
- A WASM build of the **same library** is permitted for browsers and edge runtimes.
- WASM hosts receive the same config contract as native (**6–12 keywords** + reverse mask).
- Keep the WASM surface small: load config, obfuscate, deobfuscate. No crypto crates; no change to the `N`-level cascade, alphabet, or reversibility rules.
- Native library + config CLI remain required even when a WASM target is provided.
- Performance testing mode is **native-first**. WASM may reuse the same cases later; native `perf` results are the acceptance baseline.

---

## 5. Testing Modes & Performance Cases

### 5.1 Modes
| Mode | Purpose | Required |
|---|---|---|
| `config` | Set, validate, persist keywords + reverse mask | Yes |
| `functional` | Round-trip, alphabet, control-byte passthrough, invalid config | Yes (`cargo test`) |
| `perf` | Throughput / latency / allocation cases on native library | Yes (CLI + `cargo test --release` or benches using `std::time`) |

- `perf` **must** use the same library API as production (no alternate algorithm path).
- Every `perf` case **must** assert `deobfuscate(obfuscate(input)) == input` before recording timings.
- Timing **must** exclude config load and table setup after warmup; measure only cascade work.
- Use `std::time::Instant` (zero extra crates). Report median of `--iters` (default `100`) after `--warmup` (default `10`).

### 5.2 Performance Cases
Run each case at `N ∈ {6, 9, 12}` with a mixed reverse mask (not all-zero, not all-ones). Payloads are printable ASCII; include `\n` in multi-line cases to confirm passthrough.

| Case ID | Payload | Shape | Measures |
|---|---|---|---|
| `P1` | `1 KiB` | single-line alnum | obfuscate latency |
| `P2` | `1 KiB` | mixed specials + spaces | avalanche-heavy obfuscate |
| `P3` | `64 KiB` | JSON-like lines (`\n` preserved) | steady-state throughput |
| `P4` | `1 MiB` | printable ASCII log blob | bulk obfuscate MB/s |
| `P5` | `1 MiB` | same blob after `P4` | bulk deobfuscate MB/s |
| `P6` | `1 MiB` | round-trip | encode+decode MB/s |
| `P7` | `16 MiB` | bulk printable ASCII | high-throughput ceiling |
| `P8` | empty + 1-byte + control-only (`\n\t\r`) | edge | no panic, identity on non-printable |

### 5.3 Metrics & Pass Criteria
- **Correctness gate (hard fail):** any mismatch, panic, or mutation of non-printable bytes.
- **Allocation gate (hard fail):** cascade workspace must reuse `buf_a` / `buf_b`; no per-level heap growth. Config/table setup allocations are allowed once per engine init.
- **Report fields:** case id, `N`, payload bytes, direction mask, median ns/op, MB/s, bytes/ns.
- **Baseline targets (native release, single thread):**
  - `P4`/`P5` at `N = 12`: ≥ `50 MB/s`
  - `P1` at `N = 12`: median ≤ `50 µs`
  - `P7` at `N = 6`: ≥ `80 MB/s`
- Targets are acceptance floors, not algorithm changes. If hardware misses a floor, still emit the full report and mark `BELOW_TARGET`; do not skip correctness/allocation gates.

### 5.4 CLI `perf` Output
Print a compact table to stdout:

```text
case  N  bytes     median_ns    MB/s   roundtrip
P4    12 1048576   18234000     54.8   PASS
```

Exit `0` only if every selected case is `PASS` on correctness and allocation. `BELOW_TARGET` may exit `0` with a warning line, unless `--strict-perf` is set (then exit `2`).

---

