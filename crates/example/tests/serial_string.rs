//! A string off the wire is bytes until it has been checked: an `Fw::String` need not be
//! UTF-8, and a `str` must be.

use example::*;
use fprime_test::*;

#[fprime_test(sequence = "string_echo")]
fn a_utf8_string_is_received(t: Test) {
    // "hé", after its `FwSizeStoreType` length.
    t.initial_serial(0, [0u8, 3, b'h', 0xC3, 0xA9]);

    t.expect_serial_recv(serial_recv(0).blocking().finding_a_message());
    t.expect_serial_send(serial_send(0).of(example::String::<8>::try_from("hé").unwrap()));
}

/// F Prime cuts a string that is too long at a byte. Cut in a character, it arrives without
/// that character rather than not at all.
#[fprime_test(sequence = "string_echo")]
fn a_string_cut_in_a_character_is_received_without_it(t: Test) {
    // "1234567é" cut to eight bytes: the first of "é"'s two is the last of them.
    t.initial_serial(0, [0u8, 8, b'1', b'2', b'3', b'4', b'5', b'6', b'7', 0xC3]);

    t.expect_serial_recv(serial_recv(0).blocking().finding_a_message());
    t.expect_serial_send(serial_send(0).of(example::String::<8>::try_from("1234567").unwrap()));
}

/// The sequences are release builds, so this is the check a release build makes.
#[fprime_test(sequence = "string_echo")]
fn a_string_that_is_not_utf8_is_refused(t: Test) {
    // An overlong encoding of '/': two bytes for what one holds.
    t.initial_serial(0, [0u8, 2, 0xC0, 0xAF]);

    t.never_serial_send(serial_send(0));
    t.expect_outcome(Outcome::Panicked(PanicCode::InvalidStatus as i32));
}
