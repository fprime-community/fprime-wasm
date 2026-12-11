use crate::{String, abi};
use core::fmt::{self, Arguments};

#[macro_export]
macro_rules! format {
    ($size:expr, $($arg:tt)+) => {
        $crate::String::<$size, _>::format(format_args!($($arg)+)).unwrap()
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

/// Writes into a `String` until something does not fit, keeps what of it does, and writes
/// nothing after that.
///
/// Stopping matters: `core::fmt` writes a message in pieces, and a later, shorter piece could
/// still fit after one that did not. Writing it would drop text from the middle of the
/// message, so the event would read as whole but say something else.
struct Truncating<'a, const N: usize> {
    out: &'a mut String<N, u32>,
    /// Set at the cut. The error returned there asks the formatting to stop, but a `Display`
    /// that ignores it would carry on writing; this is what refuses the rest.
    cut: bool,
}

impl<const N: usize> fmt::Write for Truncating<'_, N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if self.cut {
            return Err(fmt::Error);
        }

        let room = N - self.out.len();
        if s.len() <= room {
            // Cannot fail: it fits
            let _ = self.out.push_str(s);
            return Ok(());
        }

        let mut n = room;
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        // Cannot fail: `n` bytes fit
        let _ = self.out.push_str(&s[..n]);
        self.cut = true;
        Err(fmt::Error)
    }
}

/// Emit `args` as an event, cut to the message buffer rather than panicking: the event is
/// then the message's longest prefix that fits, ending on a whole character.
#[inline]
pub fn messagef_impl(severity: EventSeverity, args: Arguments<'_>) {
    let mut s = String::<120, u32>::new();
    // An error only means the message was cut.
    let mut writer = Truncating {
        out: &mut s,
        cut: false,
    };
    let _ = fmt::Write::write_fmt(&mut writer, args);
    message(severity, &s)
}
