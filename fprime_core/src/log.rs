use crate::{String, abi};
use core::fmt::Arguments;

/// Format into a `String` of capacity `$size`, cut to what fits; see [`String::format`].
#[macro_export]
macro_rules! format {
    ($size:expr, $($arg:tt)+) => {
        $crate::String::<$size, _>::format(format_args!($($arg)+))
    };
}

/// Format into a `String` of capacity `$size`, or an error if the text is longer; see
/// [`String::try_format`].
#[macro_export]
macro_rules! try_format {
    ($size:expr, $($arg:tt)+) => {
        $crate::String::<$size, _>::try_format(format_args!($($arg)+))
    };
}

#[derive(Copy, Clone, Debug)]
#[repr(i32)]
pub enum EventSeverity {
    WarningHi = 2,
    WarningLow = 3,
    ActivityHigh = 5,
    ActivityLo = 6,
    Diagnostic = 7,
}

/// Emit a message via the F Prime event system
///
/// # Arguments
///
/// * `msg`: message string to emit via F Prime event
///
/// returns: ()
pub fn message(severity: EventSeverity, msg: &str) {
    let ptr = msg.as_ptr() as u32;
    let len = msg.len() as u32;
    unsafe { abi::event(severity as i32, ptr, len) }
}

#[macro_export]
macro_rules! messagef {
    ($sev:ident, $($arg:tt)+) => {
        fprime_core::messagef_impl(EventSeverity::$sev, format_args!($($arg)+));
    };
}

/// Emit `args` as an event, cut to the message buffer rather than panicking: the event is
/// then the message's longest prefix that fits, ending on a whole character.
#[inline]
pub fn messagef_impl(severity: EventSeverity, args: Arguments<'_>) {
    // In place, not `String::format`: returning the string by value costs a `memcpy`, which
    // is hundreds of bytes of `.wasm`.
    let mut s = String::<120, u32>::new();
    s.push_fmt(args);
    message(severity, &s)
}
