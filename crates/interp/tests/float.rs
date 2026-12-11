//! Formatting a float is the deepest thing a sequence does without meaning to, and the
//! default guest stack has to hold it.

mod fixture;

use fprime_test::interpreter;
use fprime_test::interpreter::{GuestStack, Limits, Outcome, Script};
use std::cell::RefCell;
use std::rc::Rc;

/// Hands `float_event` its float and keeps the events it emits.
struct Feed {
    value: Option<f64>,
    events: Vec<String>,
}

impl Script for Feed {
    fn serial_recv(&mut self, _port: i32, _blocking: bool) -> Option<Vec<u8>> {
        self.value.take().map(|value| value.to_be_bytes().to_vec())
    }

    fn event(&mut self, _severity: i32, message: &str) {
        self.events.push(message.to_string());
    }
}

/// Runs `float_event` on `value`, checks it printed it both ways, and returns its stack use.
fn format(value: f64) -> GuestStack {
    let feed = Rc::new(RefCell::new(Feed {
        value: Some(value),
        events: vec![],
    }));
    let report = interpreter::run(
        fixture::module("float_event"),
        &Limits::default(),
        Some(feed.clone()),
    )
    .expect("`float_event` should have run");

    let stack = report.guest_stack.expect("a stack region");
    assert!(
        matches!(report.outcome, Outcome::Returned),
        "{value:?}: {:?}, having used {} of {} bytes of guest stack",
        report.outcome,
        stack.used,
        stack.reserved,
    );
    assert_eq!(
        feed.borrow().events,
        [format!("{value:?}"), format!("{value:.3e}")]
    );
    stack
}

/// `core::fmt` prints most floats in a few hundred bytes of stack, and a few in a lot more:
/// when its quick algorithm cannot settle the last digit it starts again with exact
/// arithmetic, on big numbers it keeps on the stack. Which floats those are has nothing to
/// do with how they look, so a sequence meets its first one in flight.
///
/// These are the deepest found for each format over 200,000 random floats; the two formats
/// are not deepest on the same ones. A default stack that only just holds them would not
/// hold them one call further down, or after the next change to how an event is formatted,
/// so this also asks for room to spare.
#[test]
fn the_default_stack_holds_the_floats_that_format_deepest() {
    let mut deepest = 0;
    for value in [
        // Shortest digits, the slow way
        4.0978829106630595e-192,
        -2.8298475056529137e-301,
        842416591236602.8,
        // Fixed digits, the slow way
        -3.103225287640919e207,
        -5.970598349442569e31,
    ] {
        let stack = format(value);
        deepest = deepest.max(stack.used);

        assert!(
            stack.headroom() >= 256,
            "{value:?} used {} of the {} bytes of guest stack, which leaves a sequence \
             too little for frames of its own",
            stack.used,
            stack.reserved,
        );
    }

    // And they are the deep ones: if these start fitting in a quarter of the stack, this
    // test has stopped testing anything.
    assert!(deepest > 1024, "the deepest used only {deepest} bytes");
}

/// The common case, for contrast: a float printed the quick way.
#[test]
fn most_floats_format_the_quick_way() {
    format(21.5);
}
