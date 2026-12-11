//! Whether a run did what its case says it must.
//!
//! The checks need no knowledge of any particular bug: the guest must offer buffers of the
//! model's wire size, emit the model's `Debug` text, echo the model's bytes, and end as the
//! model says. A trap or an unexplained `panic(0)` is always a finding.

use crate::case::{Case, End, Want};
use crate::model::code;
use fprime_test::interpreter::{Call, GuestStack, Outcome, Report};
use std::collections::BTreeSet;

/// How `Outcome::Trapped` names a trap the host raised on purpose.
const HOST_TRAP: &str = "Host";

/// The longest event text `messagef!` holds before it must cut or fail.
const MESSAGE_BUFFER: usize = 120;

/// Every category a finding can have, for `--ignore` to check a name against.
pub const CATEGORIES: &[&str] = &[
    "abi-size",
    "rust-panic",
    "stack-overflow",
    "stack",
    "trap",
    "panic-code",
    "missed-panic",
    "event-text",
    "echo",
    "command-encoding",
    "non-utf8-accepted",
    "cmd-response-unchecked",
    "trace",
    "hang",
    "harness",
];

#[derive(Clone, Debug)]
pub struct Finding {
    /// Short, stable, for grouping and `--ignore`: `abi-size`, `rust-panic`, ...
    pub category: &'static str,
    pub detail: String,
}

/// The calls the oracle compares, in the order the guest made them.
pub fn observed(report: &Report) -> Vec<Want> {
    report
        .recording
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::SerialRecv {
                index, capacity, ..
            } => Some(Want::Recv {
                port: *index,
                capacity: *capacity,
            }),
            Call::Telemetry { id, value_len, .. } => Some(Want::Telemetry {
                id: *id,
                len: *value_len,
            }),
            Call::Parameter { id, value_len, .. } => Some(Want::Parameter {
                id: *id,
                len: *value_len,
            }),
            Call::Time { len } => Some(Want::Time { len: *len }),
            Call::Event { message, .. } => Some(Want::Event {
                text: message.clone(),
            }),
            Call::SerialSend { index, payload, .. } => Some(Want::Send {
                port: *index,
                payload: payload.clone(),
            }),
            Call::Command {
                opcode, payload, ..
            } => Some(Want::Command {
                opcode: *opcode,
                payload: payload.clone(),
            }),
            // How the run ended is the outcome's to say.
            Call::Exit { .. } | Call::Panic { .. } => None,
            other => Some(Want::Other(format!("{other:?}"))),
        })
        .collect()
}

/// The first way the run differs from its case that `ignore` does not name.
///
/// An ignored difference is looked past rather than ending the comparison, so a category
/// already understood cannot hide whatever else the same run gets wrong.
pub fn check(case: &Case, report: &Report, ignore: &BTreeSet<String>) -> Option<Finding> {
    let got = observed(report);
    differences(case, &got, &report.outcome, report.guest_stack)
        .into_iter()
        .find(|found| !ignore.contains(found.category))
}

/// Every way the run differs from its case, most specific first.
///
/// A difference in the calls both made comes first: it happened first, and anything after
/// it — a later call, or how the run ended — may only be its effect. That is why
/// [`check`] reports one difference and not all of them.
///
/// `got` is the calls the guest made, `outcome` how its run ended and `stack` what it used
/// of its stack.
fn differences(
    case: &Case,
    got: &[Want],
    outcome: &Outcome,
    stack: Option<GuestStack>,
) -> Vec<Finding> {
    let stack = stack.filter(|stack| stack.used >= stack.reserved);
    let mut found: Vec<Finding> = case
        .want
        .iter()
        .zip(got)
        .filter(|(want, got)| !same(want, got))
        .map(|(want, got)| mismatch(case, want, got))
        .collect();

    if !ends_as(&case.end, outcome) {
        // A run that ended wrongly made too few calls or too many; that is the same news.
        found.push(wrong_end(case, got, outcome, stack.is_some()));
    } else if got.len() != case.want.len() {
        let detail = match (case.want.get(got.len()), got.get(case.want.len())) {
            (Some(missing), _) => format!("{}: never made {missing:?}", case.label),
            (_, Some(extra)) => format!("{}: also made {extra:?}", case.label),
            _ => unreachable!("the lengths differ"),
        };
        found.push(Finding {
            category: "trace",
            detail,
        });
    }
    if let Some(stack) = stack {
        // Already said, and more precisely, if it is what ended the run.
        if !found.iter().any(|f| f.category == "stack-overflow") {
            found.push(Finding {
                category: "stack",
                detail: format!(
                    "{}: used all {} bytes of the guest stack",
                    case.label, stack.reserved
                ),
            });
        }
    }
    found
}

