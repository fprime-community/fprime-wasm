//! `messagef!` events.

use example::*;
use fprime_test::*;

/// A message too long for `messagef!`'s buffer is cut rather than panicking, and the event
/// is a prefix of the message: the longest that fits and ends on a whole character, with
/// nothing after the cut, whatever the pieces it was written in.
#[fprime_test(sequence = "long_event")]
fn long_formatted_events_are_cut_to_a_prefix(t: Test) {
    // A piece longer than the buffer is cut, not dropped.
    let digits = "0123456789".repeat(12);
    assert_eq!(digits.len(), 120);
    t.expect_event_exactly(&digits);

    // The cut backs up to a whole character, and a piece that would fit after it is not
    // written.
    let padded = std::format!("7{}", "\u{e9}".repeat(59));
    assert_eq!(padded.len(), 119);
    t.expect_event_exactly(&padded);

    // Nor is one written by a `Display` that ignored the cut.
    t.expect_event_exactly(&"a".repeat(119));
}
