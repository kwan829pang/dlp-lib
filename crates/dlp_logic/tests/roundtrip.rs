use dlp_logic::{is_printable, DlpConfig, Engine};

fn keywords(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("key{i}-dlp")).collect()
}

fn engine_for(n: usize, mask: u16) -> Engine {
    let owned = keywords(n);
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    let config = DlpConfig::new(&refs, mask).expect("valid config");
    Engine::new(&config).expect("engine")
}

fn mixed_mask(n: usize) -> u16 {
    let mut mask = 0u16;
    for i in 0..n {
        if i % 2 == 1 {
            mask |= 1 << i;
        }
    }
    mask
}

#[test]
fn round_trip_n_6_9_12() {
    let samples: [&[u8]; 4] = [
        b"",
        b"A",
        b"Hello, World! 123",
        b"line1\nline2\twith\rspecials !@#",
    ];
    for n in [6usize, 9, 12] {
        let mut engine = engine_for(n, mixed_mask(n));
        for sample in samples {
            let cipher = engine.obfuscate(sample).expect("obfuscate");
            let plain = engine.deobfuscate(&cipher).expect("deobfuscate");
            assert_eq!(plain, sample, "N={n}");
            for (src, dst) in sample.iter().zip(cipher.iter()) {
                if !is_printable(*src) {
                    assert_eq!(src, dst);
                }
            }
        }
    }
}

#[test]
fn control_only_is_identity() {
    let mut engine = engine_for(6, mixed_mask(6));
    let input = b"\n\t\r";
    assert_eq!(engine.obfuscate(input).expect("obfuscate"), input);
    assert_eq!(engine.deobfuscate(input).expect("deobfuscate"), input);
}

#[test]
fn high_bytes_pass_through() {
    let mut engine = engine_for(9, mixed_mask(9));
    let input = [b'A', 0x00, 0x7F, 0x80, b'Z'];
    let cipher = engine.obfuscate(&input).expect("obfuscate");
    assert_eq!(cipher[1], 0x00);
    assert_eq!(cipher[2], 0x7F);
    assert_eq!(cipher[3], 0x80);
    assert_eq!(engine.deobfuscate(&cipher).expect("deobfuscate"), input);
}
