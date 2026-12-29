use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use dlp_logic::{DlpConfig, Engine};

const CONFIG_CAP: u64 = 64 * 1024;

pub fn load_engine() -> Result<Mutex<Engine>, String> {
    let path = config_path();
    let meta = fs::metadata(&path).map_err(|_| "config file is not readable".to_string())?;
    if meta.len() > CONFIG_CAP {
        return Err("config file exceeds size cap".to_string());
    }
    let text = fs::read_to_string(&path).map_err(|_| "config file is not readable".to_string())?;
    let config = DlpConfig::parse(&text).map_err(|err| err.to_string())?;
    let engine = Engine::new(&config).map_err(|err| err.to_string())?;
    Ok(Mutex::new(engine))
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
