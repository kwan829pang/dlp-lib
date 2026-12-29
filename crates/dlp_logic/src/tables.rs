use std::fmt;

use crate::wipe::wipe_bytes;

/// Printable ASCII alphabet size (`0x20..=0x7E`).
pub const ALPHABET_LEN: usize = 95;
/// First printable ASCII byte.
pub const PRINTABLE_MIN: u8 = 0x20;
/// Last printable ASCII byte.
pub const PRINTABLE_MAX: u8 = 0x7E;

const SPECIAL_PRIMES: [usize; 12] = [11, 13, 17, 23, 29, 31, 37, 41, 43, 47, 53, 59];

/// Per-level substitution tables and seed parameters.
///
/// Fields are crate-private key-derived state. This type is not part of the
/// public embed API.
pub(crate) struct LevelTable {
    /// Position stride used in offset computation.
    pub(crate) stride: usize,
    /// Avalanche state at the start of a level pass.
    pub(crate) init_state: usize,
    /// Prime mixed into special-character state updates.
    pub(crate) special_prime: usize,
    /// Forward substitution: shifted index -> printable byte.
    pub(crate) forward_table: [u8; ALPHABET_LEN],
    /// Reverse substitution: `(byte - 0x20)` -> shifted index byte `0x20 + k`.
    pub(crate) reverse_table: [u8; ALPHABET_LEN],
}

impl fmt::Debug for LevelTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LevelTable").finish_non_exhaustive()
    }
}

impl Drop for LevelTable {
    fn drop(&mut self) {
        wipe_bytes(&mut self.forward_table);
        wipe_bytes(&mut self.reverse_table);
        self.stride = 0;
        self.init_state = 0;
        self.special_prime = 0;
    }
}

impl LevelTable {
    /// Builds the bijective tables for 1-based `level` and `keyword`.
    pub(crate) fn from_keyword(keyword: &str, level: usize) -> Self {
        let ascii_sum = keyword
            .bytes()
            .enumerate()
            .map(|(idx, byte)| (byte as usize) * (idx + 3))
            .sum::<usize>();
        let base_shift = (ascii_sum + level * 23) % ALPHABET_LEN;
        let stride = ((keyword.len() * 3 + level) % 17) + 1;
        let init_state = (ascii_sum ^ (level * 41)) % ALPHABET_LEN;
        let special_prime = SPECIAL_PRIMES[(level - 1) % 12];

        let mut forward_table = [0u8; ALPHABET_LEN];
        let mut used = [false; ALPHABET_LEN];
        let mut filled = 0usize;

        for byte in keyword.bytes() {
            if is_printable(byte) {
                let idx = (byte - PRINTABLE_MIN) as usize;
                if !used[idx] {
                    used[idx] = true;
                    forward_table[filled] = byte;
                    filled += 1;
                }
            }
        }

        for i in 0..ALPHABET_LEN {
            if filled == ALPHABET_LEN {
                break;
            }
            let candidate = (base_shift + i) % ALPHABET_LEN;
            if !used[candidate] {
                used[candidate] = true;
                forward_table[filled] = PRINTABLE_MIN + candidate as u8;
                filled += 1;
            }
        }

        let mut reverse_table = [0u8; ALPHABET_LEN];
        for (k, &out) in forward_table.iter().enumerate() {
            reverse_table[(out - PRINTABLE_MIN) as usize] = PRINTABLE_MIN + k as u8;
        }

        Self {
            stride,
            init_state,
            special_prime,
            forward_table,
            reverse_table,
        }
    }
}

/// Returns true when `byte` is in the 95-character printable alphabet.
pub fn is_printable(byte: u8) -> bool {
    (PRINTABLE_MIN..=PRINTABLE_MAX).contains(&byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_bijective() {
        let table = LevelTable::from_keyword("alpha!", 1);
        let mut seen = [false; ALPHABET_LEN];
        for &byte in &table.forward_table {
            assert!(is_printable(byte));
            let idx = (byte - PRINTABLE_MIN) as usize;
            assert!(!seen[idx]);
            seen[idx] = true;
        }
        for k in 0..ALPHABET_LEN {
            let encoded = table.forward_table[k];
            let recovered = table.reverse_table[(encoded - PRINTABLE_MIN) as usize];
            assert_eq!(recovered, PRINTABLE_MIN + k as u8);
        }
    }

    #[test]
    fn debug_redacts_tables() {
        let table = LevelTable::from_keyword("alpha!", 1);
        let rendered = format!("{table:?}");
        assert!(!rendered.contains("alpha"));
        assert!(!rendered.contains("forward_table"));
    }
}
