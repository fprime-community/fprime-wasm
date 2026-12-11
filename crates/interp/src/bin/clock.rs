//! Reads the clock and sends the reading back, so a test can see which time got through.

#![no_std]
#![no_main]

use interp::*;

#[fprime_main]
pub fn main() {
    serial_out!(Dict::Fw::TimeValue, 0).send(now());
}
