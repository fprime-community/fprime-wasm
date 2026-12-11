//! Host-build guarantees for the sequence library: const encoders and runtime accessors.

use example::Serializable;

/// Wire form: big-endian opcode, then an `FwSizeStoreType` length (a `u16`, which is what
/// the fixture falls back to) and the string bytes.
#[test]
fn const_encoders_on_host() {
    const N: usize = example::Konst::Ref::wasmSeq::LOAD__size("helloworld");
    const BYTES: [u8; N] = example::Konst::Ref::wasmSeq::LOAD__encode::<N>("helloworld");

    assert_eq!(
        BYTES,
        [
            0x10, 0x00, 0x70, 0x02, // opcode 0x10007002
            0x00, 0x0a, // length 10
            b'h', b'e', b'l', b'l', b'o', b'w', b'o', b'r', b'l', b'd',
        ]
    );
}

/// The const encoder writes whatever width `FwSizeStoreType` is, big-endian.
#[test]
fn const_string_prefix_is_sized_by_the_dictionary() {
    let mut buffer = [0u8; 16];

    let end = example::put_str(&mut buffer, 0, "hey", 40, 8);
    assert_eq!(end, example::str_len("hey", 40, 8));
    assert_eq!(&buffer[..end], &[0, 0, 0, 0, 0, 0, 0, 3, b'h', b'e', b'y']);

    let end = example::put_str(&mut buffer, 0, "hey", 2, 1);
    assert_eq!(&buffer[..end], &[2, b'h', b'e']);
}

/// The const encoder cuts a string that is too long at a whole character, and counts it the
/// same way.
#[test]
fn const_string_is_cut_at_a_whole_character() {
    for (s, kept) in [
        ("1234567\u{e9}", "1234567"),
        ("123456\u{20ac}", "123456"),
        ("12345\u{1f680}", "12345"),
        ("123456\u{e9}", "123456\u{e9}"),
        ("abcdefghij", "abcdefgh"),
    ] {
        let mut buffer = [0u8; 16];
        let end = example::put_str(&mut buffer, 0, s, 8, 2);
        assert_eq!(end, example::str_len(s, 8, 2), "{s:?}");
        assert_eq!(&buffer[2..end], kept.as_bytes(), "{s:?}");
        assert_eq!(buffer[..2], [0, kept.len() as u8], "{s:?}");
    }
}

/// A string round-trips through any prefix width, and its size counts that prefix.
#[test]
fn string_round_trips_through_a_wide_prefix() {
    use example::StrTruncate;

    type Wide = fprime_core::String<8, u64>;
    assert_eq!(Wide::SIZE, 8 + 8);

    let mut buffer = [0u8; Wide::SIZE];
    let mut offset = 0usize;
    let hi: Wide = StrTruncate::truncate("hi");
    hi.serialize_to(&mut buffer, &mut offset, example::Wire);
    assert_eq!(&buffer[..offset], &[0, 0, 0, 0, 0, 0, 0, 2, b'h', b'i']);

    assert_eq!(Wide::deserialize(&buffer, example::Wire).as_str(), "hi");
}

/// The dictionary's `String` takes its prefix from `FwSizeStoreType`.
#[test]
fn dictionary_string_uses_the_size_store_type() {
    assert_eq!(
        <example::String<40> as Serializable>::SIZE,
        size_of::<example::Dict::FwSizeStoreType>() + 40
    );
}

/// Every generated shape (enum, struct) must round-trip off-target.
#[test]
fn round_trip_on_host() {
    let mut buffer = [0u8; 64];
    let mut offset = 0usize;

    // An enum serialises as its representation type, big-endian.
    example::Dict::Ref::Choice::BLUE.serialize_to(&mut buffer, &mut offset, example::Wire);
    assert_eq!((&buffer[..4], offset), (&[0, 0, 0, 3][..], 4));

    // A struct serialises its members in dictionary order.
    let pair = example::Dict::Ref::ChoicePair {
        firstChoice: example::Dict::Ref::Choice::RED,
        secondChoice: example::Dict::Ref::Choice::BLUE,
    };
    let mut offset = 0usize;
    pair.serialize_to(&mut buffer, &mut offset, example::Wire);
    assert_eq!(&buffer[..8], &[0, 0, 0, 2, 0, 0, 0, 3]);
    assert_eq!(
        example::Dict::Ref::ChoicePair::deserialize(&buffer, example::Wire).secondChoice,
        example::Dict::Ref::Choice::BLUE
    );
}

