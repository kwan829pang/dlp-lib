use std::process::ExitCode;
use std::time::Instant;

use dlp_logic::{is_printable, DlpConfig, Engine};

/// CLI perf options.
pub struct PerfOptions {
    /// Optional case id such as `P4`.
    pub case_id: Option<String>,
    /// Timed iterations after warmup.
    pub iters: usize,
    /// Warmup iterations excluded from timing.
    pub warmup: usize,
    /// Exit 2 when a throughput floor is missed.
    pub strict: bool,
}

struct CaseResult {
    id: &'static str,
    n: usize,
    bytes: usize,
    median_ns: u128,
    mb_s: f64,
    roundtrip_ok: bool,
    alloc_ok: bool,
    below_target: bool,
}

/// Runs selected performance cases against `config`.
pub fn run_perf(config: &DlpConfig, options: &PerfOptions) -> Result<ExitCode, String> {
    if options.iters == 0 {
        return Err("--iters must be greater than 0".to_owned());
    }
    let cases = selected_cases(options.case_id.as_deref())?;
    let mut engine = Engine::new(config).map_err(|e| e.to_string())?;
    let n = engine.level_count();

    println!("case  N  bytes     median_ns    MB/s   roundtrip");
    let mut hard_fail = false;
    let mut below = false;

    for case in cases {
        let result = run_case(&mut engine, n, case, options)?;
        let status = if result.roundtrip_ok && result.alloc_ok {
            "PASS"
        } else {
            "FAIL"
        };
        println!(
            "{:<4}  {:<2} {:<8}  {:<10}  {:<6.1} {}",
            result.id, result.n, result.bytes, result.median_ns, result.mb_s, status
        );
        if !result.roundtrip_ok || !result.alloc_ok {
            hard_fail = true;
        }
        if result.below_target {
            below = true;
            println!("BELOW_TARGET {}", result.id);
        }
    }

    if hard_fail {
        return Ok(ExitCode::from(1));
    }
    if below && options.strict {
        return Ok(ExitCode::from(2));
    }
    if below {
        println!("warning: one or more cases are BELOW_TARGET");
    }
    Ok(ExitCode::SUCCESS)
}

fn selected_cases(case_id: Option<&str>) -> Result<Vec<&'static str>, String> {
    const ALL: [&str; 8] = ["P1", "P2", "P3", "P4", "P5", "P6", "P7", "P8"];
    match case_id {
        None => Ok(ALL.to_vec()),
        Some(id) => ALL
            .iter()
            .copied()
            .find(|c| c.eq_ignore_ascii_case(id))
            .map(|c| vec![c])
            .ok_or_else(|| format!("unknown case '{id}'")),
    }
}

fn run_case(
    engine: &mut Engine,
    n: usize,
    case: &str,
    options: &PerfOptions,
) -> Result<CaseResult, String> {
    match case {
        "P8" => run_p8(engine, n),
        other => {
            let payload = payload_for(other)?;
            let (roundtrip_ok, alloc_ok) = correctness_and_alloc(engine, &payload);
            if !roundtrip_ok {
                return Ok(fail_result(other, n, payload.len()));
            }
            let median_ns = match other {
                "P5" => time_deobfuscate(engine, &payload, options),
                "P6" => time_round_trip(engine, &payload, options),
                _ => time_obfuscate(engine, &payload, options),
            };
            let mb_s = throughput_mb_s(payload.len(), median_ns);
            Ok(CaseResult {
                id: leak_id(other),
                n,
                bytes: payload.len(),
                median_ns,
                mb_s,
                roundtrip_ok,
                alloc_ok,
                below_target: misses_floor(other, n, median_ns, mb_s),
            })
        }
    }
}

fn run_p8(engine: &mut Engine, n: usize) -> Result<CaseResult, String> {
    let samples: [&[u8]; 3] = [b"", b"Z", b"\n\t\r"];
    let mut ok = true;
    for sample in samples {
        let Ok(cipher) = engine.obfuscate(sample) else {
            ok = false;
            continue;
        };
        match engine.deobfuscate(&cipher) {
            Ok(plain) if plain == sample => {}
            _ => ok = false,
        }
        for (src, dst) in sample.iter().zip(cipher.iter()) {
            if !is_printable(*src) && src != dst {
                ok = false;
            }
        }
        if sample.iter().all(|b| !is_printable(*b)) && cipher != sample {
            ok = false;
        }
    }
    Ok(CaseResult {
        id: "P8",
        n,
        bytes: 3,
        median_ns: 0,
        mb_s: 0.0,
        roundtrip_ok: ok,
        alloc_ok: true,
        below_target: false,
    })
}

