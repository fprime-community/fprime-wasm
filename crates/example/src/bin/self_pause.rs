#![no_std]
#![no_main]

use example::*;

/// Pauses whichever engine is running it, and only that one: the same module loaded on
/// `Ref.wasmSeq` or `Ref.wasmSeq2` commands its own engine and reads its own telemetry and
/// parameters.
#[fprime_main]
pub fn main() {
    set_fail_mode(FailMode::Checked);

    let engine = Svc::WasmSequencer::current();
    engine.PAUSE();

    // Reload only when this engine has failed a sequence, at a fuel it is configured for.
    let (failed, _) = Tlm::Svc::WasmSequencer::current().SequencesFailed();
    if failed > 0 && Prm::Svc::WasmSequencer::current().INSTRUCTION_FUEL() > 0 {
        engine.LOAD("next.wasm");
    }

    engine.CONTINUE();
}