/// Regression: `exit`/`panic`/`time` collide with libc symbols off-target.
#[test]
#[should_panic(expected = "fprime_v1.cmd was called in a host build")]
fn cmd_accessor_aborts_on_host() {
    let _ = example::CdhCore.cmdDisp.CMD_NO_OP();
}

/// Same hazard, for `time` — the most dangerous collision since libc's takes a pointer.
#[test]
#[should_panic(expected = "fprime_v1.time was called in a host build")]
fn clock_read_aborts_on_host() {
    let mut buffer = [0u8; 11];
    unsafe { example::time::time_read(&mut buffer) };
}

/// A `bool` goes on the wire as F Prime's `FW_SERIALIZE_TRUE_VALUE` / `FALSE_VALUE`, which
/// `Fw::SerializeBufferBase` insists on: `0x01` for `true` is a `FORMAT_ERROR` on board. The
/// fixture exports neither constant, so these are F Prime's defaults.
#[test]
fn bool_is_serialized_as_fprime_writes_it() {
    const N: usize = example::Konst::Ref::typeDemo::SEND_BOOL__size(true);
    const ON: [u8; N] = example::Konst::Ref::typeDemo::SEND_BOOL__encode::<N>(true);
    const OFF: [u8; N] = example::Konst::Ref::typeDemo::SEND_BOOL__encode::<N>(false);
    assert_eq!(ON, [0x10, 0x00, 0x50, 0x18, 0xFF]);
    assert_eq!(OFF, [0x10, 0x00, 0x50, 0x18, 0x00]);

    // The runtime accessor's path, through `Serializable`, agrees with the const encoder.
    let flags: example::Dict::Ref::DpDemo::BooleanArray = [true, false];
    let mut buffer = [0u8; 2];
    let mut offset = 0usize;
    flags.serialize_to(&mut buffer, &mut offset, example::Wire);
    assert_eq!(buffer, [0xFF, 0x00]);
    assert_eq!(
        example::Dict::Ref::DpDemo::BooleanArray::deserialize(&buffer, example::Wire),
        [true, false]
    );
}

/// `Wire` reads the dictionary's `FW_SERIALIZE_TRUE_VALUE` / `FALSE_VALUE`, which `Dict` always
/// has: the fixture exports neither, so these are F Prime's defaults, typed as FPP exports them.
#[test]
fn wire_uses_the_dictionary_constants() {
    use example::WireFormat;

    let (on, off): (u64, u64) = (
        example::Dict::FW_SERIALIZE_TRUE_VALUE,
        example::Dict::FW_SERIALIZE_FALSE_VALUE,
    );
    assert_eq!((on, off), (0xFF, 0x00));
    assert_eq!(example::Wire.bool_true() as u64, on);
    assert_eq!(example::Wire.bool_false() as u64, off);
}

/// Any byte but the two the dictionary names is refused, as F Prime refuses it.
#[test]
#[should_panic(expected = "fprime_v1.panic was called in a host build")]
fn bool_refuses_other_bytes() {
    let _ = bool::deserialize(&[0x01], example::Wire);
}

/// A dictionary that overrides the encoding is followed, not F Prime's defaults.
#[test]
fn bool_follows_the_wire_format() {
    let wire = example::BoolEncoding {
        true_value: 0x01,
        false_value: 0x00,
    };
    let mut buffer = [0u8; 1];
    let mut offset = 0usize;
    true.serialize_to(&mut buffer, &mut offset, wire);
    assert_eq!(buffer, [0x01]);
    assert!(bool::deserialize(&buffer, wire));
}
