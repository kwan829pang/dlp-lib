use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
#[cfg(windows)]
use std::process::Command;
use std::process::ExitCode;
use std::sync::atomic::{compiler_fence, Ordering};

use dlp_logic::DlpConfig;

use crate::perf::{run_perf, PerfOptions};

const MAX_KEYWORD_SOURCE_BYTES: u64 = 64 * 1024;
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// CLI entry used by the `dlp_logic` binary.
pub fn run() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match dispatch(&args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(1)
        }
    }
}

fn dispatch(args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        None | Some("help") | Some("--help") | Some("-h") => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        Some("config") => cmd_config(&args[1..]),
        Some("perf") => cmd_perf(&args[1..]),
        Some(_) => Err("unknown command".to_owned()),
    }
}

fn cmd_config(args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("set") => cmd_config_set(&args[1..]),
        Some("validate") => cmd_config_validate(&args[1..]),
        _ => Err("usage: dlp_logic config set|validate ...".to_owned()),
    }
}

fn cmd_config_set(args: &[String]) -> Result<ExitCode, String> {
    let mut out: Option<String> = None;
    let mut mask: Option<u16> = None;
    let mut keywords_file: Option<String> = None;
    let mut keywords_stdin = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                out = Some(take_value(args, &mut i, "--out")?);
            }
            "--mask" => {
                mask = Some(parse_mask(&take_value(args, &mut i, "--mask")?)?);
            }
            "--keywords-file" => {
                keywords_file = Some(take_value(args, &mut i, "--keywords-file")?);
            }
            "--keywords-stdin" => {
                keywords_stdin = true;
            }
            _ => return Err("unknown flag".to_owned()),
        }
        i += 1;
    }
    let out = out.ok_or_else(|| "config set requires --out <path>".to_owned())?;
    let mask = mask.ok_or_else(|| "config set requires --mask <u16>".to_owned())?;
    let mut keywords = load_keywords(keywords_file.as_deref(), keywords_stdin)?;
    let refs: Vec<&str> = keywords.iter().map(String::as_str).collect();
    let config = DlpConfig::new(&refs, mask).map_err(|e| e.to_string());
    wipe_cli_keywords(&mut keywords);
    let config = config?;
    let mut text = config.to_text();
    let written = write_config_file(&out, &text);
    wipe_cli_string(&mut text);
    written?;
    println!("wrote {out}");
    Ok(ExitCode::SUCCESS)
}

fn cmd_config_validate(args: &[String]) -> Result<ExitCode, String> {
    let path = flag_value(args, "--config")?
        .ok_or_else(|| "config validate requires --config <path>".to_owned())?;
    let config = load_config(&path)?;
    println!("valid config: N={}", config.keyword_count());
    Ok(ExitCode::SUCCESS)
}

fn cmd_perf(args: &[String]) -> Result<ExitCode, String> {
    let config_path =
        flag_value(args, "--config")?.ok_or_else(|| "perf requires --config <path>".to_owned())?;
    let options = PerfOptions {
        case_id: flag_value(args, "--case")?,
        iters: flag_value(args, "--iters")?
            .map(|v| parse_usize(&v, "--iters"))
            .transpose()?
            .unwrap_or(100),
        warmup: flag_value(args, "--warmup")?
            .map(|v| parse_usize(&v, "--warmup"))
            .transpose()?
            .unwrap_or(10),
        strict: args.iter().any(|a| a == "--strict-perf"),
    };
    let config = load_config(&config_path)?;
    run_perf(&config, &options)
}

pub fn load_config(path: &str) -> Result<DlpConfig, String> {
    let meta = fs::metadata(path).map_err(|e| format!("failed to read {path}: {e}"))?;
    if meta.len() > MAX_CONFIG_BYTES {
        return Err(format!("config file {path} exceeds size cap"));
    }
    let mut text = fs::read_to_string(path).map_err(|e| format!("failed to read {path}: {e}"))?;
    let parsed = DlpConfig::parse(&text).map_err(|e| e.to_string());
    wipe_cli_string(&mut text);
    parsed
}

fn load_keywords(path: Option<&str>, from_stdin: bool) -> Result<Vec<String>, String> {
    match (path, from_stdin) {
        (Some(_), true) => {
            Err("config set accepts only one of --keywords-file or --keywords-stdin".to_owned())
        }
        (None, false) => {
            Err("config set requires --keywords-file <path> or --keywords-stdin".to_owned())
        }
        (Some(path), false) => parse_keyword_source(read_keyword_file(path)?),
        (None, true) => parse_keyword_source(read_keyword_stdin()?),
    }
}

fn parse_keyword_source(mut text: String) -> Result<Vec<String>, String> {
    let parsed = parse_keyword_lines(&text);
    wipe_cli_string(&mut text);
    parsed
}

