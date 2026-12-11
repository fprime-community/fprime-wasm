//! An independent model of the F Prime wire format, and of what `fprime_core` should make of
//! a serialized value.
//!
//! Written from the dictionary and F Prime's serialization rules, not from `fprime_core`:
//! reusing its `Serializable` (as `fprime_test`'s `wire()` does) would hide every bug the two
//! had in common. Where the library's behaviour is a choice rather than F Prime's rule — which
//! panic code a malformed value earns — the model encodes that choice explicitly, so a change
//! to it shows up here as a finding to confirm.

use crate::rng::Rng;
use fprime_dictionary::{Dictionary, FloatKind, IntegerKind, TypeDefinition, TypeName};

/// `fprime_core::PanicCode`, by value: the guest reports these through `fprime_v1.panic`.
pub mod code {
    pub const RUST_PANIC: i32 = 0;
    pub const INVALID_STATUS: i32 = 1;
    pub const TLM_INVALID: i32 = 3;
    pub const PRM_UNINIT: i32 = 4;
    pub const PRM_INVALID: i32 = 5;
    pub const INVALID_ENUM: i32 = 6;
    pub const TRUNCATED: i32 = 7;
    pub const TIME_BASE_INCOMPARABLE: i32 = 8;
    pub const TIME_CONTEXT_INCOMPARABLE: i32 = 9;
    pub const TOO_LARGE_FOR_PREFIX: i32 = 10;
    pub const INVALID_BOOL: i32 = 11;
}

/// A dictionary type with its aliases resolved: everything the wire format and `Debug` need.
#[derive(Clone, Debug)]
pub enum Ty {
    Int(IntegerKind),
    Float(FloatKind),
    Bool,
    Str(u32),
    Enum {
        repr: IntegerKind,
        /// Variant names as `#[derive(Debug)]` prints them, with their values.
        constants: Vec<(String, i64)>,
    },
    Array(Box<Ty>, u32),
    Struct {
        name: String,
        members: Vec<(String, Ty)>,
    },
}

/// A value of some [`Ty`]. Floats are held as bits, so a NaN's payload survives.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Int(i128),
    F32(u32),
    F64(u64),
    Bool(bool),
    Str(Vec<u8>),
    Enum(i64),
    Array(Vec<Val>),
    Struct(Vec<Val>),
}

/// Why a serialized value is not one the guest should accept.
#[derive(Clone, Debug, PartialEq)]
pub enum Reject {
    /// The guest must stop with this `PanicCode`.
    Panic(i32),
    /// A string whose bytes are not UTF-8. F Prime strings are bytes, but `fprime_core::String`
    /// is a `str`: a debug build panics with `InvalidStatus`, a release build skips the check.
    NonUtf8,
}

pub struct Model {
    /// `FwSizeStoreType`, every string's length prefix.
    pub prefix: IntegerKind,
    pub true_byte: u8,
    pub false_byte: u8,
}

pub fn int_bytes(kind: IntegerKind) -> usize {
    use IntegerKind::*;
    match kind {
        U8 | I8 => 1,
        U16 | I16 => 2,
        U32 | I32 => 4,
        U64 | I64 => 8,
    }
}

pub fn int_range(kind: IntegerKind) -> (i128, i128) {
    use IntegerKind::*;
    match kind {
        U8 => (0, u8::MAX.into()),
        I8 => (i8::MIN.into(), i8::MAX.into()),
        U16 => (0, u16::MAX.into()),
        I16 => (i16::MIN.into(), i16::MAX.into()),
        U32 => (0, u32::MAX.into()),
        I32 => (i32::MIN.into(), i32::MAX.into()),
        U64 => (0, u64::MAX.into()),
        I64 => (i64::MIN.into(), i64::MAX.into()),
    }
}

fn signed(kind: IntegerKind) -> bool {
    int_range(kind).0 < 0
}

/// How `#[derive(Debug)]` prints an identifier the generator may have made raw (`r#type`).
fn debug_name(name: &str) -> String {
    name.trim_start_matches("r#").to_string()
}

impl Model {
    pub fn new(dictionary: &Dictionary) -> Model {
        let bools = dictionary.bool_encoding();
        Model {
            prefix: dictionary.size_store_kind(),
            true_byte: bools.true_value,
            false_byte: bools.false_value,
        }
    }

