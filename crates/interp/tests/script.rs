//! Scripted runs: the host a sequence test installs.
//!
//! Every test goes through [`fprime_test::interpreter`], which holds the lock that keeps two
//! modules out of `spacewasm`'s single-threaded allocator at once — so libtest's threads
//! queue here rather than running concurrently.

mod fixture;

use fprime_test::interpreter;
use fprime_test::interpreter::{Call, Kind, Limits, Outcome, Report, Script};
use std::cell::RefCell;
use std::rc::Rc;

/// Records what it's asked and answers from a fixed plan.
#[derive(Default)]
struct Scripted {
    /// Response to give each command, in order; `None` falls through to the nominal OK.
    responses: Vec<Option<i32>>,
    commands: usize,
    /// Values to serve for successive reads of any channel, last repeating.
    telemetry: Vec<Vec<u8>>,
    reads: usize,
    clock_us: Option<u64>,
    /// The status every telemetry read returns, and every parameter read.
    telemetry_status: Option<i32>,
    parameter_status: Option<i32>,
    /// The serialized time every clock read returns.
    time: Option<Vec<u8>>,
}

impl Script for Scripted {
    fn command(&mut self, _opcode: u32, _payload: &[u8]) -> Option<i32> {
        let response = self.responses.get(self.commands).copied().flatten();
        self.commands += 1;
        response
    }

    fn telemetry(&mut self, _id: i64) -> Option<Vec<u8>> {
        if self.telemetry.is_empty() {
            return None;
        }
        let index = self.reads.min(self.telemetry.len() - 1);
        self.reads += 1;
        Some(self.telemetry[index].clone())
    }

    fn telemetry_status(&mut self, _id: i64) -> Option<i32> {
        self.telemetry_status
    }

    fn parameter_status(&mut self, _id: i64) -> Option<i32> {
        self.parameter_status
    }

    fn now_us(&mut self) -> Option<u64> {
        self.clock_us
    }

    fn time_bytes(&mut self) -> Option<Vec<u8>> {
        self.time.clone()
    }
}

/// Runs a fixture with a script installed; returns the report and the script.
fn run_scripted(sequence: &str, script: Scripted) -> (Report, Rc<RefCell<Scripted>>) {
    let script = Rc::new(RefCell::new(script));
    let report = interpreter::run(
        fixture::module(sequence),
        &Limits::default(),
        Some(script.clone()),
    )
    .unwrap_or_else(|err| panic!("`{sequence}` should have run: {err:#}"));
    (report, script)
}

#[test]
fn script_refuses_command() {
    let (report, script) = run_scripted(
        "dispatch",
        Scripted {
            // 4 is Fw::CmdResponse::EXECUTION_ERROR.
            responses: vec![Some(4)],
            ..Scripted::default()
        },
    );

    let recorded: Vec<i32> = report
        .recording
        .calls
        .iter()
        .filter_map(|call| match call {
            Call::Command { response, .. } => Some(*response),
            _ => None,
        })
        .collect();
    assert_eq!(recorded, vec![4], "the scripted response must be recorded");
    assert_eq!(script.borrow().commands, 1, "the script must be consulted");
}

/// A script is the only source of a telemetry value.
#[test]
fn script_answers_telemetry() {
    // `EventsDropped` is `FwSizeType`, so eight big-endian bytes.
    let (report, script) = run_scripted(
        "reader",
        Scripted {
            telemetry: vec![vec![0, 0, 0, 0, 0, 0, 0, 7]],
            ..Scripted::default()
        },
    );

    assert!(report.outcome.is_nominal(), "{:?}", report.outcome);
    assert_eq!(script.borrow().reads, 1, "the script must be asked");
    // A supplied value means no zero-fill note.
    assert_eq!(report.recording.issues_of(Kind::Info).count(), 0);
}

/// A script may supply a clock; otherwise `time` reads zero.
#[test]
fn script_gives_guest_clock() {
    let (report, _) = run_scripted(
        "nominal",
        Scripted {
            clock_us: Some(3_500_000),
            ..Scripted::default()
        },
    );
    assert!(report.outcome.is_nominal(), "{:?}", report.outcome);
}

/// A script may fail a telemetry read: the guest gets the status, and so does the recording.
#[test]
fn script_sets_telemetry_status() {
    // 1 is Fw::TlmValid::INVALID.
    let (report, _) = run_scripted(
        "reader",
        Scripted {
            telemetry_status: Some(1),
            ..Scripted::default()
        },
    );

    assert_eq!(
        report.outcome,
        Outcome::Panicked(interp::PanicCode::TlmInvalid as i32)
    );
    assert!(
        matches!(
            report.recording.calls.first(),
            Some(Call::Telemetry { status: 1, .. })
        ),
        "{:?}",
        report.recording.calls
    );
}

/// The same for a parameter, whose statuses are not telemetry's: 1 is valid, 0 is not.
#[test]
fn script_sets_parameter_status() {
    let (valid, _) = run_scripted("parameter", Scripted::default());
    assert!(valid.outcome.is_nominal(), "{:?}", valid.outcome);
    assert!(
        matches!(
            valid.recording.calls.first(),
            Some(Call::Parameter { status: 1, .. })
        ),
        "{:?}",
        valid.recording.calls
    );

    // 0 is Fw::ParamValid::UNINIT.
    let (uninit, _) = run_scripted(
        "parameter",
        Scripted {
            parameter_status: Some(0),
            ..Scripted::default()
        },
    );
    assert_eq!(
        uninit.outcome,
        Outcome::Panicked(interp::PanicCode::PrmUninit as i32)
    );
    assert!(
        matches!(
            uninit.recording.calls.first(),
            Some(Call::Parameter { status: 0, .. })
        ),
        "{:?}",
        uninit.recording.calls
    );
}

