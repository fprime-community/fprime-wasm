//! Sends exactly one command in the default fail mode, which checks its response.

#![no_std]
#![no_main]

use interp::*;

#[fprime_main]
pub fn main() {
    Ref.wasmSeq.LOAD("helloworld");
}
