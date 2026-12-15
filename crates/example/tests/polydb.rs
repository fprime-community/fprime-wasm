//! PolyDb reads and writes, end to end: the wire bytes a sequence sends and the values it
//! decodes from the host's, which are big-endian on a little-endian guest.

use example::Dict::Svc::PolyDbCfg::PolyDbEntry::*;
use example::*;
use fprime_test::*;

/// `Fw::TimeValue` as F Prime serializes it: `timeBase: U16`, `timeContext: U8`, then
/// `seconds` and `useconds`.
fn time_bytes(base: u16, context: u8, seconds: u32, useconds: u32) -> Vec<u8> {
    let mut bytes = base.to_be_bytes().to_vec();
    bytes.push(context);
    bytes.extend_from_slice(&seconds.to_be_bytes());
    bytes.extend_from_slice(&useconds.to_be_bytes());
    bytes
}

/// A read, decoded, and a write of what was computed from it, carrying the read's own time.
#[fprime_test(sequence = "poly_relay")]
fn a_value_is_read_doubled_and_written_on(t: Test) {
    t.initial_poly_at(POLYDB_ENTRY_00, 21.5f32, 5, 250_000);
    t.initial_poly(POLYDB_ENTRY_03, 41u32);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(43.0f32).at(5, 250_000))
        .because("write_poly_time carries the time it was given, not the clock");
    t.expect_poly_read(POLYDB_ENTRY_03);
    t.expect_poly_write(poly_write(POLYDB_ENTRY_04).of(42u32).at(0, 0));
    t.never_poly_write(poly_write(POLYDB_ENTRY_00));
    t.expect_ok();
}

/// The bytes on the wire, spelled out rather than built by the same encoder the matcher
/// uses: tag `F32` (9) and 43.0 as big-endian IEEE 754.
#[fprime_test(sequence = "poly_relay")]
fn a_write_is_big_endian_on_the_wire(t: Test) {
    t.initial_poly(POLYDB_ENTRY_00, 21.5f32);
    t.initial_poly(POLYDB_ENTRY_03, 0x0102_0304u32);

    t.expect_poly_write(
        poly_write(POLYDB_ENTRY_01)
            .of(43.0f32)
            .at_time_bytes(&time_bytes(0, 0, 0, 0)),
    );
    t.expect_poly_write(poly_write(POLYDB_ENTRY_04).of(0x0102_0305u32));
}

/// `write_poly` stamps the value with the clock, which a test's run advances with each sleep.
#[fprime_test(sequence = "poly_relay")]
fn a_write_stamped_now_carries_the_time_the_guest_read(t: Test) {
    t.initial_poly(POLYDB_ENTRY_00, 1.0f32);
    t.initial_poly(POLYDB_ENTRY_03, 0u32);

    t.expect_time_read();
    t.expect_poly_write(poly_write(POLYDB_ENTRY_04).of(1u32).at(0, 0));
}

/// The time a read hands the guest is the one supplied, base and context included.
#[fprime_test(sequence = "poly_relay")]
fn write_poly_time_passes_the_read_time_through(t: Test) {
    t.initial_poly_at(POLYDB_ENTRY_00, 1.0f32, 1_700_000_000, 999_999);
    t.initial_poly(POLYDB_ENTRY_03, 0u32);

    t.expect_poly_write(
        poly_write(POLYDB_ENTRY_01)
            .of(2.0f32)
            .at_time_bytes(&time_bytes(0, 0, 1_700_000_000, 999_999)),
    );
}

/// A stale measurement fails the sequence before anything is written.
#[fprime_test(sequence = "poly_relay")]
fn a_stale_read_fails_the_sequence(t: Test) {
    t.initial_poly_stale(POLYDB_ENTRY_00, 21.5f32);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.never_poly_write(poly_write(POLYDB_ENTRY_01));
    t.expect_panic(PanicCode::PolyMeasurementStale as i32);
}

/// So does a failed one.
#[fprime_test(sequence = "poly_relay")]
fn a_failed_read_fails_the_sequence(t: Test) {
    t.initial_poly_failed(POLYDB_ENTRY_00, 21.5f32);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.never_poly_write(poly_write(POLYDB_ENTRY_01));
    t.expect_panic(PanicCode::PolyMeasurementFailed as i32);
}