/// What the `clock` fixture sent back: the time it read, as it serializes.
fn time_read(report: &Report) -> Vec<u8> {
    report
        .recording
        .calls
        .iter()
        .find_map(|call| match call {
            Call::SerialSend { payload, .. } => Some(payload.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no time was sent back: {:?}", report.recording.calls))
}

/// A script may give the time as bytes, base and context included, and they win over
/// `now_us`. A short value is zero-padded, as a telemetry value is.
#[test]
fn script_gives_raw_time() {
    // TB_WORKSTATION_TIME, context 7, 9 s, 5 us.
    let time = vec![0, 2, 7, 0, 0, 0, 9, 0, 0, 0, 5];
    let (report, _) = run_scripted(
        "clock",
        Scripted {
            clock_us: Some(3_500_000),
            time: Some(time.clone()),
            ..Scripted::default()
        },
    );
    assert!(report.outcome.is_nominal(), "{:?}", report.outcome);
    assert_eq!(time_read(&report), time);

    let (padded, _) = run_scripted(
        "clock",
        Scripted {
            time: Some(vec![0, 3, 1]),
            ..Scripted::default()
        },
    );
    assert!(padded.outcome.is_nominal(), "{:?}", padded.outcome);
    assert_eq!(time_read(&padded), [0, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
}

/// A time longer than the guest's buffer traps, as it would on board, and the recording
/// says why: without the warning it would read as the sequence faulting.
#[test]
fn script_time_too_long_traps_with_a_warning() {
    let (report, _) = run_scripted(
        "clock",
        Scripted {
            time: Some(vec![0; 12]),
            ..Scripted::default()
        },
    );

    assert_eq!(report.outcome, Outcome::Trapped("Host".to_string()));
    assert_eq!(report.recording.calls, [Call::Time { len: 11 }]);
    let warnings: Vec<&str> = report
        .recording
        .issues_of(Kind::Warning)
        .map(|issue| issue.message.as_str())
        .collect();
    assert_eq!(
        warnings,
        ["the supplied time does not fit the 11-byte buffer the sequence provided"]
    );
}

/// A script that declines everything must behave exactly as no script at all.
#[test]
fn declining_script_matches_no_script() {
    let (scripted, _) = run_scripted("dispatch", Scripted::default());
    let plain = fixture::run("dispatch");

    assert_eq!(scripted.recording.calls, plain.recording.calls);
    assert_eq!(scripted.outcome, plain.outcome);
    assert_eq!(scripted.instructions, plain.instructions);
    assert!(
        matches!(
            plain.recording.calls.first(),
            Some(Call::Command { response: 0, .. })
        ),
        "{:?}",
        plain.recording.calls
    );
}

/// Invokes `poly_abuse` with `case` as its argument byte, against a PolyDb that knows the
/// dictionary's nine entries and holds nothing.
fn poly_abuse(case: u8) -> Report {
    struct Abuse(u8);

    impl Script for Abuse {
        fn args(&mut self) -> Option<Vec<u8>> {
            Some(vec![self.0])
        }

        fn is_poly_entry(&mut self, entry: i64) -> Option<bool> {
            Some((0..9).contains(&entry))
        }
    }

    interpreter::run(
        fixture::module("poly_abuse"),
        &Limits::default(),
        Some(Rc::new(RefCell::new(Abuse(case)))),
    )
    .unwrap_or_else(|err| panic!("`poly_abuse` should have run: {err:#}"))
}

/// Every argument `WasmSequencerHost.cpp` and `dispatchPolyWrite` refuse traps the guest, and
/// says why — without the warning it would read as the sequence faulting.
#[test]
fn polydb_arguments_the_sequencer_refuses_trap() {
    let cases = [
        (1, "time buffer"),
        (2, "at least 12"),
        (3, "not a Svc.PolyDbCfg.PolyDbEntry constant"),
        (4, "not a Svc.PolyDbCfg.PolyDbEntry constant"),
        (5, "time buffer"),
        (6, "largest serialized PolyDb value"),
        (7, "measurement status 3"),
        (8, "which needs 8"),
        (9, "1000000 microseconds"),
    ];
    for (case, why) in cases {
        let report = poly_abuse(case);
        assert_eq!(
            report.outcome,
            Outcome::Trapped("Host".to_string()),
            "case {case}"
        );
        let warnings: Vec<&str> = report
            .recording
            .issues_of(Kind::Warning)
            .map(|issue| issue.message.as_str())
            .collect();
        assert!(
            warnings.iter().any(|warning| warning.contains(why)),
            "case {case}: expected a warning containing {why:?}, got {warnings:?}"
        );
    }
}

/// A write is recorded as the guest passed it: the value cut to the bytes its tag sizes, the
/// status it chose, and the time.
#[test]
fn polydb_write_records_the_value_its_tag_sizes() {
    let report = poly_abuse(10);
    assert!(report.outcome.is_nominal(), "{:?}", report.outcome);
    let write = report
        .recording
        .calls
        .iter()
        .find(|call| matches!(call, Call::PolyWrite { .. }))
        .expect("a write was recorded");
    assert_eq!(
        write,
        &Call::PolyWrite {
            entry: 8,
            status: 2,
            time: vec![0; 11],
            value: vec![0, 0, 0, 5, 1, 2, 3, 4],
        }
    );
}
