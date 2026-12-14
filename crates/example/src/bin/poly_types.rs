//! Writes one value of every PolyDb type, then reads each back and exits with the index of
//! the first that did not survive the round trip, or 0.

#![no_std]
#![no_main]

use example::Dict::Svc::PolyDbCfg::PolyDbEntry::*;
use example::*;

#[fprime_main]
pub fn main() {
    0x12u8.write_poly(POLYDB_ENTRY_00);
    (-2i8).write_poly(POLYDB_ENTRY_01);
    0x1234u16.write_poly(POLYDB_ENTRY_03);
    (-0x1234i16).write_poly(POLYDB_ENTRY_04);
    0x1234_5678u32.write_poly(POLYDB_ENTRY_05);
    (-0x1234_5678i32).write_poly(POLYDB_ENTRY_06);
    0x0102_0304_0506_0708u64.write_poly(POLYDB_ENTRY_07);
    (-0x0102_0304_0506_0708i64).write_poly(POLYDB_ENTRY_08);
    1.5f32.write_poly(POLYDB_ENTRY_09);

    let check = |ok: bool, n: i32| {
        if !ok {
            exit(n)
        }
    };
    check(u8::read_poly(POLYDB_ENTRY_00).0 == 0x12, 1);
    check(i8::read_poly(POLYDB_ENTRY_01).0 == -2, 2);
    check(u16::read_poly(POLYDB_ENTRY_03).0 == 0x1234, 3);
    check(i16::read_poly(POLYDB_ENTRY_04).0 == -0x1234, 4);
    check(u32::read_poly(POLYDB_ENTRY_05).0 == 0x1234_5678, 5);
    check(i32::read_poly(POLYDB_ENTRY_06).0 == -0x1234_5678, 6);
    check(
        u64::read_poly(POLYDB_ENTRY_07).0 == 0x0102_0304_0506_0708,
        7,
    );
    check(
        i64::read_poly(POLYDB_ENTRY_08).0 == -0x0102_0304_0506_0708,
        8,
    );
    check(f32::read_poly(POLYDB_ENTRY_09).0 == 1.5, 9);

    // Entries are reused for the last three types, which the run's PolyDb overwrites.
    (-1.5f64).write_poly(POLYDB_ENTRY_00);
    true.write_poly(POLYDB_ENTRY_01);
    false.write_poly(POLYDB_ENTRY_03);
    check(f64::read_poly(POLYDB_ENTRY_00).0 == -1.5, 10);
    check(bool::read_poly(POLYDB_ENTRY_01).0, 11);
    check(!bool::read_poly(POLYDB_ENTRY_03).0, 12);
    exit(0);
}
