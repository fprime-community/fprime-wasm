//! Formats events longer than `messagef!`'s 120-byte buffer, each cut a different way.

#![no_std]
#![no_main]

use core::fmt;
use example::*;

/// 130 bytes, in one piece.
const DIGITS: &str = "0123456789012345678901234567890123456789012345678901234567890123456789\
                      012345678901234567890123456789012345678901234567890123456789";

/// Writes a piece that does not fit, ignores being told so, and writes one that would.
struct Careless;

impl fmt::Display for Careless {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f.write_str("\u{e9}\u{e9}");
        f.write_str("!")
    }
}

#[fprime_main]
pub fn main() {
    // One piece longer than the buffer: the part of it that fits is kept.
    messagef!(ActivityHigh, "{}", DIGITS);

    // 1 + 2 * 99 + 1 bytes; '\u{e9}' is two bytes, so 120 falls in the middle of one. The
    // `!` after it would still fit, and must not be written after the cut.
    messagef!(ActivityHigh, "{:\u{e9}<100}!", 7);

    // 119 bytes, then a `Display` that carries on after the cut: its `!` would fit too.
    messagef!(ActivityHigh, "{:a<119}{}", "", Careless);
}
