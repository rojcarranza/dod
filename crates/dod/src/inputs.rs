//! The inputs that dod makes for property and fuzz tests, from a fixed seed: in each run and on
//! each system the same.

use crate::runners::{CASES, SEED};

/// The letters that a text is made of: each part has the same share of them. Most scripts go wrong
/// on white space, on a mark that a shell reads, or on a letter of more than one byte.
const LETTERS: [&str; 6] = [
    "abcdefghijklmnopqrstuvwxyz",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "0123456789",
    " \t\n",
    "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~",
    "\u{e9}\u{df}\u{416}\u{65e5}\u{1f600}\u{301}",
];

/// Texts. The first is empty and they grow from there, so that the first one a test fails on is a
/// short one.
pub fn texts() -> Vec<String> {
    let mut random = Random(SEED);
    let text = |at: usize| {
        let length = random.length(at, 1 + at / 4);
        (0..length).map(|_| random.letter()).collect()
    };
    (0..CASES).map(text).collect()
}

/// Raw bytes, which grow as the texts do. Every other one is a text, since much code refuses what
/// is no text before it does anything else.
pub fn bytes() -> Vec<Vec<u8>> {
    let mut random = Random(SEED);
    let input = |at: usize| {
        let length = random.length(at, 4 * at);
        if at.is_multiple_of(2) {
            let text: String = (0..length).map(|_| random.letter()).collect();
            text.into_bytes()
        } else {
            (0..length).map(|_| random.below(256) as u8).collect()
        }
    };
    (0..CASES).map(input).collect()
}

/// SplitMix64. The standard library's own source of random numbers takes no seed.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut number = self.0;
        number = (number ^ (number >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        number = (number ^ (number >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        number ^= number >> 31;
        (number % end as u64) as usize
    }

    /// How many parts the input at this place has.
    fn length(&mut self, at: usize, most: usize) -> usize {
        if at == 0 { 0 } else { 1 + self.below(most) }
    }

    fn letter(&mut self) -> char {
        let letters: Vec<char> = LETTERS[self.below(LETTERS.len())].chars().collect();
        letters[self.below(letters.len())]
    }
}
