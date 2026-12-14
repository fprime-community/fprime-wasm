//! The sequencer's own argument checks, each returning why it would trap.
//!
//! These are what `WasmSequencerHost.cpp` verifies before pausing the interpreter.
//! Without them `verify` passes a sequence that traps on board.

use crate::abi;

/// `time` and `tlm` require exactly `Fw::Time::SERIALIZED_SIZE`; too large traps as
/// readily as too small.
pub(super) fn bad_time_len(len: i32, function: &str) -> Option<String> {
    (len.unsigned_abs() != abi::TIME_SERIALIZED_SIZE).then(|| {
        format!(
            "{function} was given a {len}-byte time buffer; Fw::Time serialises to exactly {} \
             bytes and the sequencer traps on any other size",
            abi::TIME_SERIALIZED_SIZE
        )
    })
}

/// A channel or parameter id outside `FwIdType` would alias a valid one if
/// truncated, so the sequencer rejects it.
pub(super) fn bad_id(id: i64, what: &str) -> Option<String> {
    (!(0..=abi::MAX_ID).contains(&id)).then(|| {
        format!(
            "{what} id {id} does not fit FwIdType (0..={}); the sequencer traps the guest",
            abi::MAX_ID
        )
    })
}

/// A sleep whose seconds part would overflow the U32 fields of `Fw::Time`.
pub(super) fn sleep_too_long(us: u64, kind: &str) -> Option<String> {
    (us / 1_000_000 > u64::from(u32::MAX)).then(|| {
        format!("an {kind} sleep of {us} us exceeds what Fw::Time can hold; the sequencer traps the guest")
    })
}

/// A serial port index outside the configured range.
pub(super) fn bad_port(index: i32, ports: i32, function: &str) -> Option<String> {
    (index < 0 || index >= ports).then(|| {
        format!("{function} used port {index}, outside the {ports} configured; the sequencer traps the guest")
    })
}

/// A PolyDb entry id that is not a `PolyDbEntry` constant: cast directly it would alias a
/// different, valid entry, so the sequencer traps. `known` is the dictionary's answer, when
/// there is one; without it only `PolyDbEntry`'s `U32` range is checked.
pub(super) fn bad_poly_entry(entry: i64, known: Option<bool>, function: &str) -> Option<String> {
    let valid = known.unwrap_or_else(|| (0..=abi::MAX_ID).contains(&entry));
    (!valid).then(|| {
        format!(
            "{function} named PolyDb entry {entry}, which is not a {} constant; the sequencer \
             traps the guest",
            abi::POLYDB_ENTRY
        )
    })
}

/// `poly_read` needs room for the widest value whatever the entry holds, so a buffer is
/// judged against `FPRIME_POLY_VALUE_MAX_SIZE` rather than against the type read.
pub(super) fn poly_read_too_small(len: i32) -> Option<String> {
    (len < 0 || len.unsigned_abs() < abi::POLY_VALUE_MAX_SIZE).then(|| {
        format!(
            "poly_read was given a {len}-byte value buffer; the sequencer needs at least {} so \
             any type fits, and traps on less",
            abi::POLY_VALUE_MAX_SIZE
        )
    })
}

/// `poly_write` copies the value into a `Fw::PolyType`-sized host buffer.
pub(super) fn poly_write_too_large(len: i32) -> Option<String> {
    (len < 0 || len.unsigned_abs() > abi::POLY_VALUE_MAX_SIZE).then(|| {
        format!(
            "poly_write was given a {len}-byte value; the largest serialized PolyDb value is {} \
             bytes and the sequencer traps on more",
            abi::POLY_VALUE_MAX_SIZE
        )
    })
}

/// A status outside `Svc.MeasurementStatus`, range-checked before narrowing to its `U8`.
pub(super) fn bad_measurement_status(status: i32) -> Option<String> {
    (!abi::is_measurement_status(status)).then(|| {
        format!(
            "poly_write was given measurement status {status}; only 0 (OK), 1 (FAILURE) and 2 \
             (STALE) are valid and the sequencer traps on anything else"
        )
    })
}

/// The value bytes `poly_write` would deserialize into a `Fw::PolyType`: the tag and the
/// value it sizes, bytes past which are ignored. `Err` is why the sequencer would reject it:
/// a truncated value, an unknown tag, a value with no type, or a host pointer.
pub(super) fn poly_value(bytes: &[u8]) -> Result<&[u8], String> {
    let Some(tag) = bytes.get(..abi::POLY_TAG_BYTES) else {
        return Err(format!(
            "poly_write was given {} bytes, too few for the {}-byte type tag; the sequencer \
             fails the sequence",
            bytes.len(),
            abi::POLY_TAG_BYTES
        ));
    };
    let tag = i32::from_be_bytes(tag.try_into().expect("sliced to the tag's width"));
    let Some((name, size)) = abi::poly_type(tag) else {
        return Err(format!(
            "poly_write was given type tag {tag}, which is not an FprimePolyType; the sequencer \
             fails the sequence"
        ));
    };
    if tag == abi::POLY_TYPE_NONE || tag == abi::POLY_TYPE_PTR {
        return Err(format!(
            "poly_write was given a {name} value, which the sequencer refuses to store; it fails \
             the sequence"
        ));
    }
    bytes.get(..abi::POLY_TAG_BYTES + size).ok_or_else(|| {
        format!(
            "poly_write was given {} bytes for a {name}, which needs {}; the sequencer fails the \
             sequence",
            bytes.len(),
            abi::POLY_TAG_BYTES + size
        )
    })
}

