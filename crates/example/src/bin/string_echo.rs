//! Echoes one string from its inbox.

#![no_std]
#![no_main]

use example::*;

#[fprime_main]
pub fn main() {
    let inbox = serial_in!(String<8>, 0);
    let outbox = serial_out!(String<8>, 0);

    outbox.send(inbox.recv_block());
}
