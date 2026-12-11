//! Reads the clock twice and compares the readings.

#![no_std]
#![no_main]

use probes::*;

#[fprime_main]
pub fn main() {
    let a = now();
    let b = now();
    messagef!(Diagnostic, "{:?}", a);
    serial_out!(bool, RESULT_PORT).send(a <= b);
}
