//! Echoes one struct from its inbox. Its buffer is the struct's serialized size, which is
//! smaller than the struct is in memory.

#![no_std]
#![no_main]

use example::*;

#[fprime_main]
pub fn main() {
    let inbox = serial_in!(Dict::Ref::ScalarStruct, 0);
    let outbox = serial_out!(Dict::Ref::ScalarStruct, 0);

    outbox.send(inbox.recv_block());
}