    pub fn ty(&self, dictionary: &Dictionary, type_name: &TypeName) -> Ty {
        match type_name {
            TypeName::Integer { name } => Ty::Int(*name),
            TypeName::Float { name } => Ty::Float(*name),
            TypeName::Bool => Ty::Bool,
            TypeName::String { size } => Ty::Str(*size),
            TypeName::QualifiedIdentifier { name } => {
                let definition = dictionary
                    .type_definitions
                    .get(name)
                    .unwrap_or_else(|| panic!("the dictionary does not define `{name}`"));
                let last = name.rsplit('.').next().unwrap_or(name);
                match definition {
                    TypeDefinition::Alias(alias) => self.ty(dictionary, &alias.type_name),
                    TypeDefinition::Enum(e) => {
                        let TypeName::Integer { name: repr } = &e.representation_type else {
                            panic!("`{name}` is represented by a non-integer");
                        };
                        Ty::Enum {
                            repr: *repr,
                            constants: e
                                .enumerated_constants
                                .iter()
                                .map(|c| (debug_name(&c.name), c.value))
                                .collect(),
                        }
                    }
                    TypeDefinition::Array(a) => {
                        Ty::Array(Box::new(self.ty(dictionary, &a.element_type)), a.size)
                    }
                    TypeDefinition::Struct(s) => {
                        let mut members: Vec<_> = s.members.iter().collect();
                        members.sort_by_key(|m| m.index);
                        Ty::Struct {
                            name: debug_name(last),
                            members: members
                                .into_iter()
                                .map(|m| {
                                    let ty = self.ty(dictionary, &m.type_name);
                                    let ty = match m.size {
                                        Some(n) => Ty::Array(Box::new(ty), n),
                                        None => ty,
                                    };
                                    (debug_name(&m.name), ty)
                                })
                                .collect(),
                        }
                    }
                }
            }
        }
    }

    /// The most bytes a value of `ty` serializes to: what the guest's buffer must hold.
    pub fn size(&self, ty: &Ty) -> usize {
        match ty {
            Ty::Int(kind) => int_bytes(*kind),
            Ty::Float(FloatKind::F32) => 4,
            Ty::Float(FloatKind::F64) => 8,
            Ty::Bool => 1,
            Ty::Str(n) => int_bytes(self.prefix) + *n as usize,
            Ty::Enum { repr, .. } => int_bytes(*repr),
            Ty::Array(element, n) => self.size(element) * *n as usize,
            Ty::Struct { members, .. } => members.iter().map(|(_, t)| self.size(t)).sum(),
        }
    }

    // --- Encoding -------------------------------------------------------------------------

    pub fn encode(&self, ty: &Ty, val: &Val, out: &mut Vec<u8>) {
        match (ty, val) {
            (Ty::Int(kind), Val::Int(v)) => put_int(*kind, *v, out),
            (Ty::Float(FloatKind::F32), Val::F32(bits)) => out.extend(bits.to_be_bytes()),
            (Ty::Float(FloatKind::F64), Val::F64(bits)) => out.extend(bits.to_be_bytes()),
            (Ty::Bool, Val::Bool(b)) => out.push(if *b { self.true_byte } else { self.false_byte }),
            (Ty::Str(_), Val::Str(bytes)) => {
                put_int(self.prefix, bytes.len() as i128, out);
                out.extend(bytes);
            }
            (Ty::Enum { repr, .. }, Val::Enum(v)) => put_int(*repr, (*v).into(), out),
            (Ty::Array(element, _), Val::Array(items)) => {
                for item in items {
                    self.encode(element, item, out);
                }
            }
            (Ty::Struct { members, .. }, Val::Struct(items)) => {
                for ((_, member), item) in members.iter().zip(items) {
                    self.encode(member, item, out);
                }
            }
            (ty, val) => panic!("{val:?} is not a value of {ty:?}"),
        }
    }

