use dlp_logic::{DlpConfig, Engine};

fn main() {
    let text = "\
reverse_mask=21
keyword=alpha
keyword=bravo
keyword=charlie
keyword=delta
keyword=echo
keyword=foxtrot
";
    let config = match DlpConfig::parse(text) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("config error: {err}");
            std::process::exit(1);
        }
    };
    let mut engine = match Engine::new(&config) {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!("engine error: {err}");
            std::process::exit(1);
        }
    };

    let input = b"secret log line\nuser=alice";
    let cipher = match engine.obfuscate(input) {
        Ok(cipher) => cipher,
        Err(err) => {
            eprintln!("obfuscate error: {err}");
            std::process::exit(1);
        }
    };
    let plain = match engine.deobfuscate(&cipher) {
        Ok(plain) => plain,
        Err(err) => {
            eprintln!("deobfuscate error: {err}");
            std::process::exit(1);
        }
    };
    if plain != input {
        eprintln!("round-trip mismatch");
        std::process::exit(1);
    }
    println!("round-trip ok, cipher_len={}", cipher.len());
}
