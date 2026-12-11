//! The `command` probes; see the crate docs.

#![no_std]
#![no_main]

use probes::*;

#[fprime_main]
pub fn main() {
    set_fail_mode(FailMode::Permissive);
    probes::command(which());
}