    /// [`Model::encode`], but each leaf has a `corrupt` chance of being written as something
    /// the guest must refuse (or, for a string, cannot represent).
    pub fn encode_fuzzed(
        &self,
        ty: &Ty,
        val: &Val,
        corrupt: f64,
        rng: &mut Rng,
        out: &mut Vec<u8>,
    ) {
        let hit = rng.chance(corrupt);
        match (ty, val) {
            (Ty::Bool, _) if hit => out.push(rng.byte()),
            (Ty::Enum { repr, .. }, _) if hit => {
                let (lo, hi) = int_range(*repr);
                put_int(*repr, rng.range_i128(lo, hi), out)
            }
            (Ty::Str(n), Val::Str(bytes)) if hit => match rng.below(5) {
                // A length the capacity cannot hold.
                0 => {
                    put_int(self.prefix, *n as i128 + 1, out);
                    out.extend(bytes);
                }
                // A length longer than the bytes that follow.
                1 => {
                    put_int(
                        self.prefix,
                        bytes.len() as i128 + 1 + rng.below(4) as i128,
                        out,
                    );
                    out.extend(bytes);
                }
                // The prefix's own extremes: negative for a signed one, past `usize` for U64.
                2 => {
                    let (lo, hi) = int_range(self.prefix);
                    put_int(self.prefix, if rng.chance(0.5) { lo } else { hi }, out);
                    out.extend(bytes);
                }
                // Bytes that are not UTF-8, at the same length.
                _ => {
                    let mut bad = bytes.clone();
                    let junk: &[u8] =
                        [&[0xFFu8][..], &[0x80], &[0xE2, 0x82], &[0xC0, 0xAF]][rng.below(4)];
                    let at = rng.below(bad.len() + 1);
                    bad.splice(at..at, junk.iter().copied());
                    bad.truncate((*n as usize).max(junk.len()).min(bad.len()));
                    put_int(self.prefix, bad.len() as i128, out);
                    out.extend(bad);
                }
            },
            (Ty::Array(element, _), Val::Array(items)) => {
                for item in items {
                    self.encode_fuzzed(element, item, corrupt, rng, out);
                }
            }
            (Ty::Struct { members, .. }, Val::Struct(items)) => {
                for ((_, member), item) in members.iter().zip(items) {
                    self.encode_fuzzed(member, item, corrupt, rng, out);
                }
            }
            _ => self.encode(ty, val, out),
        }
    }

    // --- Decoding -------------------------------------------------------------------------

    /// What the guest should make of `bytes`, reading from `*offset` in the order it does:
    /// the first malformed field decides the outcome.
    pub fn decode(&self, ty: &Ty, bytes: &[u8], offset: &mut usize) -> Result<Val, Reject> {
        match ty {
            Ty::Int(kind) => Ok(Val::Int(take_int(*kind, bytes, offset)?)),
            Ty::Float(FloatKind::F32) => {
                let b = take(bytes, offset, 4)?;
                Ok(Val::F32(u32::from_be_bytes(b.try_into().unwrap())))
            }
            Ty::Float(FloatKind::F64) => {
                let b = take(bytes, offset, 8)?;
                Ok(Val::F64(u64::from_be_bytes(b.try_into().unwrap())))
            }
            Ty::Bool => {
                let byte = take(bytes, offset, 1)?[0];
                if byte == self.true_byte {
                    Ok(Val::Bool(true))
                } else if byte == self.false_byte {
                    Ok(Val::Bool(false))
                } else {
                    Err(Reject::Panic(code::INVALID_BOOL))
                }
            }
            Ty::Str(capacity) => {
                let len = take_int(self.prefix, bytes, offset)?;
                // The guest converts the prefix to a wasm32 `usize`.
                if len < 0 || len > u32::MAX as i128 {
                    return Err(Reject::Panic(code::TOO_LARGE_FOR_PREFIX));
                }
                if len > *capacity as i128 {
                    return Err(Reject::Panic(code::TRUNCATED));
                }
                let text = take(bytes, offset, len as usize)?;
                if std::str::from_utf8(text).is_err() {
                    return Err(Reject::NonUtf8);
                }
                Ok(Val::Str(text.to_vec()))
            }
            Ty::Enum { repr, constants } => {
                let raw = take_int(*repr, bytes, offset)?;
                constants
                    .iter()
                    .find(|(_, v)| i128::from(*v) == raw)
                    .map(|(_, v)| Val::Enum(*v))
                    .ok_or(Reject::Panic(code::INVALID_ENUM))
            }
            Ty::Array(element, n) => (0..*n)
                .map(|_| self.decode(element, bytes, offset))
                .collect::<Result<_, _>>()
                .map(Val::Array),
            Ty::Struct { members, .. } => members
                .iter()
                .map(|(_, member)| self.decode(member, bytes, offset))
                .collect::<Result<_, _>>()
                .map(Val::Struct),
        }
    }

