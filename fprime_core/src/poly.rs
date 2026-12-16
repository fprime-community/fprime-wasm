use crate::{PanicCode, Serializable, WireFormat, abi, panic, put_i32};

/// Size of the largest serialized PolyDb value, `FPRIME_POLY_VALUE_MAX_SIZE`: an `i32` type tag
/// followed by up to 8 value bytes.
pub const VALUE_MAX_SIZE: usize = 12;

/// Bytes of the type tag leading a serialized value.
const TAG_SIZE: usize = 4;

const STATUS_OK: i32 = 0;
const STATUS_STALE: i32 = 2;

/// A type the PolyDb can hold: a value is its `FprimePolyType` tag, then the value serialized.
pub trait PolyType: Serializable {
    /// The type's `FprimePolyType` tag, already big-endian: serialized when the sequence is
    /// compiled, so it costs a constant, not a byte swap.
    const TAG: [u8; TAG_SIZE];
}

/// `kind` as an `FprimePolyType` tag on the wire.
const fn tag(kind: i32) -> [u8; TAG_SIZE] {
    let mut bytes = [0; TAG_SIZE];
    put_i32(&mut bytes, 0, kind);
    bytes
}

macro_rules! poly_type {
    ($($ty:ty = $kind:literal),* $(,)?) => {
        $(impl PolyType for $ty {
            const TAG: [u8; TAG_SIZE] = tag($kind);
        })*
    };
}

poly_type!(
    u8 = 1,
    i8 = 2,
    u16 = 3,
    i16 = 4,
    u32 = 5,
    i32 = 6,
    u64 = 7,
    i64 = 8,
    f32 = 9,
    f64 = 10,
    bool = 11,
);

/// Why [`try_read`] could not read a PolyDb entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolyReadError {
    /// The measurement is stale
    Stale,
    /// The measurement failed
    Failed,
    /// The entry holds a different type than the one read
    WrongType,
}

/// What [`read`] fails the sequence with.
impl From<PolyReadError> for PanicCode {
    fn from(error: PolyReadError) -> Self {
        match error {
            PolyReadError::Stale => PanicCode::PolyMeasurementStale,
            PolyReadError::Failed => PanicCode::PolyMeasurementFailed,
            PolyReadError::WrongType => PanicCode::TypeConversionFailed,
        }
    }
}

/// Read entry `id` into `time_buf` and `value_buf`, and check it holds a good measurement
/// tagged `tag`.
fn try_read_tagged(
    id: i64,
    tag: [u8; TAG_SIZE],
    time_buf: &mut [u8],
    value_buf: &mut [u8; VALUE_MAX_SIZE],
) -> Result<(), PolyReadError> {
    let status = unsafe {
        abi::poly_read(
            id,
            time_buf.as_ptr() as u32,
            time_buf.len() as u32,
            value_buf.as_ptr() as u32,
            VALUE_MAX_SIZE as u32,
        )
    };

    match status {
        STATUS_OK => {}
        STATUS_STALE => return Err(PolyReadError::Stale),
        _ => return Err(PolyReadError::Failed),
    }

    if value_buf[..TAG_SIZE] != tag {
        return Err(PolyReadError::WrongType);
    }

    Ok(())
}

/// [`try_read_tagged`], failing the sequence on any error. Shared by every [`read`], so each
/// type adds only its deserialize.
#[inline(never)]
fn read_tagged(
    id: i64,
    tag: [u8; TAG_SIZE],
    time_buf: &mut [u8],
    value_buf: &mut [u8; VALUE_MAX_SIZE],
) {
    if let Err(error) = try_read_tagged(id, tag, time_buf, value_buf) {
        panic(error.into())
    }
}

/// Read entry `id` as a `T`, leaving its update time, a serialized `Fw::Time`, in `time_buf`.
///
/// The sequence fails if the entry is stale, has never been written, or holds another type.
pub fn read<T: PolyType>(
    id: i64,
    time_buf: &mut [u8],
    value_buf: &mut [u8; VALUE_MAX_SIZE],
    wire: impl WireFormat,
) -> T {
    read_tagged(id, T::TAG, time_buf, value_buf);

    let mut offset = TAG_SIZE;
    T::deserialize_from(value_buf, &mut offset, wire)
}

/// Read entry `id` as a `T`, as [`read`], but return why it could not be read rather than
/// failing the sequence.
///
/// An entry that has never been written still fails the sequence: the sequencer ends it
/// before `poly_read` returns.
pub fn try_read<T: PolyType>(
    id: i64,
    time_buf: &mut [u8],
    value_buf: &mut [u8; VALUE_MAX_SIZE],
    wire: impl WireFormat,
) -> Result<T, PolyReadError> {
    try_read_tagged(id, T::TAG, time_buf, value_buf)?;

    let mut offset = TAG_SIZE;
    Ok(T::deserialize_from(value_buf, &mut offset, wire))
}

/// Tag the `len` value bytes already serialized after the tag in `value_buf` and write them to
/// entry `id`. Shared by every [`write()`], so each type adds only its serialize.
#[inline(never)]
fn write_tagged(
    id: i64,
    tag: [u8; TAG_SIZE],
    time_buf: &[u8],
    value_buf: &mut [u8; VALUE_MAX_SIZE],
    len: usize,
) {
    value_buf[..TAG_SIZE].copy_from_slice(&tag);

    unsafe {
        abi::poly_write(
            id,
            STATUS_OK,
            time_buf.as_ptr() as u32,
            time_buf.len() as u32,
            value_buf.as_ptr() as u32,
            len as u32,
        )
    }
}

/// Write `value` to entry `id` as a good measurement taken at `time_buf`, a serialized `Fw::Time`.
///
/// Only the tag and the value's own bytes are passed, so a `u8` is 5 bytes, not
/// [`VALUE_MAX_SIZE`]. `value_buf` is where they are assembled.
pub fn write<T: PolyType>(
    value: &T,
    id: i64,
    time_buf: &[u8],
    value_buf: &mut [u8; VALUE_MAX_SIZE],
    wire: impl WireFormat,
) {
    let mut len = TAG_SIZE;
    value.serialize_to(value_buf, &mut len, wire);
    write_tagged(id, T::TAG, time_buf, value_buf, len);
}
