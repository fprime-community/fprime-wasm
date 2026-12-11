//! Formats a float from its inbox into two events: as its shortest digits, then to a fixed
//! number of them.

#![no_std]
#![no_main]

use interp::*;

#[fprime_main]
pub fn main() {
    let value = serial_in!(f64, 0).recv_block();
    messagef!(ActivityHigh, "{:?}", value);
    messagef!(ActivityHigh, "{:.3e}", value);
}
