//! The canonical `fprime_v1` host interface.
//!
//! The contract between `fprime_core`'s guest-side `extern` block and
//! `Svc::WasmSequencer::hostFprimeV1`.

/// Host module name. `WasmSequencer` registers exactly one, so an import from any
/// other module cannot resolve on board.
pub const MODULE: &str = "fprime_v1";

/// What the sequencer invokes. `#[fprime_main]` exports the entry point under this
/// name and `WasmSequencerController` looks it up by it.
pub const ENTRY_POINT: &str = "main";

/// One host function's name and signature.
pub struct Function {
    pub name: &'static str,
    pub params: &'static str,
    pub returns: &'static str,
}

/// Every function `WasmSequencer` registers
#[rustfmt::skip]
pub const FUNCTIONS: &[Function] = &[
    Function { name: "exit", params: "i", returns: "" },
    Function { name: "panic", params: "i", returns: "" },
    Function { name: "args", params: "ii", returns: "i" },
    Function { name: "time", params: "ii", returns: "" },
    Function { name: "tlm", params: "Iiiii", returns: "i" },
    Function { name: "prm", params: "Iii", returns: "i" },
    Function { name: "cmd", params: "ii", returns: "i" },
    Function { name: "event", params: "iii", returns: "" },
    Function { name: "rsleep", params: "I", returns: "" },
    Function { name: "asleep", params: "I", returns: "" },
    Function { name: "serial_send", params: "iii", returns: "" },
    Function { name: "serial_recv", params: "iiiii", returns: "i" },
    Function { name: "poly_read", params: "Iiiii", returns: "i" },
    Function { name: "poly_write", params: "Iiiiii", returns: "" },
];

