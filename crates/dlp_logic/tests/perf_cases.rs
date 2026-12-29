use dlp_logic::{is_printable, DlpConfig, Engine};

fn engine_for(n: usize) -> Engine {
    let owned: Vec<String> = (0..n).map(|i| format!("perf-key-{i}")).collect();
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    let mask = (0..n).fold(0u16, |acc, i| if i % 2 == 1 { acc | (1 << i) } else { acc });
    let config = DlpConfig::new(&refs, mask).expect("config");
    Engine::new(&config).expect("engine")
}

fn repeat_fill(len: usize, pattern: &[u8]) -> Vec<u8> {
    pattern.iter().copied().cycle().take(len).collect()
}

fn payloads() -> Vec<(&'static str, Vec<u8>)> {
    let json_line = b"{\"id\":1,\"msg\":\"ok\"}\n";
    let mut p3 = Vec::new();
    while p3.len() + json_line.len() <= 64 * 1024 {
        p3.extend_from_slice(json_line);
    }
    p3.resize(64 * 1024, b'x');

    vec![
        ("P1", repeat_fill(1024, b"Abcdefghij0123456789")),
        ("P2", repeat_fill(1024, b"Hi! #tag @user, score=42; ")),
        ("P3", p3),
        (
            "P4",
            repeat_fill(1024 * 1024, b"INFO user=alice status=200\n"),
        ),
        (
            "P7",
            repeat_fill(16 * 1024 * 1024, b"printable-ascii-log-0123456789 "),
        ),
        ("P8-empty", Vec::new()),
        ("P8-one", b"Z".to_vec()),
        ("P8-ctrl", b"\n\t\r".to_vec()),
    ]
}

#[test]
fn perf_payloads_round_trip_at_spec_depths() {
    for n in [6usize, 9, 12] {
        let mut engine = engine_for(n);
        for (id, payload) in payloads() {
            if id == "P7" && cfg!(debug_assertions) {
                continue;
            }
            let cipher = engine.obfuscate(&payload).expect("obfuscate");
            let plain = engine.deobfuscate(&cipher).expect("deobfuscate");
            assert_eq!(plain, payload, "{id} N={n}");
            for (src, dst) in payload.iter().zip(cipher.iter()) {
                if !is_printable(*src) {
                    assert_eq!(src, dst, "{id} mutated control byte");
                }
            }
        }
    }
}
