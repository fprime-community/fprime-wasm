//! The modules `core_fuzz` runs: each reads a probe index from a control port, then puts one
//! dictionary type through one part of `fprime_core` and reports what it got.
//!
//! Every function here is generated from the dictionary by `build.rs`, in the order
//! `core_fuzz`'s plan gives them, so the fuzzer can choose one by index.
#![no_std]
#![allow(nonstandard_style)]
#![allow(dead_code)]
#![allow(unused_imports)]

include!(concat!(env!("OUT_DIR"), "/dictionary.rs"));

pub use Cmd::*;
pub use fprime_core::*;

include!(concat!(env!("OUT_DIR"), "/probes.rs"));

/// The probe index the fuzzer chose for this run.
pub fn which() -> u32 {
    serial_in!(u32, CONTROL_PORT).recv_block()
}