fn same(want: &Want, got: &Want) -> bool {
    match (want, got) {
        (Want::Event { text: want }, Want::Event { text: got }) => event_text_ok(want, got),
        (want, got) => want == got,
    }
}

/// The guest's event must be the whole text, or — when the text is longer than the message
/// buffer — a cut of it, with or without a marker saying so.
fn event_text_ok(want: &str, got: &str) -> bool {
    if got == want {
        return true;
    }
    if want.len() <= MESSAGE_BUFFER {
        return false;
    }
    let kept = got
        .strip_suffix("...")
        .or_else(|| got.strip_suffix('…'))
        .unwrap_or(got);
    kept.len() >= MESSAGE_BUFFER / 2 && want.starts_with(kept)
}

fn mismatch(case: &Case, want: &Want, got: &Want) -> Finding {
    let category = match (want, got) {
        (Want::Recv { port: a, .. }, Want::Recv { port: b, .. }) if a == b => "abi-size",
        (Want::Telemetry { id: a, .. }, Want::Telemetry { id: b, .. }) if a == b => "abi-size",
        (Want::Parameter { id: a, .. }, Want::Parameter { id: b, .. }) if a == b => "abi-size",
        (Want::Time { .. }, Want::Time { .. }) => "abi-size",
        (Want::Event { .. }, Want::Event { .. }) => "event-text",
        (Want::Send { port: a, .. }, Want::Send { port: b, .. }) if a == b => "echo",
        (Want::Command { .. }, Want::Command { .. }) => "command-encoding",
        _ => "trace",
    };
    Finding {
        category,
        detail: format!("{}:\n    want {want:?}\n    got  {got:?}", case.label),
    }
}

fn ends_as(end: &End, outcome: &Outcome) -> bool {
    match (end, outcome) {
        (End::Nominal, Outcome::Returned | Outcome::Exited(0)) => true,
        (End::Panic(want), Outcome::Panicked(got)) => want == got,
        // The host's own refusal, not the guest faulting.
        (End::HostTrap, Outcome::Trapped(why)) => why == HOST_TRAP,
        (End::NonUtf8 | End::BadResponse, Outcome::Panicked(got)) => *got == code::INVALID_STATUS,
        _ => false,
    }
}

fn wrong_end(case: &Case, got: &[Want], outcome: &Outcome, stack_full: bool) -> Finding {
    let category = end_category(&case.end, outcome, stack_full);
    let mut detail = format!("{}: want {:?}, got {outcome:?}", case.label, case.end);
    if category == "rust-panic" {
        // The usual suspect: a formatted message that did not fit. If so, it is the event
        // the guest was to emit next, which is the first wanted call it never made.
        if let Some(Want::Event { text }) = case.want.get(got.len()) {
            detail.push_str(&format!(
                " (the event it did not emit is {} bytes)",
                text.len()
            ));
        }
    }
    Finding { category, detail }
}

