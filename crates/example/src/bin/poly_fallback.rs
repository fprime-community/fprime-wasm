//! Reads a PolyDb entry that may not be good, and carries on either way: a good speed is written
//! on doubled, otherwise the sequence says why it could not use it and writes 0.

#![no_std]
#![no_main]

use example::Dict::Svc::PolyDbCfg::PolyDbEntry::*;
use example::*;

#[fprime_main]
pub fn main() {
    let speed = match f32::try_read_poly(POLYDB_ENTRY_00) {
        Ok((speed, _)) => speed * 2.0,
        Err(PolyReadError::Stale) => {
            CdhCore.cmdDisp.CMD_NO_OP_STRING("speed is stale");
            0.0
        }
        Err(PolyReadError::Failed) => {
            CdhCore.cmdDisp.CMD_NO_OP_STRING("speed failed");
            0.0
        }
        Err(PolyReadError::WrongType) => {
            CdhCore.cmdDisp.CMD_NO_OP_STRING("speed is not an F32");
            0.0
        }
    };

    speed.write_poly(POLYDB_ENTRY_01);
}