pub fn function(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

/// `Fw::CmdResponse::OK`. `FailMode::Verified` panics the guest on anything else, so
/// a nominal dry run has to return this.
pub const CMD_RESPONSE_OK: i32 = 0;

/// `Fw::TlmValid::VALID` — zero, where `ParamValid`'s valid is one. `fprime_core::tlm`
/// panics on any non-zero status.
pub const TLM_VALID: i32 = 0;

/// `Fw::ParamValid::VALID`. `fprime_core::prm` accepts this and `DEFAULT` (3), and
/// panics on `UNINIT` (0) and `INVALID` (2).
pub const PARAM_VALID: i32 = 1;

/// `FprimeQueueStatus::OK`.
pub const QUEUE_OK: i32 = 0;

/// `FprimeQueueStatus::EMPTY`: what a non-blocking `serial_recv` gets from an empty
/// queue. `fprime_core::Queue::recv` maps it to `None`.
pub const QUEUE_EMPTY: i32 = 1;

/// `FprimeBlockingType::BLOCKING`, the `block_type` argument to `serial_recv`.
pub const BLOCKING: i32 = 0;

/// `PolyDbMeasurementStatus::OK`, which `poly_read` returns for a good measurement and
/// `poly_write` stores. `fprime_core::poly` panics on either other status.
pub const POLY_OK: i32 = 0;

/// `PolyDbMeasurementStatus::FAILURE`.
pub const POLY_FAILURE: i32 = 1;

/// `PolyDbMeasurementStatus::STALE`: what `PolyDb` reports for an entry until it is first
/// written.
pub const POLY_STALE: i32 = 2;

/// `FPRIME_POLY_VALUE_MAX_SIZE`, `Fw::PolyType::SERIALIZED_SIZE`: an `I32` type tag and up to
/// eight value bytes. `poly_read` traps on a smaller buffer, `poly_write` on a larger value.
pub const POLY_VALUE_MAX_SIZE: u32 = 12;

/// Width of the big-endian `FprimePolyType` tag leading a serialized PolyDb value.
pub const POLY_TAG_BYTES: usize = 4;

/// `FprimePolyType`, the tag leading a serialized PolyDb value, and how many value bytes
/// follow it. These assume `FW_HAS_16_BIT`, `FW_HAS_32_BIT` and `FW_HAS_64_BIT`, as in the
/// default configuration.
pub const POLY_TYPES: &[(i32, &str, usize)] = &[
    (0, "NONE", 0),
    (1, "U8", 1),
    (2, "I8", 1),
    (3, "U16", 2),
    (4, "I16", 2),
    (5, "U32", 4),
    (6, "I32", 4),
    (7, "U64", 8),
    (8, "I64", 8),
    (9, "F32", 4),
    (10, "F64", 8),
    (11, "BOOL", 1),
    // A host pointer: never passed to or accepted from a guest.
    (12, "PTR", 8),
];

/// `FPRIME_POLY_TYPE_NONE`: an entry that has never been written.
pub const POLY_TYPE_NONE: i32 = 0;

/// `FPRIME_POLY_TYPE_PTR`: a host pointer, which the sequencer refuses in both directions.
pub const POLY_TYPE_PTR: i32 = 12;

/// The name and value width of a `FprimePolyType` tag, or `None` for one outside the enum.
pub fn poly_type(tag: i32) -> Option<(&'static str, usize)> {
    POLY_TYPES
        .iter()
        .find(|(t, _, _)| *t == tag)
        .map(|(_, name, size)| (*name, *size))
}

/// `Svc.PolyDbCfg.PolyDbEntry`, whose constants are the only ids `poly_read` and `poly_write`
/// accept.
pub const POLYDB_ENTRY: &str = "Svc.PolyDbCfg.PolyDbEntry";

/// `Svc.MeasurementStatus` is a `U8` with these three values; `poly_write` traps on any other.
pub fn is_measurement_status(status: i32) -> bool {
    matches!(status, POLY_OK | POLY_FAILURE | POLY_STALE)
}

/// Width of the `FwOpcodeType` prefix on an encoded command, big-endian as F Prime
/// serialises everything.
pub const OPCODE_BYTES: usize = 4;

/// Effective cap on a guest event message. Two limits apply on board and the smaller
/// binds: `wasmEvent` clamps to `FW_LOG_STRING_MAX_SIZE` (200), then the event's own
/// `string size Wasm.GUEST_EVENT_MESSAGE_SIZE` (128) truncates again. Either way the
/// guest is not told.
pub const EVENT_MESSAGE_MAX: usize = 128;

/// `Fw::Time::SERIALIZED_SIZE`: `FwTimeBaseStoreType` (U16) + `FwTimeContextStoreType`
/// (U8) + seconds + useconds. `time` and `tlm` trap on any other length, not just a
/// shorter one.
pub const TIME_SERIALIZED_SIZE: u32 = 2 + 1 + 4 + 4;

/// Largest payload `cmd` accepts: `FW_COM_BUFFER_MAX_SIZE` (512) less the
/// `FwPacketDescriptorType` (U32) prefix.
pub const CMD_MAX_PAYLOAD: u32 = 512 - 4;

/// `FwChanIdType` and `FwPrmIdType` are both `FwIdType` = U32. An id outside this
/// range would alias a valid one if truncated, so the sequencer traps.
pub const MAX_ID: i64 = u32::MAX as i64;

/// `Wasm.MAX_SERIAL_IN_PORTS` / `MAX_SERIAL_OUT_PORTS`. An index outside it traps.
pub const MAX_SERIAL_PORTS: i32 = 5;

/// `WasmSequencerConfig::MAX_BACKPATCH_ITERATIONS`. Bounds control-flow backpatch
/// resolution; a module past it fails to load with `ERR_POSSIBLE_BACKPATCH_CYCLE`.
pub const MAX_BACKPATCH_ITERATIONS: u32 = 32768;

/// How `WasmSequencer` treats a severity the guest asked `event` for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Dispatched as an event at this severity.
    Allowed(&'static str),
    /// Recognised, but not for a guest: `FATAL` would let untrusted code reach the
    /// `FatalHandler`, and `COMMAND` belongs to the command dispatcher.
    Forbidden(&'static str),
    /// Not a `Fw::LogSeverity` value at all.
    Unknown,
}

impl Severity {
    /// True when the sequencer would emit `HostFunctionInvalidSeverity` instead of the
    /// event asked for. The guest is not trapped, so this is silent from inside the
    /// sequence.
    pub fn is_rejected(self) -> bool {
        !matches!(self, Severity::Allowed(_))
    }

    pub fn name(self) -> &'static str {
        match self {
            Severity::Allowed(name) | Severity::Forbidden(name) => name,
            Severity::Unknown => "?",
        }
    }
}

/// Classify a raw `severity`. `Fw::LogSeverity` is one-based, `FATAL = 1` through
/// `DIAGNOSTIC = 7`; zero is not a value.
pub fn severity(raw: i32) -> Severity {
    match raw {
        1 => Severity::Forbidden("FATAL"),
        2 => Severity::Allowed("WARNING_HI"),
        3 => Severity::Allowed("WARNING_LO"),
        4 => Severity::Forbidden("COMMAND"),
        5 => Severity::Allowed("ACTIVITY_HI"),
        6 => Severity::Allowed("ACTIVITY_LO"),
        7 => Severity::Allowed("DIAGNOSTIC"),
        _ => Severity::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_function_has_a_well_formed_signature() {
        for f in FUNCTIONS {
            for c in f.params.chars().chain(f.returns.chars()) {
                assert!(
                    matches!(c, 'i' | 'I' | 'f' | 'd'),
                    "{}: {c:?} is not a spacewasm value type",
                    f.name
                );
            }
            assert!(
                f.returns.len() <= 1,
                "{}: spacewasm host functions return at most one value",
                f.name
            );
        }
    }

    #[test]
    fn function_names_are_unique() {
        let mut names: Vec<_> = FUNCTIONS.iter().map(|f| f.name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "duplicate host function name");
    }

    #[test]
    fn looks_up_functions_by_name() {
        assert_eq!(function("tlm").expect("tlm is registered").params, "Iiiii");
        assert!(function("no_such_host_function").is_none());
    }

    /// `WasmSequencerHost.cpp` registers these two as `"Iiiii" -> "i"` and `"Iiiiii" -> ""`.
    #[test]
    fn polydb_functions_have_the_hosts_signatures() {
        let read = function("poly_read").expect("poly_read is registered");
        assert_eq!((read.params, read.returns), ("Iiiii", "i"));
        let write = function("poly_write").expect("poly_write is registered");
        assert_eq!((write.params, write.returns), ("Iiiiii", ""));
    }

    /// The largest value, tag included, is what both buffers are sized against.
    #[test]
    fn the_widest_poly_value_fills_the_buffer() {
        let widest = POLY_TYPES
            .iter()
            .filter(|(tag, _, _)| *tag != POLY_TYPE_PTR)
            .map(|(_, _, size)| POLY_TAG_BYTES + size)
            .max();
        assert_eq!(widest, Some(POLY_VALUE_MAX_SIZE as usize));
        assert_eq!(poly_type(11), Some(("BOOL", 1)));
        assert_eq!(poly_type(13), None);
        assert_eq!(poly_type(-1), None);
    }

    #[test]
    fn only_three_measurement_statuses_are_valid() {
        for status in [POLY_OK, POLY_FAILURE, POLY_STALE] {
            assert!(is_measurement_status(status), "{status}");
        }
        // 256 would alias OK if narrowed to the U8 serial type.
        for status in [-1, 3, 256] {
            assert!(!is_measurement_status(status), "{status}");
        }
    }

    /// One-based, and the guest's `EventSeverity` matches. Off by one here mislabels
    /// every event.
    #[test]
    fn classifies_severities_one_based() {
        assert_eq!(severity(2), Severity::Allowed("WARNING_HI"));
        assert_eq!(severity(5), Severity::Allowed("ACTIVITY_HI"));
        assert_eq!(severity(7), Severity::Allowed("DIAGNOSTIC"));
    }

    /// These get `HostFunctionInvalidSeverity` on board, not the event the guest
    /// wrote, so they must not read as allowed.
    #[test]
    fn rejects_forbidden_and_out_of_range_severities() {
        assert_eq!(severity(1), Severity::Forbidden("FATAL"));
        assert_eq!(severity(4), Severity::Forbidden("COMMAND"));
        assert_eq!(severity(0), Severity::Unknown);
        assert_eq!(severity(8), Severity::Unknown);
        assert_eq!(severity(-1), Severity::Unknown);

        for raw in [1, 4, 0, 8, -1] {
            assert!(severity(raw).is_rejected(), "severity({raw})");
        }
        for raw in [2, 3, 5, 6, 7] {
            assert!(!severity(raw).is_rejected(), "severity({raw})");
        }
    }

    /// Every severity `fprime_core::EventSeverity` can produce must be one the
    /// sequencer dispatches, or the guest API offers a level that silently fails.
    #[test]
    fn every_guest_severity_is_allowed() {
        // fprime_core::EventSeverity: WarningHi, WarningLow, ActivityHigh,
        // ActivityLo, Diagnostic.
        for raw in [2, 3, 5, 6, 7] {
            assert!(
                matches!(severity(raw), Severity::Allowed(_)),
                "fprime_core can emit severity {raw}, but the sequencer rejects it"
            );
        }
    }
}