/// The category of a run that ended as `outcome` when its case wanted `end`.
fn end_category(end: &End, outcome: &Outcome, stack_full: bool) -> &'static str {
    match (end, outcome) {
        (_, Outcome::Trapped(why)) if why == "MemoryOutOfBounds" && stack_full => "stack-overflow",
        // A crash is a crash whatever the case wanted, so these come before the contract
        // questions below: ignoring one of those must not hide a trap or a `panic(0)`.
        (_, Outcome::Panicked(code::RUST_PANIC)) => "rust-panic",
        (_, Outcome::Trapped(_)) => "trap",
        (_, Outcome::Panicked(_)) => "panic-code",
        (_, Outcome::Suspended | Outcome::OutOfInstructions) => "hang",
        // Contract questions, grouped so one decision covers them all: the guest took the
        // value and carried on.
        (End::NonUtf8, Outcome::Returned | Outcome::Exited(_)) => "non-utf8-accepted",
        (End::BadResponse, Outcome::Returned | Outcome::Exited(_)) => "cmd-response-unchecked",
        (_, Outcome::Returned | Outcome::Exited(_)) => "missed-panic",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::{Family, Inputs};

    fn trapped(why: &str) -> Outcome {
        Outcome::Trapped(why.to_string())
    }

    fn case(want: Vec<Want>, end: End) -> Case {
        Case {
            family: Family::Serial,
            index: 0,
            label: "serial U8".to_string(),
            inputs: Inputs::default(),
            want,
            end,
        }
    }

    fn event(text: &str) -> Want {
        Want::Event {
            text: text.to_string(),
        }
    }

    fn categories(found: &[Finding]) -> Vec<&'static str> {
        found.iter().map(|f| f.category).collect()
    }

    const FULL: Option<GuestStack> = Some(GuestStack {
        reserved: 512,
        used: 512,
    });

    /// What `--ignore` relies on: a run's later differences are still there to report
    /// when its first is one the user has set aside.
    #[test]
    fn every_difference_is_listed_in_order() {
        let recv = |capacity| Want::Recv { port: 0, capacity };
        let case = case(vec![recv(2), event("7"), event("7")], End::Nominal);
        let found = differences(
            &case,
            &[recv(4), event("8")],
            &Outcome::Panicked(code::RUST_PANIC),
            None,
        );
        assert_eq!(categories(&found), ["abi-size", "event-text", "rust-panic"]);
    }

    /// A run that ended wrongly is not also reported for the calls it then lacks, but one
    /// that ended rightly is.
    #[test]
    fn missing_calls_are_news_only_if_the_end_was_right() {
        let case = case(vec![event("7")], End::Nominal);
        let crashed = differences(&case, &[], &trapped("Unreachable"), None);
        assert_eq!(categories(&crashed), ["trap"]);
        let quiet = differences(&case, &[], &Outcome::Returned, None);
        assert_eq!(categories(&quiet), ["trace"]);
    }

    /// The hint is about the event the guest was formatting, not the first in the case.
    #[test]
    fn a_rust_panic_names_the_event_not_emitted() {
        let long = "x".repeat(155);
        let case = case(vec![event("3.5e-139"), event(&long)], End::Nominal);
        let found = differences(
            &case,
            &[event("3.5e-139")],
            &Outcome::Panicked(code::RUST_PANIC),
            None,
        );
        assert_eq!(categories(&found), ["rust-panic"]);
        assert!(
            found[0]
                .detail
                .ends_with("(the event it did not emit is 155 bytes)"),
            "{}",
            found[0].detail
        );
    }

    /// `--ignore` refuses a name not in `CATEGORIES`, so every category must be there.
    #[test]
    fn every_category_can_be_ignored() {
        let ends = [
            End::Nominal,
            End::Panic(code::TRUNCATED),
            End::HostTrap,
            End::NonUtf8,
            End::BadResponse,
        ];
        let outcomes = [
            Outcome::Returned,
            Outcome::Exited(1),
            Outcome::Panicked(code::RUST_PANIC),
            Outcome::Panicked(code::INVALID_ENUM),
            trapped("MemoryOutOfBounds"),
            trapped("Host"),
            Outcome::Suspended,
            Outcome::OutOfInstructions,
        ];
        for end in &ends {
            for outcome in &outcomes {
                for stack_full in [false, true] {
                    let category = end_category(end, outcome, stack_full);
                    assert!(CATEGORIES.contains(&category), "{category}");
                }
            }
        }

        let calls = [
            Want::Recv {
                port: 0,
                capacity: 1,
            },
            Want::Telemetry { id: 1, len: 1 },
            Want::Parameter { id: 1, len: 1 },
            Want::Time { len: 11 },
            event("7"),
            Want::Send {
                port: 0,
                payload: vec![7],
            },
            Want::Command {
                opcode: 1,
                payload: Vec::new(),
            },
            Want::Other("sleep".to_string()),
        ];
        let case = case(Vec::new(), End::Nominal);
        for want in &calls {
            for got in &calls {
                let category = mismatch(&case, want, got).category;
                assert!(CATEGORIES.contains(&category), "{category}");
            }
        }
        // The two no function above returns: a full stack that did not end the run, and
        // the interpreter failing.
        assert!(CATEGORIES.contains(&"stack") && CATEGORIES.contains(&"harness"));
    }

    /// A full stack is a finding of its own unless it is already the stack overflow.
    #[test]
    fn a_full_stack_is_reported_once() {
        let case = case(Vec::new(), End::Nominal);
        let passed = differences(&case, &[], &Outcome::Returned, FULL);
        assert_eq!(categories(&passed), ["stack"]);
        let overflowed = differences(&case, &[], &trapped("MemoryOutOfBounds"), FULL);
        assert_eq!(categories(&overflowed), ["stack-overflow"]);
        let panicked = differences(&case, &[], &Outcome::Panicked(code::RUST_PANIC), FULL);
        assert_eq!(categories(&panicked), ["rust-panic", "stack"]);
    }

    /// Only a guest that accepted the value and carried on is a contract question.
    #[test]
    fn a_crash_is_never_a_contract_question() {
        for end in [End::NonUtf8, End::BadResponse] {
            for (outcome, category) in [
                (trapped("MemoryOutOfBounds"), "trap"),
                (trapped("Unreachable"), "trap"),
                (Outcome::Panicked(code::RUST_PANIC), "rust-panic"),
                (Outcome::Panicked(code::TLM_INVALID), "panic-code"),
                (Outcome::OutOfInstructions, "hang"),
                (Outcome::Suspended, "hang"),
            ] {
                assert_eq!(
                    end_category(&end, &outcome, false),
                    category,
                    "{end:?}, {outcome:?}"
                );
            }
        }
    }

    #[test]
    fn accepting_a_bad_value_is_a_contract_question() {
        for outcome in [Outcome::Returned, Outcome::Exited(0)] {
            assert_eq!(
                end_category(&End::NonUtf8, &outcome, false),
                "non-utf8-accepted"
            );
            assert_eq!(
                end_category(&End::BadResponse, &outcome, false),
                "cmd-response-unchecked"
            );
            assert_eq!(
                end_category(&End::Panic(code::PRM_INVALID), &outcome, false),
                "missed-panic"
            );
        }
    }

    /// A full stack explains a memory trap, and nothing else.
    #[test]
    fn a_memory_trap_with_a_full_stack_is_a_stack_overflow() {
        let memory = trapped("MemoryOutOfBounds");
        for end in [End::Nominal, End::NonUtf8, End::BadResponse] {
            assert_eq!(end_category(&end, &memory, true), "stack-overflow");
        }
        assert_eq!(end_category(&End::Nominal, &memory, false), "trap");
        assert_eq!(
            end_category(&End::Nominal, &trapped("Unreachable"), true),
            "trap"
        );
        assert_eq!(
            end_category(&End::Nominal, &Outcome::Panicked(code::RUST_PANIC), true),
            "rust-panic"
        );
    }
}
