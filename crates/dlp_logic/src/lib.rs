//! Keyword-keyed printable-ASCII DLP obfuscation engine.
//!
//! Embed this crate and call [`Engine`] with an in-memory [`DlpConfig`].
//! Filesystem access is not required.

mod cascade;
mod config;
mod engine;
mod error;
mod tables;
mod wipe;

pub use cascade::Direction;
pub use config::DlpConfig;
pub use engine::{deobfuscate, obfuscate, Engine, MAX_PAYLOAD_LEN};
pub use error::{ConfigError, EngineError};
pub use tables::{is_printable, ALPHABET_LEN, PRINTABLE_MAX, PRINTABLE_MIN};