fn read_keyword_file(path: &str) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| format!("failed to read {path}: {e}"))?;
    if meta.len() > MAX_KEYWORD_SOURCE_BYTES {
        return Err(format!("keywords file {path} exceeds size cap"));
    }
    fs::read_to_string(path).map_err(|e| format!("failed to read {path}: {e}"))
}

fn read_keyword_stdin() -> Result<String, String> {
    let mut buf = Vec::new();
    io::stdin()
        .take(MAX_KEYWORD_SOURCE_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("failed to read stdin: {e}"))?;
    if buf.len() as u64 > MAX_KEYWORD_SOURCE_BYTES {
        wipe_cli_bytes(&mut buf);
        return Err("keywords stdin exceeds size cap".to_owned());
    }
    match String::from_utf8(buf) {
        Ok(text) => Ok(text),
        Err(err) => {
            let mut bytes = err.into_bytes();
            wipe_cli_bytes(&mut bytes);
            Err("keywords stdin is not valid UTF-8".to_owned())
        }
    }
}

fn parse_keyword_lines(text: &str) -> Result<Vec<String>, String> {
    let keywords: Vec<String> = text
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    if keywords.is_empty() {
        return Err("no keywords provided".to_owned());
    }
    Ok(keywords)
}

fn write_config_file(path: &str, text: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
    }
    let mut file = open_config_for_write(path)?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("failed to write {path}: {e}"))?;
    restrict_config_permissions(path)?;
    Ok(())
}

fn open_config_for_write(path: &str) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .map_err(|e| format!("failed to write {path}: {e}"))
}

fn restrict_config_permissions(path: &str) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("failed to restrict {path}: {e}"))?;
    }
    #[cfg(windows)]
    {
        restrict_windows_acl(path)?;
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
    }
    Ok(())
}

#[cfg(windows)]
fn restrict_windows_acl(path: &str) -> Result<(), String> {
    let user = current_windows_user()?;
    run_icacls(&[path, "/inheritance:r"])?;
    let grant = format!("{user}:(R,W)");
    run_icacls(&[path, "/grant:r", &grant])?;
    Ok(())
}

#[cfg(windows)]
fn current_windows_user() -> Result<String, String> {
    let output = Command::new("whoami")
        .output()
        .map_err(|e| format!("failed to resolve current user: {e}"))?;
    if !output.status.success() {
        return Err("failed to resolve current user".to_owned());
    }
    let user = String::from_utf8(output.stdout)
        .map_err(|_| "current user is not valid UTF-8".to_owned())?;
    let user = user.trim();
    if user.is_empty() {
        return Err("current user is empty".to_owned());
    }
    Ok(user.to_owned())
}

#[cfg(windows)]
fn run_icacls(args: &[&str]) -> Result<(), String> {
    let status = Command::new("icacls")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("failed to restrict config ACL: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("failed to restrict config ACL".to_owned())
    }
}

fn wipe_cli_keywords(keywords: &mut [String]) {
    for keyword in keywords {
        wipe_cli_string(keyword);
    }
}

fn wipe_cli_string(value: &mut String) {
    if !value.is_empty() {
        unsafe {
            wipe_cli_bytes(value.as_mut_vec());
        }
    }
    value.clear();
}

fn wipe_cli_bytes(buf: &mut [u8]) {
    buf.fill(0);
    if let Some(first) = buf.first_mut() {
        unsafe {
            std::ptr::write_volatile(first, 0);
        }
    }
    if let Some(last) = buf.last_mut() {
        unsafe {
            std::ptr::write_volatile(last, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

fn flag_value(args: &[String], flag: &str) -> Result<Option<String>, String> {
    let mut found = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            found = Some(take_value(args, &mut i, flag)?);
        }
        i += 1;
    }
    Ok(found)
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    let next = *index + 1;
    let value = args
        .get(next)
        .ok_or_else(|| format!("{flag} requires a value"))?;
    *index = next;
    Ok(value.clone())
}

fn parse_mask(value: &str) -> Result<u16, String> {
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16).map_err(|_| "invalid mask".to_owned())
    } else {
        value.parse::<u16>().map_err(|_| "invalid mask".to_owned())
    }
}

fn parse_usize(value: &str, flag: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .map_err(|_| format!("{flag} must be a positive integer"))
}

fn print_help() {
    println!(
        "\
dlp_logic config set --out <path> --mask <u16> --keywords-file <path>
dlp_logic config set --out <path> --mask <u16> --keywords-stdin
dlp_logic config validate --config <path>
dlp_logic perf --config <path> [--case <id>] [--iters <n>] [--warmup <n>] [--strict-perf]"
    );
}
