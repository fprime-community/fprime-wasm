//! Calls the PolyDb host functions directly, outside what `fprime_core` would ever pass, so a
//! test can check each argument the sequencer traps on. Which call is made is the first
//! argument byte the sequence was invoked with.

#![no_std]
#![no_main]

use interp::*;

#[link(wasm_import_module = "fprime_v1")]
unsafe extern "C" {
    #[link_name = "poly_read"]
    fn poly_read(entry: i64, time_ptr: u32, time_size: u32, value_ptr: u32, value_size: u32)
    -> i32;
    #[link_name = "poly_write"]
    fn poly_write(
        entry: i64,
        status: i32,
        time_ptr: u32,
        time_size: u32,
        value_ptr: u32,
        value_size: u32,
    );
    #[link_name = "args"]
    fn args(ptr: u32, size: u32) -> i32;
}

static mut TIME: [u8; 11] = [0; 11];
static mut VALUE: [u8; 16] = [0; 16];
static mut ARGS: [u8; 1] = [0];

#[fprime_main]
pub fn main() {
    let time = (&raw mut TIME) as u32;
    let value = (&raw mut VALUE) as u32;
    let case = unsafe {
        args((&raw mut ARGS) as u32, 1);
        ARGS[0]
    };
    // A good U32 write: tag 5, then 0x01020304.
    unsafe { VALUE[..8].copy_from_slice(&[0, 0, 0, 5, 1, 2, 3, 4]) };

    unsafe {
        match case {
            // Reads: a short time buffer, a value buffer too small for the widest type, an id
            // that is not a PolyDbEntry constant, and one past its U32.
            1 => drop(poly_read(0, time, 10, value, 12)),
            2 => drop(poly_read(0, time, 11, value, 11)),
            3 => drop(poly_read(9, time, 11, value, 12)),
            4 => drop(poly_read(1 << 32, time, 11, value, 12)),
            // Writes: a long time buffer, a value past the widest, an unknown status, a value
            // shorter than its tag says, and a time with a whole second of microseconds.
            5 => poly_write(0, 0, time, 12, value, 8),
            6 => poly_write(0, 0, time, 11, value, 13),
            7 => poly_write(0, 3, time, 11, value, 8),
            8 => poly_write(0, 0, time, 11, value, 7),
            9 => {
                TIME[7..11].copy_from_slice(&1_000_000u32.to_be_bytes());
                poly_write(0, 0, time, 11, value, 8)
            }
            // The good write, with bytes past the value the host ignores.
            10 => poly_write(8, 2, time, 11, value, 12),
            _ => {}
        }
    }
}
