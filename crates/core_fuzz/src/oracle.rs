//! Whether a run did what its case says it must.
//!
//! The checks need no knowledge of any particular bug: the guest must offer buffers of the
//! model's wire size, emit the model's `Debug` text, echo the model's bytes, and end as the
//! model says. A trap or an unexplained `panic(0)` is always a finding.

use crate::case::{Case, End, Want};
use crate::model::code;
use fprime_test::interpreter::{Call, Outcome, Report};

/// How `Outcome::Trapped` names a trap the host raised on purpose.
const HOST_TRAP: &str = "Host";

/// The longest event text `messagef!` holds before it must cut or fail.
const MESSAGE_BUFFER: usize = 120;

#[derive(Clone, Debug)]
pub struct Finding {
    /// Short, stable, for grouping and `--ignore`: `abi-size`, `rust-panic`, ...
    pub category: &'static str,
    pub detail: String,
}

fn finding(category: &'static str, detail: String) -> Option<Finding> {
    Some(Finding { category, detail })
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

pub fn check(case: &Case, report: &Report) -> Option<Finding> {
    let got = observed(report);
    let outcome = &report.outcome;
    let ended_right = ends_as(&case.end, outcome);

    // A difference in the calls both made is the most specific thing to report: it happened
    // first, and anything after it — including how the run ended — may only be its effect.
    for (want, got) in case.want.iter().zip(&got) {
        if !same(want, got) {
            return mismatch(case, want, got);
        }
    }

    if !ended_right {
        return wrong_end(case, report);
    }
    if got.len() != case.want.len() {
        let detail = match (case.want.get(got.len()), got.get(case.want.len())) {
            (Some(missing), _) => format!("{}: never made {missing:?}", case.label),
            (_, Some(extra)) => format!("{}: also made {extra:?}", case.label),
            _ => unreachable!("the lengths differ"),
        };
        return finding("trace", detail);
    }
    if let Some(stack) = &report.guest_stack {
        if stack.used >= stack.reserved {
            return finding(
                "stack",
                format!(
                    "{}: used all {} bytes of the guest stack",
                    case.label, stack.reserved
                ),
            );
        }
    }
    None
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

fn mismatch(case: &Case, want: &Want, got: &Want) -> Option<Finding> {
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
    finding(
        category,
        format!("{}:\n    want {want:?}\n    got  {got:?}", case.label),
    )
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

fn wrong_end(case: &Case, report: &Report) -> Option<Finding> {
    let outcome = &report.outcome;
    let stack_full = report
        .guest_stack
        .as_ref()
        .is_some_and(|s| s.used >= s.reserved);
    let category = match (&case.end, outcome) {
        (_, Outcome::Trapped(why)) if why == "MemoryOutOfBounds" && stack_full => "stack-overflow",
        // Contract questions, grouped so one decision covers them all.
        (End::NonUtf8, _) => "non-utf8-accepted",
        (End::BadResponse, _) => "cmd-response-unchecked",
        (_, Outcome::Panicked(code::RUST_PANIC)) => "rust-panic",
        (_, Outcome::Trapped(_)) => "trap",
        (_, Outcome::Panicked(_)) => "panic-code",
        (_, Outcome::Suspended | Outcome::OutOfInstructions) => "hang",
        (_, Outcome::Returned | Outcome::Exited(_)) => "missed-panic",
    };
    let mut detail = format!("{}: want {:?}, got {outcome:?}", case.label, case.end);
    if category == "rust-panic" {
        // The usual suspect: a formatted message that did not fit.
        if let Some(Want::Event { text }) =
            case.want.iter().find(|w| matches!(w, Want::Event { .. }))
        {
            detail.push_str(&format!(" (its event text is {} bytes)", text.len()));
        }
    }
    finding(category, detail)
}