    // --- Debug text -----------------------------------------------------------------------

    /// `format!("{:?}", value)` as the guest's types print it: integers and floats as Rust
    /// prints them, strings quoted and escaped, enums by variant, structs as `Name { a: 1 }`.
    /// The host's `core::fmt` is the guest's, so the two agree byte for byte.
    pub fn debug(&self, ty: &Ty, val: &Val) -> String {
        match (ty, val) {
            (Ty::Int(_), Val::Int(v)) => v.to_string(),
            (Ty::Float(_), Val::F32(bits)) => format!("{:?}", f32::from_bits(*bits)),
            (Ty::Float(_), Val::F64(bits)) => format!("{:?}", f64::from_bits(*bits)),
            (Ty::Bool, Val::Bool(b)) => b.to_string(),
            (Ty::Str(_), Val::Str(bytes)) => {
                format!(
                    "{:?}",
                    std::str::from_utf8(bytes).expect("decoded as UTF-8")
                )
            }
            (Ty::Enum { constants, .. }, Val::Enum(v)) => constants
                .iter()
                .find(|(_, value)| value == v)
                .map(|(name, _)| name.clone())
                .expect("a decoded enum has a variant"),
            (Ty::Array(element, _), Val::Array(items)) => {
                let items: Vec<String> = items.iter().map(|i| self.debug(element, i)).collect();
                format!("[{}]", items.join(", "))
            }
            (Ty::Struct { name, members }, Val::Struct(items)) => {
                if members.is_empty() {
                    return name.clone();
                }
                let fields: Vec<String> = members
                    .iter()
                    .zip(items)
                    .map(|((field, member), item)| format!("{field}: {}", self.debug(member, item)))
                    .collect();
                format!("{name} {{ {} }}", fields.join(", "))
            }
            (ty, val) => panic!("{val:?} is not a value of {ty:?}"),
        }
    }

    /// `format!("{}", value)`, for the types that implement `Display`: numbers, `bool` and
    /// strings. A float's `Display` takes a different path through `core::fmt` than its
    /// `Debug`, with very different stack needs, so the probes print both.
    pub fn display(&self, ty: &Ty, val: &Val) -> Option<String> {
        Some(match (ty, val) {
            (Ty::Int(_), Val::Int(v)) => v.to_string(),
            (Ty::Float(_), Val::F32(bits)) => format!("{}", f32::from_bits(*bits)),
            (Ty::Float(_), Val::F64(bits)) => format!("{}", f64::from_bits(*bits)),
            (Ty::Bool, Val::Bool(b)) => b.to_string(),
            (Ty::Str(_), Val::Str(bytes)) => {
                String::from_utf8(bytes.clone()).expect("decoded as UTF-8")
            }
            _ => return None,
        })
    }

    // --- Generation -----------------------------------------------------------------------

    /// A random value of `ty`, leaning on the edges: extreme integers, special floats, strings
    /// at capacity and full of characters that need escaping or take several bytes.
    pub fn generate(&self, ty: &Ty, rng: &mut Rng) -> Val {
        match ty {
            Ty::Int(kind) => {
                let (lo, hi) = int_range(*kind);
                Val::Int(match rng.below(6) {
                    0 => lo,
                    1 => hi,
                    2 => 0,
                    3 if signed(*kind) => -1,
                    3 => 1,
                    _ => rng.range_i128(lo, hi),
                })
            }
            Ty::Float(FloatKind::F32) => Val::F32(match rng.below(3) {
                0 => *rng.pick(SPECIAL_F32),
                1 => (rng.next() as f32 * 1e-3).to_bits(),
                _ => rng.next() as u32,
            }),
            Ty::Float(FloatKind::F64) => Val::F64(match rng.below(3) {
                0 => *rng.pick(SPECIAL_F64),
                1 => (rng.next() as f64 * 1e-3).to_bits(),
                _ => rng.next(),
            }),
            Ty::Bool => Val::Bool(rng.chance(0.5)),
            Ty::Str(capacity) => Val::Str(text(*capacity as usize, rng)),
            Ty::Enum { constants, .. } => Val::Enum(rng.pick(constants).1),
            Ty::Array(element, n) => {
                Val::Array((0..*n).map(|_| self.generate(element, rng)).collect())
            }
            Ty::Struct { members, .. } => {
                Val::Struct(members.iter().map(|(_, t)| self.generate(t, rng)).collect())
            }
        }
    }
}

