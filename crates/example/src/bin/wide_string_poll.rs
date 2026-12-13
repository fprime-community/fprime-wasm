//! Polls its inbox once for a string and echoes it. The string's length goes on the wire as
//! a `u64` and is held as a `u32`, so it is bigger serialized than it is in memory.

#![no_std]
#![no_main]

use example::*;

#[fprime_main]
pub fn main() {
    let inbox = serial_in!(fprime_core::String<4, u64>, 0);
    let outbox = serial_out!(fprime_core::String<4, u64>, 0);

    if let Some(value) = inbox.recv_poll() {
        outbox.send(value);
    }
}
