use dlp_logic::{DlpConfig, Engine, EngineError, MAX_PAYLOAD_LEN};

#[test]
fn native_engine_rejects_payload_over_cap() {
    let keywords = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"];
    let config = DlpConfig::new(&keywords, 21).expect("config");
    let mut engine = Engine::new(&config).expect("engine");
    let input = vec![b'A'; MAX_PAYLOAD_LEN + 1];
    let err = engine.obfuscate(&input).unwrap_err();
    assert_eq!(
        err,
        EngineError::InputTooLarge {
            len: MAX_PAYLOAD_LEN + 1,
            max: MAX_PAYLOAD_LEN
        }
    );
    let err = engine.deobfuscate(&input).unwrap_err();
    assert_eq!(
        err,
        EngineError::InputTooLarge {
            len: MAX_PAYLOAD_LEN + 1,
            max: MAX_PAYLOAD_LEN
        }
    );
}
