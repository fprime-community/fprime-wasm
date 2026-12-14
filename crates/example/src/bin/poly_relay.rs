//! Reads a PolyDb entry and writes it on, doubled, stamped with the time it was measured; then
//! records that it ran in a second entry, stamped now.

#![no_std]
#![no_main]

use example::Dict::Svc::PolyDbCfg::PolyDbEntry::*;
use example::*;

#[fprime_main]
pub fn main() {
    let (speed, measured) = f32::read_poly(POLYDB_ENTRY_00);
    (speed * 2.0).write_poly_time(POLYDB_ENTRY_01, measured);

    let (count, _) = u32::read_poly(POLYDB_ENTRY_03);
    (count + 1).write_poly(POLYDB_ENTRY_04);
}