/// An entry holding another type than the one read fails it too, rather than reinterpreting
/// the bits.
#[fprime_test(sequence = "poly_relay")]
fn reading_the_wrong_type_fails_the_sequence(t: Test) {
    t.initial_poly(POLYDB_ENTRY_00, 21.5f64);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.never_poly_write(poly_write(POLYDB_ENTRY_01));
    t.expect_panic(PanicCode::TypeConversionFailed as i32);
}

/// An entry nobody wrote holds no value at all, which the sequencer refuses to pass on.
#[fprime_test(sequence = "poly_relay")]
fn reading_an_entry_never_written_fails_the_sequence(t: Test) {
    t.expect_poly_read(POLYDB_ENTRY_00);
    t.expect_outcome(Outcome::Trapped("Host".into()));
}

/// A step can change what an entry holds for the reads after it.
#[fprime_test(sequence = "poly_relay")]
fn a_step_can_set_an_entry(t: Test) {
    t.initial_poly(POLYDB_ENTRY_00, 1.0f32);
    t.initial_poly(POLYDB_ENTRY_03, 0u32);

    t.expect_poly_read(POLYDB_ENTRY_00)
        .sets_poly(POLYDB_ENTRY_03, 99u32);
    t.expect_poly_write(poly_write(POLYDB_ENTRY_04).of(100u32));
}

/// Every type round-trips through the run's PolyDb, which keeps what the sequence wrote. The
/// sequence checks each value it reads back, so a byte-order slip in either direction exits
/// non-zero.
#[fprime_test(sequence = "poly_types")]
fn every_type_round_trips(t: Test) {
    t.expect_poly_write(poly_write(POLYDB_ENTRY_00).of(0x12u8));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(-2i8));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_03).of(0x1234u16));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_04).of(-0x1234i16));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_05).of(0x1234_5678u32));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_06).of(-0x1234_5678i32));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_07).of(0x0102_0304_0506_0708u64));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_08).of(-0x0102_0304_0506_0708i64));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_09).of(1.5f32));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_00).of(-1.5f64));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(true));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_03).of(false));
    t.expect_exit(0);
}

/// `try_read_poly` hands a good value to the sequence like `read_poly` does.
#[fprime_test(sequence = "poly_fallback")]
fn a_good_value_is_used_when_tried(t: Test) {
    t.initial_poly(POLYDB_ENTRY_00, 21.5f32);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.never_command(CdhCore.cmdDisp.CMD_NO_OP_STRING);
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(43.0f32));
    t.expect_ok();
}

/// A stale value is reported to the sequence, which carries on instead of failing.
#[fprime_test(sequence = "poly_fallback")]
fn a_stale_value_is_reported_when_tried(t: Test) {
    t.initial_poly_stale(POLYDB_ENTRY_00, 21.5f32);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.expect_command(CdhCore.cmdDisp.CMD_NO_OP_STRING("speed is stale"));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(0.0f32));
    t.expect_ok();
}

/// So is a failed one.
#[fprime_test(sequence = "poly_fallback")]
fn a_failed_value_is_reported_when_tried(t: Test) {
    t.initial_poly_failed(POLYDB_ENTRY_00, 21.5f32);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.expect_command(CdhCore.cmdDisp.CMD_NO_OP_STRING("speed failed"));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(0.0f32));
    t.expect_ok();
}

/// So is a value of another type.
#[fprime_test(sequence = "poly_fallback")]
fn the_wrong_type_is_reported_when_tried(t: Test) {
    t.initial_poly(POLYDB_ENTRY_00, 21.5f64);

    t.expect_poly_read(POLYDB_ENTRY_00);
    t.expect_command(CdhCore.cmdDisp.CMD_NO_OP_STRING("speed is not an F32"));
    t.expect_poly_write(poly_write(POLYDB_ENTRY_01).of(0.0f32));
    t.expect_ok();
}

/// An entry nobody wrote still ends the sequence: the sequencer does that before the read
/// returns, so there is nothing for the sequence to handle.
#[fprime_test(sequence = "poly_fallback")]
fn an_entry_never_written_fails_even_when_tried(t: Test) {
    t.expect_poly_read(POLYDB_ENTRY_00);
    t.never_poly_write(poly_write(POLYDB_ENTRY_01));
    t.expect_outcome(Outcome::Trapped("Host".into()));
}
