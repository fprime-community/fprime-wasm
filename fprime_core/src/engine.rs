//! Which `WasmSequencer` engine is running this sequence.

use crate::abi;

/// The base ID of the `WasmSequencer` instance running this sequence, from which each of
/// its commands, channels and parameters is an offset.
///
/// A generated `Svc::WasmSequencer::current()` matches this against the instances its
/// dictionary lists; call that instead, which also checks the engine is one of them.
pub fn engine_base_id() -> u64 {
    unsafe { abi::base_id() as u64 }
}
