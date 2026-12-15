#![no_std]

// Lets `fprime_macros` output, which names this crate as `::fprime_core`, expand inside it too.
extern crate self as fprime_core;

mod abi;
mod cmd;
mod konst;
mod log;
mod panic;
pub mod poly;
mod prm;
mod serial;
mod serializable;
mod sleep;
mod string;
pub mod time;
mod tlm;

/// Dictionary point descriptors for generated `Desc` consts and test scaffolding.
#[cfg(not(target_family = "wasm"))]
pub mod desc;

pub use cmd::*;
pub use konst::*;
pub use log::*;
pub use panic::*;
pub use poly::PolyReadError;
pub use prm::*;
pub use serial::*;
pub use serializable::*;
pub use sleep::*;
pub use string::*;
pub use tlm::*;

pub use core::fmt::Write;
pub use fprime_macros::*;