fn correctness_and_alloc(engine: &mut Engine, payload: &[u8]) -> (bool, bool) {
    let Ok(cipher) = engine.obfuscate(payload) else {
        return (false, false);
    };
    let Ok(plain) = engine.deobfuscate(&cipher) else {
        return (false, false);
    };
    let roundtrip_ok = plain == payload
        && payload
            .iter()
            .zip(cipher.iter())
            .all(|(src, dst)| is_printable(*src) || src == dst);

    let cap_a_before = workspace_hint(engine, payload);
    let _ = engine.obfuscate(payload);
    let cap_a_after = workspace_hint(engine, payload);
    let alloc_ok = cap_a_after.0 == cap_a_before.0.max(payload.len())
        && cap_a_after.1 == cap_a_before.1.max(payload.len())
        && cap_a_after.0 >= payload.len()
        && cap_a_after.1 >= payload.len();
    (roundtrip_ok, alloc_ok)
}

fn workspace_hint(engine: &Engine, payload: &[u8]) -> (usize, usize) {
    let _ = payload;
    (engine.workspace_capacity().0, engine.workspace_capacity().1)
}

fn time_obfuscate(engine: &mut Engine, payload: &[u8], options: &PerfOptions) -> u128 {
    for _ in 0..options.warmup {
        let _ = engine.obfuscate(payload);
    }
    let mut samples = Vec::with_capacity(options.iters);
    for _ in 0..options.iters {
        let start = Instant::now();
        let _ = engine.obfuscate(payload);
        samples.push(start.elapsed().as_nanos());
    }
    median(&mut samples)
}

fn time_deobfuscate(engine: &mut Engine, payload: &[u8], options: &PerfOptions) -> u128 {
    let cipher = engine
        .obfuscate(payload)
        .unwrap_or_else(|_| payload.to_vec());
    for _ in 0..options.warmup {
        let _ = engine.deobfuscate(&cipher);
    }
    let mut samples = Vec::with_capacity(options.iters);
    for _ in 0..options.iters {
        let start = Instant::now();
        let _ = engine.deobfuscate(&cipher);
        samples.push(start.elapsed().as_nanos());
    }
    median(&mut samples)
}

fn time_round_trip(engine: &mut Engine, payload: &[u8], options: &PerfOptions) -> u128 {
    for _ in 0..options.warmup {
        let cipher = engine
            .obfuscate(payload)
            .unwrap_or_else(|_| payload.to_vec());
        let _ = engine.deobfuscate(&cipher);
    }
    let mut samples = Vec::with_capacity(options.iters);
    for _ in 0..options.iters {
        let start = Instant::now();
        let cipher = engine
            .obfuscate(payload)
            .unwrap_or_else(|_| payload.to_vec());
        let _ = engine.deobfuscate(&cipher);
        samples.push(start.elapsed().as_nanos());
    }
    median(&mut samples)
}

fn payload_for(case: &str) -> Result<Vec<u8>, String> {
    match case {
        "P1" => Ok(repeat_fill(1024, b"Abcdefghij0123456789")),
        "P2" => Ok(repeat_fill(1024, b"Hi! #tag @user, score=42; ")),
        "P3" => Ok(json_lines(64 * 1024)),
        "P4" | "P5" | "P6" => Ok(log_blob(1024 * 1024)),
        "P7" => Ok(repeat_fill(
            16 * 1024 * 1024,
            b"printable-ascii-log-0123456789 ",
        )),
        other => Err(format!("no payload for {other}")),
    }
}

fn repeat_fill(len: usize, pattern: &[u8]) -> Vec<u8> {
    pattern.iter().copied().cycle().take(len).collect()
}

fn json_lines(len: usize) -> Vec<u8> {
    let line = b"{\"id\":1,\"msg\":\"ok\",\"path\":\"/var/log\"}\n";
    let mut out = Vec::with_capacity(len);
    while out.len() + line.len() <= len {
        out.extend_from_slice(line);
    }
    while out.len() < len {
        out.push(b'x');
    }
    out
}

fn log_blob(len: usize) -> Vec<u8> {
    let line = b"2026-12-28T11:00:00Z INFO user=alice action=read status=200\n";
    let mut out = Vec::with_capacity(len);
    while out.len() + line.len() <= len {
        out.extend_from_slice(line);
    }
    while out.len() < len {
        out.push(b'.');
    }
    out
}

fn median(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn throughput_mb_s(bytes: usize, median_ns: u128) -> f64 {
    if median_ns == 0 {
        return 0.0;
    }
    (bytes as f64) / (median_ns as f64) * 1_000.0
}

fn misses_floor(case: &str, n: usize, median_ns: u128, mb_s: f64) -> bool {
    match (case, n) {
        ("P4" | "P5", 12) => mb_s < 50.0,
        ("P1", 12) => median_ns > 50_000,
        ("P7", 6) => mb_s < 80.0,
        _ => false,
    }
}

fn fail_result(case: &str, n: usize, bytes: usize) -> CaseResult {
    CaseResult {
        id: leak_id(case),
        n,
        bytes,
        median_ns: 0,
        mb_s: 0.0,
        roundtrip_ok: false,
        alloc_ok: false,
        below_target: false,
    }
}

fn leak_id(case: &str) -> &'static str {
    match case {
        "P1" => "P1",
        "P2" => "P2",
        "P3" => "P3",
        "P4" => "P4",
        "P5" => "P5",
        "P6" => "P6",
        "P7" => "P7",
        _ => "P8",
    }
}
