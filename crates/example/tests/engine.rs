//! `Svc::WasmSequencer::current()`: one module, commanding and reading whichever engine runs
//! it.

use example::*;
use fprime_test::*;

/// On `Ref.wasmSeq` it reads and commands `Ref.wasmSeq`, and nothing on the other engine.
#[fprime_test(sequence = "self_pause")]
fn commands_the_first_engine(t: Test) {
    t.running_on(Ref.wasmSeq.base_id);
    t.initial_telemetry(Ref.wasmSeq.SequencesFailed, 1u64);
    t.initial_parameter(Ref.wasmSeq.INSTRUCTION_FUEL, 20u64);
    t.expect_command(Ref.wasmSeq.PAUSE());
    t.expect_telemetry_read(Ref.wasmSeq.SequencesFailed);
    t.expect_parameter_read(Ref.wasmSeq.INSTRUCTION_FUEL);
    t.expect_command(Ref.wasmSeq.LOAD("next.wasm"));
    t.expect_command(Ref.wasmSeq.CONTINUE());
    t.never_command(Ref.wasmSeq2.PAUSE);
    t.never_telemetry_read(Ref.wasmSeq2.SequencesFailed);
    t.never_parameter_read(Ref.wasmSeq2.INSTRUCTION_FUEL);
    t.expect_ok();
}

/// The same module on `Ref.wasmSeq2` reads and commands `Ref.wasmSeq2` instead.
#[fprime_test(sequence = "self_pause")]
fn commands_the_second_engine(t: Test) {
    t.running_on(Ref.wasmSeq2.base_id);
    t.initial_telemetry(Ref.wasmSeq2.SequencesFailed, 1u64);
    t.initial_parameter(Ref.wasmSeq2.INSTRUCTION_FUEL, 20u64);
    t.expect_command(Ref.wasmSeq2.PAUSE());
    t.expect_telemetry_read(Ref.wasmSeq2.SequencesFailed);
    t.expect_parameter_read(Ref.wasmSeq2.INSTRUCTION_FUEL);
    t.expect_command(Ref.wasmSeq2.LOAD("next.wasm"));
    t.expect_command(Ref.wasmSeq2.CONTINUE());
    t.never_command(Ref.wasmSeq.PAUSE);
    t.never_telemetry_read(Ref.wasmSeq.SequencesFailed);
    t.never_parameter_read(Ref.wasmSeq.INSTRUCTION_FUEL);
    t.expect_ok();
}

/// No failed sequences on its own engine: no reload, and the parameter is never read.
#[fprime_test(sequence = "self_pause")]
fn healthy_engine_is_not_reloaded(t: Test) {
    t.running_on(Ref.wasmSeq2.base_id);
    t.initial_telemetry(Ref.wasmSeq2.SequencesFailed, 0u64);
    t.expect_command(Ref.wasmSeq2.PAUSE());
    t.expect_command(Ref.wasmSeq2.CONTINUE());
    t.never_command(Ref.wasmSeq2.LOAD);
    t.never_parameter_read(Ref.wasmSeq2.INSTRUCTION_FUEL);
    t.expect_ok();
}

/// An engine this dictionary does not list fails the sequence before it commands anything,
/// rather than sending another engine's opcodes.
#[fprime_test(sequence = "self_pause")]
fn unknown_engine_commands_nothing(t: Test) {
    t.running_on(0x2000_0000u32);
    t.never_command(Ref.wasmSeq.PAUSE);
    t.never_command(Ref.wasmSeq2.PAUSE);
    // 12 is PanicCode::UnknownEngine.
    t.expect_panic(12);
}

/// `current()` chooses among the topology's own values, in each of the three trees.
#[test]
fn instances_are_the_topology_values() {
    assert_eq!(Svc::WasmSequencer::INSTANCES, [Ref.wasmSeq, Ref.wasmSeq2]);
    assert_eq!(
        Tlm::Svc::WasmSequencer::INSTANCES,
        [Tlm::Ref.wasmSeq, Tlm::Ref.wasmSeq2]
    );
    assert_eq!(
        Prm::Svc::WasmSequencer::INSTANCES,
        [Prm::Ref.wasmSeq, Prm::Ref.wasmSeq2]
    );
}

/// The base ID plus the component's offset is the ID FPP assigned each instance.
#[test]
fn instance_ids_match_the_dictionary() {
    assert_eq!(Ref.wasmSeq.base_id, 0x1000_7000);
    assert_eq!(Ref.wasmSeq2.base_id, 0x1000_8000);
    assert_eq!(Desc::Cmd::Ref::wasmSeq::PAUSE.opcode, 0x1000_7005);
    assert_eq!(Desc::Cmd::Ref::wasmSeq2::PAUSE.opcode, 0x1000_8005);
    assert_eq!(Desc::Tlm::Ref::wasmSeq2::SequencesFailed.id, 0x1000_8003);
    assert_eq!(Desc::Prm::Ref::wasmSeq2::INSTRUCTION_FUEL.id, 0x1000_8001);
}
