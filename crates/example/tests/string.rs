//! `fprime_core::String`: the fixed-capacity string every `string size N` is.

use core::fmt::Write;
use fprime_core::{Serializable, StrTruncate};

type S8 = fprime_core::String<8, u16>;

fn serialize<I: Serializable>(value: &I) -> Vec<u8> {
    let mut buffer = vec![0u8; I::SIZE];
    let mut offset = 0;
    value.serialize_to(&mut buffer, &mut offset, example::Wire);
    buffer.truncate(offset);
    buffer
}

/// A push that does not fit is refused whole, leaving what was there.
#[test]
fn push_refuses_what_does_not_fit() {
    let mut s = S8::new();
    assert!(s.is_empty());
    assert_eq!(s.push_str("hello"), Ok(()));
    assert_eq!(s.push_str("world"), Err(()));
    assert_eq!(s, "hello");
    assert_eq!(s.push('!'), Ok(()));
    assert_eq!(s.push('€'), Err(()));
    assert_eq!(s.len(), 6);
    assert_eq!(s.capacity(), 8);

    s.clear();
    assert_eq!(s, "");
}

/// It reads as a `str`, so `&str` methods need no conversion.
#[test]
fn derefs_to_str() {
    let s: S8 = "a,b".try_into().unwrap();
    assert!(s.starts_with("a,"));
    assert_eq!(s.split(',').count(), 2);
    assert_eq!(format!("{s} {s:?}"), r#"a,b "a,b""#);
    assert!(S8::try_from("too long by far").is_err());
}

/// Formatting is `write!` or `fprime_core::format!`; overflow is an error, not a cut.
#[test]
fn formats_in_place() {
    let mut s = S8::new();
    write!(s, "{}-{}", 12, 34).unwrap();
    assert_eq!(s, "12-34");
    assert!(write!(s, "{}", 1234).is_err());

    let s: S8 = fprime_core::format!(8, "{:>4}", 7);
    assert_eq!(s, "   7");
}

/// Truncation keeps whole characters: 8 bytes of 3-byte characters keeps 6.
#[test]
fn truncate_stops_on_a_character_boundary() {
    let s: S8 = StrTruncate::truncate("€€€");
    assert_eq!(s, "€€");

    let s: S8 = StrTruncate::truncate("abcdefghij");
    assert_eq!(s, "abcdefgh");
}

/// Every prefix width puts the length big-endian ahead of the bytes, and reads it back.
#[test]
fn round_trips_through_every_prefix() {
    fn check<P: fprime_core::StringPrefixType>(prefix: &[u8]) {
        let s: fprime_core::String<8, P> = StrTruncate::truncate("hi");
        assert_eq!(<fprime_core::String<8, P>>::SIZE, prefix.len() + 8);

        let bytes = serialize(&s);
        assert_eq!(&bytes[..prefix.len()], prefix);
        assert_eq!(&bytes[prefix.len()..], b"hi");

        let back = <fprime_core::String<8, P>>::deserialize(&bytes, example::Wire);
        assert_eq!(back, s);
    }

    check::<u8>(&[2]);
    check::<u16>(&[0, 2]);
    check::<u32>(&[0, 0, 0, 2]);
    check::<u64>(&[0, 0, 0, 0, 0, 0, 0, 2]);
}

/// A `&str` serializes as the string type would, cut to its capacity.
#[test]
fn serialize_str_truncates_to_capacity() {
    let mut buffer = [0u8; 10];
    let mut offset = 0;
    S8::serialize_str("abcdefghij", &mut buffer, &mut offset, example::Wire);
    assert_eq!(&buffer[..offset], b"\x00\x08abcdefgh");
}

/// The cut is at a whole character, as `StrTruncate` cuts, so what is written is all
/// string: it reads back as it went out, with no half a character to leave out.
#[test]
fn serialize_str_cuts_at_a_whole_character() {
    for (s, kept) in [
        ("1234567\u{e9}", "1234567"),
        ("123456\u{20ac}", "123456"),
        ("12345\u{1f680}", "12345"),
        ("\u{20ac}\u{20ac}\u{20ac}", "\u{20ac}\u{20ac}"),
        ("123456\u{e9}", "123456\u{e9}"),
    ] {
        let mut buffer = [0u8; 10];
        let mut offset = 0;
        S8::serialize_str(s, &mut buffer, &mut offset, example::Wire);
        assert_eq!(offset, 2 + kept.len(), "{s:?}");
        assert_eq!(
            S8::deserialize(&buffer[..offset], example::Wire).as_str(),
            kept
        );

        let cut: S8 = StrTruncate::truncate(s);
        assert_eq!(cut.as_str(), kept);
    }
}

/// The length a string's 32-bit field holds would not fit a `u8` prefix.
#[test]
#[should_panic(expected = "fprime_v1.panic was called in a host build")]
fn length_too_long_for_its_prefix_panics() {
    let s: fprime_core::String<300, u8> = StrTruncate::truncate(&"x".repeat(300));
    serialize(&s);
}

/// Bytes become a string only if they are UTF-8 and fit.
#[test]
fn bytes_must_be_utf8_and_fit() {
    assert_eq!(S8::try_from("h\u{e9}llo".as_bytes()).unwrap(), "h\u{e9}llo");
    assert_eq!(S8::try_from(&b""[..]).unwrap(), "");
    assert!(S8::try_from(&b"\xC0\xAF"[..]).is_err());
    assert!(S8::try_from(&b"123456789"[..]).is_err());
    // Half a character is not UTF-8 either, unless it is asked to be left out.
    assert!(S8::try_from(&b"h\xC3"[..]).is_err());
}

/// A string F Prime cut to fit ends at a byte, which may be partway through a character.
/// That character is left out; bytes wrong in any other way are still not a string.
#[test]
fn a_string_cut_in_a_character_loses_it() {
    for (bytes, kept) in [
        (&b"1234567\xC3"[..], "1234567"),
        // "€" and a rocket, short of one byte and of two
        (b"123456\xE2\x82", "123456"),
        (b"1234567\xE2", "1234567"),
        (b"12345\xF0\x9F\x9A", "12345"),
        (b"\xF0\x9F", ""),
        // Nothing cut
        (b"123456\xC3\xA9", "123456\u{e9}"),
    ] {
        assert_eq!(S8::from_truncated(bytes).unwrap(), kept, "{bytes:02x?}");

        let mut wire = vec![0, bytes.len() as u8];
        wire.extend_from_slice(bytes);
        assert_eq!(S8::deserialize(&wire, example::Wire), kept, "{bytes:02x?}");
    }

    for bytes in [
        // Half a character with more after it was not cut there
        &b"12\xC3 567"[..],
        // The start of nothing: an overlong encoding, a surrogate, past the last code point
        b"1234567\xC0",
        b"123456\xE0\x9F",
        b"123456\xED\xA0",
        b"123456\xF4\x90",
        // A continuation byte with nothing to continue
        b"1234567\xA9",
        // Too long, however it ends
        b"12345678\xC3",
    ] {
        assert!(S8::from_truncated(bytes).is_err(), "{bytes:02x?}");
    }
}

/// The check is the library's own, written small; it must agree with `core`'s on every
/// sequence short enough to try them all, and on the four-byte ones at each boundary:
/// on which are UTF-8, and on which are only cut short and where.
#[test]
fn utf8_check_agrees_with_core() {
    fn check(bytes: &[u8]) {
        let (whole, cut) = match core::str::from_utf8(bytes) {
            Ok(s) => (true, Some(s)),
            // `core` gives no length for the error when the bytes ran out in a character
            Err(error) if error.error_len().is_none() => (
                false,
                Some(core::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap()),
            ),
            Err(_) => (false, None),
        };

        assert_eq!(S8::try_from(bytes).is_ok(), whole, "{bytes:02x?}");
        assert_eq!(
            S8::from_truncated(bytes).as_ref().map(|s| s.as_str()).ok(),
            cut,
            "{bytes:02x?}"
        );
    }

    for a in 0..=255 {
        check(&[a]);
        for b in 0..=255 {
            check(&[a, b]);
            for c in 0..=255 {
                check(&[a, b, c]);
            }
        }
    }

    // Each side of every boundary a second, third or fourth byte has.
    const EDGES: [u8; 12] = [
        0x00, 0x7F, 0x80, 0x8F, 0x90, 0x9F, 0xA0, 0xBF, 0xC0, 0xC2, 0xF4, 0xFF,
    ];
    for a in 0xC0..=255 {
        for b in 0..=255 {
            for c in EDGES {
                for d in EDGES {
                    check(&[a, b, c, d]);
                    // And with something after it, so the end is not what refuses it.
                    check(&[a, b, c, d, b'x']);
                    check(&[b'x', a, b, c, d, 0xC3, 0xA9]);
                }
            }
        }
    }
}

/// A string off the wire that is not UTF-8 is refused. Run as a debug build this passed
/// before release builds checked too; `serial_string`'s tests are the ones that run a release
/// sequence.
#[test]
#[should_panic(expected = "fprime_v1.panic was called in a host build")]
fn deserialize_refuses_bytes_that_are_not_utf8() {
    S8::deserialize(b"\x00\x02\xC0\xAF", example::Wire);
}
