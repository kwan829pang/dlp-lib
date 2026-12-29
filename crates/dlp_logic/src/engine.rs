use std::fmt;

use crate::cascade::{deobfuscate_level, obfuscate_level, Direction};
use crate::config::DlpConfig;
use crate::error::EngineError;
use crate::tables::LevelTable;
use crate::wipe::{wipe_bytes, wipe_vec_capacity};

/// Maximum accepted native obfuscate/deobfuscate payload length (`16 MiB`).
pub const MAX_PAYLOAD_LEN: usize = 16 * 1024 * 1024;

/// Initialized DLP engine with reusable ping-pong workspace.
pub struct Engine {
    levels: Vec<LevelTable>,
    reverse_mask: u16,
    buf_a: Vec<u8>,
    buf_b: Vec<u8>,
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("level_count", &self.levels.len())
            .field("buf_a_capacity", &self.buf_a.capacity())
            .field("buf_b_capacity", &self.buf_b.capacity())
            .finish()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        wipe_vec_capacity(&mut self.buf_a);
        wipe_vec_capacity(&mut self.buf_b);
    }
}

impl Engine {
    /// Builds level tables from a validated config.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError`] when `config` fails validation.
    pub fn new(config: &DlpConfig) -> Result<Self, EngineError> {
        let keywords = config.keywords();
        let mut levels = Vec::with_capacity(keywords.len());
        for (index, keyword) in keywords.iter().enumerate() {
            levels.push(LevelTable::from_keyword(keyword, index + 1));
        }
        Ok(Self {
            levels,
            reverse_mask: config.reverse_mask(),
            buf_a: Vec::new(),
            buf_b: Vec::new(),
        })
    }

    /// Cascade depth `N`.
    pub fn level_count(&self) -> usize {
        self.levels.len()
    }

    /// Direction mask used by this engine.
    pub fn reverse_mask(&self) -> u16 {
        self.reverse_mask
    }

    /// Current ping-pong workspace capacities `(buf_a, buf_b)`.
    pub fn workspace_capacity(&self) -> (usize, usize) {
        (self.buf_a.capacity(), self.buf_b.capacity())
    }

    /// Obfuscates `input` through the `N`-level cascade.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::InputTooLarge`] when `input.len()` exceeds
    /// [`MAX_PAYLOAD_LEN`].
    pub fn obfuscate(&mut self, input: &[u8]) -> Result<Vec<u8>, EngineError> {
        self.run_cascade(input, true)
    }

    /// Restores plaintext from an obfuscated buffer.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::InputTooLarge`] when `input.len()` exceeds
    /// [`MAX_PAYLOAD_LEN`].
    pub fn deobfuscate(&mut self, input: &[u8]) -> Result<Vec<u8>, EngineError> {
        self.run_cascade(input, false)
    }

    /// Obfuscates `input` into `output`, reusing `output` capacity.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::InputTooLarge`] when `input.len()` exceeds
    /// [`MAX_PAYLOAD_LEN`].
    pub fn obfuscate_into(
        &mut self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<(), EngineError> {
        let transformed = self.run_cascade(input, true)?;
        output.clear();
        output.extend_from_slice(&transformed);
        Ok(())
    }

    /// Deobfuscates `input` into `output`, reusing `output` capacity.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::InputTooLarge`] when `input.len()` exceeds
    /// [`MAX_PAYLOAD_LEN`].
    pub fn deobfuscate_into(
        &mut self,
        input: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<(), EngineError> {
        let transformed = self.run_cascade(input, false)?;
        output.clear();
        output.extend_from_slice(&transformed);
        Ok(())
    }

    fn run_cascade(&mut self, input: &[u8], encode: bool) -> Result<Vec<u8>, EngineError> {
        if input.len() > MAX_PAYLOAD_LEN {
            return Err(EngineError::InputTooLarge {
                len: input.len(),
                max: MAX_PAYLOAD_LEN,
            });
        }
        let len = input.len();
        self.buf_a.resize(len, 0);
        self.buf_b.resize(len, 0);
        self.buf_a.copy_from_slice(input);

        let mut src_is_a = true;
        if encode {
            for index in 0..self.levels.len() {
                self.apply(index, src_is_a, true);
                src_is_a = !src_is_a;
            }
        } else {
            for index in (0..self.levels.len()).rev() {
                self.apply(index, src_is_a, false);
                src_is_a = !src_is_a;
            }
        }

        let output = if src_is_a {
            self.buf_a.to_vec()
        } else {
            self.buf_b.to_vec()
        };
        wipe_bytes(&mut self.buf_a);
        wipe_bytes(&mut self.buf_b);
        Ok(output)
    }

    fn apply(&mut self, index: usize, src_is_a: bool, encode: bool) {
        let direction = Direction::from_mask(self.reverse_mask, index);
        let Engine {
            levels,
            buf_a,
            buf_b,
            ..
        } = self;
        let table = &levels[index];
        let (src, dst) = if src_is_a {
            (buf_a.as_slice(), buf_b.as_mut_slice())
        } else {
            (buf_b.as_slice(), buf_a.as_mut_slice())
        };
        if encode {
            obfuscate_level(table, direction, src, dst);
        } else {
            deobfuscate_level(table, direction, src, dst);
        }
    }
}

/// Obfuscates `input` with an in-memory keyword list and reverse mask.
///
/// # Errors
///
/// Returns [`EngineError`] when the config is invalid or `input` exceeds
/// [`MAX_PAYLOAD_LEN`].
pub fn obfuscate(
    input: &[u8],
    keywords: &[&str],
    reverse_mask: u16,
) -> Result<Vec<u8>, EngineError> {
    let config = DlpConfig::new(keywords, reverse_mask)?;
    let mut engine = Engine::new(&config)?;
    engine.obfuscate(input)
}

/// Deobfuscates `input` with an in-memory keyword list and reverse mask.
///
/// # Errors
///
/// Returns [`EngineError`] when the config is invalid or `input` exceeds
/// [`MAX_PAYLOAD_LEN`].
pub fn deobfuscate(
    input: &[u8],
    keywords: &[&str],
    reverse_mask: u16,
) -> Result<Vec<u8>, EngineError> {
    let config = DlpConfig::new(keywords, reverse_mask)?;
    let mut engine = Engine::new(&config)?;
    engine.deobfuscate(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_tables_and_workspace() {
        let keywords = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"];
        let config = DlpConfig::new(&keywords, 21).unwrap();
        let mut engine = Engine::new(&config).unwrap();
        let _ = engine.obfuscate(b"secret log line").unwrap();
        let rendered = format!("{engine:?}");
        assert!(!rendered.contains("alpha"));
        assert!(!rendered.contains("secret"));
        assert!(!rendered.contains("forward_table"));
        assert!(!rendered.contains("reverse_mask"));
        assert!(!rendered.contains("21"));
        assert!(rendered.contains("level_count"));
    }

    #[test]
    fn rejects_payload_over_cap() {
        let keywords = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"];
        let config = DlpConfig::new(&keywords, 21).unwrap();
        let mut engine = Engine::new(&config).unwrap();
        let input = vec![b'A'; MAX_PAYLOAD_LEN + 1];
        let err = engine.obfuscate(&input).unwrap_err();
        assert_eq!(
            err,
            EngineError::InputTooLarge {
                len: MAX_PAYLOAD_LEN + 1,
                max: MAX_PAYLOAD_LEN
            }
        );
    }
}
