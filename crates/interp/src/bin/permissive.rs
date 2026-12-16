//! Sends exactly one command in the permissive fail mode and exits with 100 plus the number
//! of the response it was handed, so a test can see which variant the sequence got.

#![no_std]
#![no_main]

use interp::*;

#[fprime_main]
pub fn main() {
    set_fail_mode(FailMode::Permissive);

    exit(match Ref.wasmSeq.LOAD("helloworld") {
        CmdResponse::Ok => 100,
        CmdResponse::InvalidOpcode => 101,
        CmdResponse::ValidationError => 102,
        CmdResponse::FormatError => 103,
        CmdResponse::ExecutionError => 104,
        CmdResponse::Busy => 105,
        CmdResponse::Cleared => 106,
        CmdResponse::DispatchedUntracked => 107,
    });
}