const SPECIAL_F32: &[u32] = &[
    0x0000_0000, // 0.0
    0x8000_0000, // -0.0
    0x3F80_0000, // 1.0
    0x7FC0_0000, // NaN
    0x7FA0_0001, // NaN with a payload
    0x7F80_0000, // inf
    0xFF80_0000, // -inf
    0x0000_0001, // the smallest subnormal
    0x0080_0000, // MIN_POSITIVE
    0x7F7F_FFFF, // MAX
    0xFF7F_FFFF, // MIN
    0x3DCC_CCCD, // 0.1
    0xD9B6_B7C3, // a large negative
];

const SPECIAL_F64: &[u64] = &[
    0x0000_0000_0000_0000,
    0x8000_0000_0000_0000,
    0x3FF0_0000_0000_0000,
    0x7FF8_0000_0000_0000,
    0x7FF4_0000_0000_0001,
    0x7FF0_0000_0000_0000,
    0xFFF0_0000_0000_0000,
    0x0000_0000_0000_0001,
    0x0010_0000_0000_0000,
    0x7FEF_FFFF_FFFF_FFFF,
    0xFFEF_FFFF_FFFF_FFFF,
    0x3FB9_9999_9999_999A,
    0xC3E0_0000_0000_0000,
];

/// Characters chosen for what they do to a byte count or to `Debug`'s escaping.
const CHARS: &[char] = &[
    'a',
    'Z',
    '0',
    ' ',
    '~',
    '"',
    '\\',
    '\'',
    '\n',
    '\t',
    '\r',
    '\0',
    '\u{7f}',
    '\u{1b}',
    'é',
    '€',
    '𝄞',
    '\u{301}',
    '\u{200b}',
    '\u{feff}',
    '\u{10ffff}',
    '\u{a0}',
];

/// UTF-8 text of at most `capacity` bytes: empty, full, or anywhere between.
fn text(capacity: usize, rng: &mut Rng) -> Vec<u8> {
    let target = match rng.below(4) {
        0 => 0,
        1 | 2 => capacity,
        _ => rng.below(capacity + 1),
    };
    let plain = rng.chance(0.3);
    let mut out = String::new();
    loop {
        let c = if plain {
            (b'a' + rng.below(26) as u8) as char
        } else {
            *rng.pick(CHARS)
        };
        if out.len() + c.len_utf8() > target {
            // Fill what an ASCII character still fits, so a full string is really full.
            if out.len() < target {
                out.push('x');
                continue;
            }
            break;
        }
        out.push(c);
    }
    out.into_bytes()
}

fn put_int(kind: IntegerKind, v: i128, out: &mut Vec<u8>) {
    let n = int_bytes(kind);
    out.extend(&v.to_be_bytes()[16 - n..]);
}

fn take<'a>(bytes: &'a [u8], offset: &mut usize, n: usize) -> Result<&'a [u8], Reject> {
    let slice = bytes
        .get(*offset..*offset + n)
        .ok_or(Reject::Panic(code::TRUNCATED))?;
    *offset += n;
    Ok(slice)
}

