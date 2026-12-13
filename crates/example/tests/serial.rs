//! A serial inbox's buffer is the type's wire size, not its size in memory.

use example::*;
use fprime_test::*;

const SCALAR_STRUCT_SIZE: usize = <Dict::Ref::ScalarStruct as Serializable>::SIZE;

#[fprime_test(sequence = "struct_echo")]
fn a_full_size_struct_is_received(t: Test) {
    let bytes: [u8; SCALAR_STRUCT_SIZE] = core::array::from_fn(|i| i as u8);
    let value = Dict::Ref::ScalarStruct::deserialize(&bytes, Wire);

    t.initial_serial(0, bytes);

    t.expect_serial_recv(serial_recv(0).blocking().finding_a_message());
    t.expect_serial_send(serial_send(0).of(value));
}

/// The host must refuse a message one byte longer than the buffer, rather than write past it.
#[fprime_test(sequence = "struct_echo")]
fn a_message_longer_than_the_struct_is_refused(t: Test) {
    t.initial_serial(0, [0u8; SCALAR_STRUCT_SIZE + 1]);

    t.never_serial_recv(serial_recv(0).finding_a_message());
    t.expect_outcome(Outcome::Trapped("Host".into()));
}

/// The same string as `wide_string_poll` holds it: a `u64` length, then four bytes.
const WIDE_STRING: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 4, b's', b'a', b'f', b'e'];

/// The other direction, through the polling receive: a value bigger on the wire than in
/// memory. Sized from memory, the buffer was too small for a message of full length.
#[fprime_test(sequence = "wide_string_poll")]
fn a_value_bigger_on_the_wire_than_in_memory_is_received(t: Test) {
    t.initial_serial(0, WIDE_STRING);

    t.expect_serial_recv(serial_recv(0).polling().finding_a_message());
    t.expect_serial_send(serial_send(0).of(WIDE_STRING));
}

/// A polling receive refuses a message longer than its buffer too.
#[fprime_test(sequence = "wide_string_poll")]
fn a_polled_message_longer_than_the_value_is_refused(t: Test) {
    let mut bytes = [0u8; WIDE_STRING.len() + 1];
    bytes[..WIDE_STRING.len()].copy_from_slice(&WIDE_STRING);
    t.initial_serial(0, bytes);

    t.never_serial_recv(serial_recv(0).finding_a_message());
    t.expect_outcome(Outcome::Trapped("Host".into()));
}