/// A serialized `Fw::Time` whose microseconds are a whole second or more, which
/// `Fw::Time::deserializeFrom` rejects.
pub(super) fn bad_poly_time(time: &[u8]) -> Option<String> {
    // `timeBase: U16`, `timeContext: U8`, `seconds: U32`, then `useconds: U32`.
    let useconds = u32::from_be_bytes(time.get(7..11)?.try_into().ok()?);
    (useconds >= 1_000_000).then(|| {
        format!(
            "poly_write was given a time with {useconds} microseconds, which Fw::Time rejects; \
             the sequencer fails the sequence"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_buffer_must_be_exactly_the_serialised_size() {
        let exact = abi::TIME_SERIALIZED_SIZE as i32;
        assert!(bad_time_len(exact, "time").is_none());
        // Too large traps as readily as too small; that surprised me reading the C++.
        let over = bad_time_len(exact + 1, "time").expect("too large should be rejected");
        assert!(over.contains("exactly"), "{over}");
        assert!(bad_time_len(exact - 1, "time").is_some());
        assert!(bad_time_len(0, "time").is_some());
    }

    #[test]
    fn an_id_must_fit_fwidtype() {
        assert!(bad_id(0, "telemetry channel").is_none());
        assert!(bad_id(abi::MAX_ID, "telemetry channel").is_none());
        // Truncating either of these would alias a real channel.
        assert!(bad_id(-1, "telemetry channel").is_some());
        assert!(bad_id(abi::MAX_ID + 1, "telemetry channel").is_some());
    }

    #[test]
    fn a_sleep_must_fit_the_u32_seconds_field() {
        assert!(sleep_too_long(0, "relative").is_none());
        assert!(sleep_too_long(1_000_000, "relative").is_none());
        assert!(sleep_too_long(u64::from(u32::MAX) * 1_000_000, "relative").is_none());
        assert!(sleep_too_long(u64::MAX, "absolute").is_some());
        // The bound applies to `asleep` too, not just relative sleeps.
        let message = sleep_too_long(u64::MAX, "absolute").expect("rejected");
        assert!(message.contains("absolute"), "{message}");
    }

    #[test]
    fn a_poly_entry_must_be_a_dictionary_constant() {
        assert!(bad_poly_entry(3, Some(true), "poly_read").is_none());
        // The dictionary's answer wins over the range.
        assert!(bad_poly_entry(3, Some(false), "poly_read").is_some());
        // Without one, only the range is checked.
        assert!(bad_poly_entry(abi::MAX_ID, None, "poly_read").is_none());
        assert!(bad_poly_entry(-1, None, "poly_write").is_some());
        assert!(bad_poly_entry(abi::MAX_ID + 1, None, "poly_write").is_some());
    }

    #[test]
    fn poly_buffers_are_judged_against_the_widest_value() {
        assert!(poly_read_too_small(12).is_none());
        assert!(poly_read_too_small(64).is_none());
        // Enough for this entry's `u8` is not enough: the size must not depend on the type.
        assert!(poly_read_too_small(5).is_some());
        assert!(poly_read_too_small(-1).is_some());

        assert!(poly_write_too_large(5).is_none());
        assert!(poly_write_too_large(12).is_none());
        assert!(poly_write_too_large(13).is_some());
        assert!(poly_write_too_large(-1).is_some());
    }

    #[test]
    fn a_measurement_status_must_be_one_of_three() {
        assert!(bad_measurement_status(0).is_none());
        assert!(bad_measurement_status(2).is_none());
        // 256 narrowed to a U8 would alias OK.
        assert!(bad_measurement_status(256).is_some());
        assert!(bad_measurement_status(3).is_some());
    }

    #[test]
    fn a_poly_value_is_its_tag_and_the_bytes_it_sizes() {
        // U32 0x12345678, then a byte past the value that is ignored.
        let value = [0, 0, 0, 5, 0x12, 0x34, 0x56, 0x78, 0xAA];
        assert_eq!(poly_value(&value), Ok(&value[..8]));
        // One byte short of a U32.
        assert!(poly_value(&value[..7]).is_err());
        assert!(poly_value(&[0, 0, 0]).is_err());
        // No type, a host pointer, and a tag past the enum.
        assert!(poly_value(&[0, 0, 0, 0]).is_err());
        assert!(poly_value(&[0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
        assert!(poly_value(&[0, 0, 0, 13, 0]).is_err());
    }

    #[test]
    fn a_poly_time_must_have_fewer_than_a_million_microseconds() {
        let mut time = [0u8; 11];
        time[7..11].copy_from_slice(&999_999u32.to_be_bytes());
        assert!(bad_poly_time(&time).is_none());
        time[7..11].copy_from_slice(&1_000_000u32.to_be_bytes());
        assert!(bad_poly_time(&time).is_some());
    }

    #[test]
    fn a_serial_port_index_must_be_in_range() {
        let ports = abi::MAX_SERIAL_PORTS;
        assert!(bad_port(0, ports, "serial_send").is_none());
        assert!(bad_port(ports - 1, ports, "serial_send").is_none());
        assert!(bad_port(ports, ports, "serial_send").is_some());
        assert!(bad_port(-1, ports, "serial_recv").is_some());
    }
}