fn take_int(kind: IntegerKind, bytes: &[u8], offset: &mut usize) -> Result<i128, Reject> {
    let n = int_bytes(kind);
    let raw = take(bytes, offset, n)?;
    let mut wide = [0u8; 16];
    wide[16 - n..].copy_from_slice(raw);
    let unsigned = u128::from_be_bytes(wide);
    Ok(if signed(kind) {
        // Sign-extend from the field's width.
        let shift = 128 - 8 * n as u32;
        ((unsigned << shift) as i128) >> shift
    } else {
        unsigned as i128
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        Model {
            prefix: IntegerKind::U16,
            true_byte: 0xFF,
            false_byte: 0x00,
        }
    }

    #[test]
    fn integers_are_big_endian_and_sign_extended() {
        let m = model();
        let mut out = Vec::new();
        m.encode(&Ty::Int(IntegerKind::I16), &Val::Int(-2), &mut out);
        assert_eq!(out, [0xFF, 0xFE]);
        assert_eq!(
            m.decode(&Ty::Int(IntegerKind::I16), &out, &mut 0),
            Ok(Val::Int(-2))
        );
        assert_eq!(
            m.decode(&Ty::Int(IntegerKind::U16), &out, &mut 0),
            Ok(Val::Int(0xFFFE))
        );
    }

    #[test]
    fn strings_check_prefix_capacity_and_length_in_order() {
        let m = model();
        let ty = Ty::Str(3);
        assert_eq!(
            m.decode(&ty, &[0, 2, b'h', b'i'], &mut 0),
            Ok(Val::Str(b"hi".to_vec()))
        );
        // Longer than the capacity, whatever follows.
        assert_eq!(
            m.decode(&ty, &[0, 4], &mut 0),
            Err(Reject::Panic(code::TRUNCATED))
        );
        // Within it, but more than the bytes that follow.
        assert_eq!(
            m.decode(&ty, &[0, 3, b'a'], &mut 0),
            Err(Reject::Panic(code::TRUNCATED))
        );
        assert_eq!(m.decode(&ty, &[0, 1, 0xFF], &mut 0), Err(Reject::NonUtf8));
        // A signed prefix can be negative.
        let signed = Model {
            prefix: IntegerKind::I16,
            ..model()
        };
        assert_eq!(
            signed.decode(&ty, &[0xFF, 0xFF], &mut 0),
            Err(Reject::Panic(code::TOO_LARGE_FOR_PREFIX))
        );
    }

    #[test]
    fn bools_and_enums_refuse_unknown_values() {
        let m = model();
        assert_eq!(
            m.decode(&Ty::Bool, &[0x01], &mut 0),
            Err(Reject::Panic(code::INVALID_BOOL))
        );
        let choice = Ty::Enum {
            repr: IntegerKind::U8,
            constants: vec![("RED".into(), 0), ("BLUE".into(), 2)],
        };
        assert_eq!(m.decode(&choice, &[2], &mut 0), Ok(Val::Enum(2)));
        assert_eq!(
            m.decode(&choice, &[1], &mut 0),
            Err(Reject::Panic(code::INVALID_ENUM))
        );
    }

    #[test]
    fn debug_text_matches_derive_debug() {
        let m = model();
        let ty = Ty::Struct {
            name: "Pair".into(),
            members: vec![
                ("n".into(), Ty::Array(Box::new(Ty::Int(IntegerKind::U8)), 2)),
                ("s".into(), Ty::Str(8)),
            ],
        };
        let val = Val::Struct(vec![
            Val::Array(vec![Val::Int(1), Val::Int(2)]),
            Val::Str("a\"é\n".as_bytes().to_vec()),
        ]);
        assert_eq!(m.debug(&ty, &val), r#"Pair { n: [1, 2], s: "a\"é\n" }"#);
    }

    #[test]
    fn generated_values_round_trip() {
        let m = model();
        let ty = Ty::Struct {
            name: "S".into(),
            members: vec![
                ("f".into(), Ty::Float(FloatKind::F32)),
                ("s".into(), Ty::Str(6)),
                ("b".into(), Ty::Bool),
            ],
        };
        let mut rng = Rng::new(7);
        for _ in 0..1000 {
            let val = m.generate(&ty, &mut rng);
            let mut bytes = Vec::new();
            m.encode(&ty, &val, &mut bytes);
            assert!(bytes.len() <= m.size(&ty));
            assert_eq!(m.decode(&ty, &bytes, &mut 0), Ok(val));
        }
    }
}
