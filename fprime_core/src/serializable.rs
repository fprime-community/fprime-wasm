/// How a dictionary serializes the values whose F Prime encoding is configured but does not
/// change their size.
///
/// A configured encoding that changes sizes cannot be a `WireFormat` method, because
/// [`Serializable::SIZE`] is a const that sizes buffers before any `WireFormat` is in hand.
/// `FwSizeStoreType` is one: it is carried in the string's type instead, as the `P` of
/// [`String<N, P>`](crate::String), which the generated crate fills in through its own
/// `String<N>` alias.
///
/// Today this is only `bool`: F Prime writes `true` as `FW_SERIALIZE_TRUE_VALUE` and `false`
/// as `FW_SERIALIZE_FALSE_VALUE` (`0xFF` and `0x00` by default, set in `FpConstants.fpp`), and
/// its deserializer refuses any other byte. The generated crate's `Wire` reads both from the
/// dictionary; [`BoolEncoding`] holds them as values, for a host that learns them at run time.
///
/// Passed by value through every [`Serializable`] call. The generated `Wire` is a zero-sized
/// type whose methods return constants, so in a sequence it costs nothing.
pub trait WireFormat: Copy {
    /// The byte `true` is serialized as, `FW_SERIALIZE_TRUE_VALUE`.
    fn bool_true(self) -> u8;
    /// The byte `false` is serialized as, `FW_SERIALIZE_FALSE_VALUE`.
    fn bool_false(self) -> u8;
}

/// A [`WireFormat`] held as values rather than as a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoolEncoding {
    pub true_value: u8,
    pub false_value: u8,
}

impl BoolEncoding {
    /// F Prime's defaults, `FW_SERIALIZE_TRUE_VALUE = 0xFF` and `FW_SERIALIZE_FALSE_VALUE = 0x00`.
    pub const FPRIME_DEFAULT: BoolEncoding = BoolEncoding {
        true_value: 0xFF,
        false_value: 0x00,
    };

    /// The bytes `wire` serializes a `bool` as.
    pub fn of<W: WireFormat>(wire: W) -> BoolEncoding {
        BoolEncoding {
            true_value: wire.bool_true(),
            false_value: wire.bool_false(),
        }
    }
}

impl WireFormat for BoolEncoding {
    #[inline(always)]
    fn bool_true(self) -> u8 {
        self.true_value
    }

    #[inline(always)]
    fn bool_false(self) -> u8 {
        self.false_value
    }
}

pub trait Serializable: Sized {
    const SIZE: usize;

    fn serialize_to<W: WireFormat>(&self, to: &mut [u8], offset: &mut usize, wire: W);
    fn deserialize_from<W: WireFormat>(from: &[u8], offset: &mut usize, wire: W) -> Self;
    fn deserialize<W: WireFormat>(from: &[u8], wire: W) -> Self {
        let mut offset: usize = 0;
        Self::deserialize_from(&from, &mut offset, wire)
    }
}

macro_rules! primitive {
    ($primitive: ty) => {
        impl Serializable for $primitive {
            const SIZE: usize = size_of::<$primitive>();

            fn serialize_to<W: WireFormat>(&self, to: &mut [u8], offset: &mut usize, _: W) {
                let bytes = self.to_be_bytes();
                let Some(dst) = to.get_mut(*offset..*offset + Self::SIZE) else {
                    crate::panic(crate::PanicCode::Truncated)
                };

                dst.copy_from_slice(&bytes);
                *offset += Self::SIZE;
            }

            fn deserialize_from<W: WireFormat>(from: &[u8], offset: &mut usize, _: W) -> Self {
                let Some(bytes) = from.get(*offset..*offset + Self::SIZE) else {
                    crate::panic(crate::PanicCode::Truncated)
                };

                let Ok(bytes) = <[u8; size_of::<$primitive>()]>::try_from(bytes) else {
                    crate::panic(crate::PanicCode::Truncated)
                };
                *offset += Self::SIZE;
                Self::from_be_bytes(bytes)
            }
        }
    };
}

primitive!(u8);
primitive!(i8);
primitive!(u16);
primitive!(i16);
primitive!(u32);
primitive!(i32);
primitive!(u64);
primitive!(i64);
primitive!(f32);
primitive!(f64);

impl<T: Serializable, const N: usize> Serializable for [T; N] {
    const SIZE: usize = T::SIZE * N;

    fn serialize_to<W: WireFormat>(&self, to: &mut [u8], offset: &mut usize, wire: W) {
        for i in self {
            i.serialize_to(to, offset, wire);
        }
    }

    fn deserialize_from<W: WireFormat>(from: &[u8], offset: &mut usize, wire: W) -> Self {
        let mut out: [T; N] = unsafe {
            #[allow(invalid_value)]
            core::mem::MaybeUninit::uninit().assume_init()
        };

        for i in 0..N {
            out[i] = T::deserialize_from(from, offset, wire);
        }

        out
    }
}

impl Serializable for bool {
    const SIZE: usize = 1;

    fn serialize_to<W: WireFormat>(&self, to: &mut [u8], offset: &mut usize, wire: W) {
        let val: u8 = if *self {
            wire.bool_true()
        } else {
            wire.bool_false()
        };
        val.serialize_to(to, offset, wire);
    }

    /// Only the two bytes the dictionary names, as F Prime's own deserializer: anything
    /// else is a corrupted value, not a `true`.
    fn deserialize_from<W: WireFormat>(from: &[u8], offset: &mut usize, wire: W) -> Self {
        let byte = u8::deserialize_from(from, offset, wire);
        if byte == wire.bool_true() {
            true
        } else if byte == wire.bool_false() {
            false
        } else {
            crate::panic(crate::PanicCode::InvalidBool)
        }
    }
}
