use std::env;
use std::fs;
use std::path::PathBuf;

use dlp_logic::{DlpConfig, Engine};

const PAYLOAD: &[u8] = b"secret log line\nuser=alice";

fn main() {
    let path = config_path();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("config file is not readable");
            std::process::exit(1);
        }
    };
    let config = match DlpConfig::parse(&text) {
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
    let cipher = match engine.obfuscate(PAYLOAD) {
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
    if plain != PAYLOAD {
        eprintln!("round-trip mismatch");
        std::process::exit(1);
    }
    println!("round-trip ok");
}

fn config_path() -> PathBuf {
    env::var_os("DLP_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("dlp.cfg")
        })
}
