use crate::tables::{is_printable, LevelTable, ALPHABET_LEN, PRINTABLE_MIN};

/// Sweep direction for one cascade level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Index `0 -> len-1`, additive shift.
    ForwardLeft,
    /// Index `len-1 -> 0`, subtractive shift.
    ReverseRight,
}

impl Direction {
    /// Reads bit `level_index` from `reverse_mask`.
    pub fn from_mask(reverse_mask: u16, level_index: usize) -> Self {
        if (reverse_mask >> level_index) & 1 == 0 {
            Self::ForwardLeft
        } else {
            Self::ReverseRight
        }
    }
}

/// Applies one obfuscation level from `src` into `dst`.
pub fn obfuscate_level(table: &LevelTable, direction: Direction, src: &[u8], dst: &mut [u8]) {
    let mut state = table.init_state;
    match direction {
        Direction::ForwardLeft => {
            for (i, &byte) in src.iter().enumerate() {
                dst[i] = encode_forward(table, byte, i, &mut state);
            }
        }
        Direction::ReverseRight => {
            let len = src.len();
            for i in (0..len).rev() {
                dst[i] = encode_reverse(table, src[i], len - 1 - i, &mut state);
            }
        }
    }
}

/// Applies one deobfuscation level from `src` into `dst`.
pub fn deobfuscate_level(table: &LevelTable, direction: Direction, src: &[u8], dst: &mut [u8]) {
    let mut state = table.init_state;
    match direction {
        Direction::ForwardLeft => {
            for (i, &byte) in src.iter().enumerate() {
                dst[i] = decode_forward(table, byte, i, &mut state);
            }
        }
        Direction::ReverseRight => {
            let len = src.len();
            for i in (0..len).rev() {
                dst[i] = decode_reverse(table, src[i], len - 1 - i, &mut state);
            }
        }
    }
}

#[inline]
fn encode_forward(table: &LevelTable, byte: u8, pos: usize, state: &mut usize) -> u8 {
    if !is_printable(byte) {
        return byte;
    }
    let idx = (byte - PRINTABLE_MIN) as usize;
    let offset = offset(*state, pos, table.stride);
    let shifted = (idx + offset) % ALPHABET_LEN;
    let out_byte = table.forward_table[shifted];
    *state = next_state(*state, table, out_byte);
    out_byte
}

#[inline]
fn encode_reverse(table: &LevelTable, byte: u8, pos: usize, state: &mut usize) -> u8 {
    if !is_printable(byte) {
        return byte;
    }
    let idx = (byte - PRINTABLE_MIN) as usize;
    let offset = offset(*state, pos, table.stride);
    let shifted = (ALPHABET_LEN + idx - offset) % ALPHABET_LEN;
    let out_byte = table.forward_table[shifted];
    *state = next_state(*state, table, out_byte);
    out_byte
}

#[inline]
fn decode_forward(table: &LevelTable, cipher_byte: u8, pos: usize, state: &mut usize) -> u8 {
    if !is_printable(cipher_byte) {
        return cipher_byte;
    }
    let shifted =
        (table.reverse_table[(cipher_byte - PRINTABLE_MIN) as usize] - PRINTABLE_MIN) as usize;
    let offset = offset(*state, pos, table.stride);
    let orig_idx = (ALPHABET_LEN + shifted - offset) % ALPHABET_LEN;
    *state = next_state(*state, table, cipher_byte);
    PRINTABLE_MIN + orig_idx as u8
}

#[inline]
fn decode_reverse(table: &LevelTable, cipher_byte: u8, pos: usize, state: &mut usize) -> u8 {
    if !is_printable(cipher_byte) {
        return cipher_byte;
    }
    let shifted =
        (table.reverse_table[(cipher_byte - PRINTABLE_MIN) as usize] - PRINTABLE_MIN) as usize;
    let offset = offset(*state, pos, table.stride);
    let orig_idx = (shifted + offset) % ALPHABET_LEN;
    *state = next_state(*state, table, cipher_byte);
    PRINTABLE_MIN + orig_idx as u8
}

#[inline]
fn offset(state: usize, pos: usize, stride: usize) -> usize {
    (state + pos.wrapping_mul(stride)) % ALPHABET_LEN
}

#[inline]
fn next_state(state: usize, table: &LevelTable, out_byte: u8) -> usize {
    let out_norm = (out_byte - PRINTABLE_MIN) as usize;
    if out_byte.is_ascii_alphanumeric() {
        (state + out_norm + 7) % ALPHABET_LEN
    } else {
        (state * 3 + out_norm + table.special_prime) % ALPHABET_LEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::LevelTable;

    #[test]
    fn level_round_trip_both_directions() {
        let table = LevelTable::from_keyword("alpha!", 1);
        let input = b"Hello, World!\nTab\there";
        for direction in [Direction::ForwardLeft, Direction::ReverseRight] {
            let mut mid = vec![0u8; input.len()];
            let mut out = vec![0u8; input.len()];
            obfuscate_level(&table, direction, input, &mut mid);
            deobfuscate_level(&table, direction, &mid, &mut out);
            assert_eq!(out, input);
            assert_eq!(mid[13], b'\n');
        }
    }
}
