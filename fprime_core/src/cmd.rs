use crate::{PanicCode, abi, panic};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FailMode {
    /// Allow command responses to "bubble" up to the caller.
    /// The caller may choose to ignore the status
    Permissive,

    /// Check every command response. Panic if a command response is not `OK`
    Checked,
}

static mut CMD_MODE_CHECKED: FailMode = FailMode::Checked;

pub fn set_fail_mode(mode: FailMode) {
    unsafe {
        CMD_MODE_CHECKED = mode;
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(i32)]
pub enum CmdResponse {
    /// Command successfully executed
    Ok = 0,

    /// Invalid opcode dispatched
    InvalidOpcode = 1,

    /// Command failed validation
    ValidationError = 2,

    /// Command failed to deserialize
    FormatError = 3,

    /// Command had execution error
    ExecutionError = 4,

    /// Component busy
    Busy = 5,

    /// Command tracking was cleared before the command completed
    Cleared = 6,

    /// Command was dispatched but the response tracking failed, indicating unknown state
    DispatchedUntracked = 7,
}

impl TryFrom<i32> for CmdResponse {
    type Error = ();

    /// The response a host status names, or an error for a status `Fw::CmdResponse` does
    /// not define.
    fn try_from(status: i32) -> Result<CmdResponse, ()> {
        Ok(match status {
            0 => CmdResponse::Ok,
            1 => CmdResponse::InvalidOpcode,
            2 => CmdResponse::ValidationError,
            3 => CmdResponse::FormatError,
            4 => CmdResponse::ExecutionError,
            5 => CmdResponse::Busy,
            6 => CmdResponse::Cleared,
            7 => CmdResponse::DispatchedUntracked,
            _ => return Err(()),
        })
    }
}

impl CmdResponse {
    pub fn check(&self) {
        match self {
            CmdResponse::Ok => {}
            _ => panic(PanicCode::CmdFailed),
        }
    }
}

/// Dispatch a command given a Fw::ComBuffer
/// This command should be run synchronously and return the response
/// once the command has finished.
///
/// Note: This function should not be explicit called as an incorrect buffer
/// will result in a format response from the F Prime command dispatcher.
/// The safe auto-coded dictionary should be used instead of this.
///
/// The com_buffer should be formatted with this struct:
/// struct CmdComBuffer {
///     opcode: FwOpcodeType,
///     args: []args
/// }
///
/// # Arguments
///
/// * `com_buffer`: Fw::ComBuffer encoded F Prime command
///
/// returns: the command's `Fw::CmdResponse`.
///
/// Under [`FailMode::Checked`] that is always `Ok`: any other status panics with
/// [`PanicCode::CmdFailed`], whether or not it names a response. Under
/// [`FailMode::Permissive`] a status that names none panics with
/// [`PanicCode::InvalidStatus`], as there is no response to hand the caller.
pub unsafe fn command(com_buffer: &[u8]) -> CmdResponse {
    let status = unsafe { abi::cmd(com_buffer.as_ptr() as u32, com_buffer.len() as u32) };
    if unsafe { CMD_MODE_CHECKED == FailMode::Checked } {
        // Compared as the host gave it, so nothing has to be a `CmdResponse` to fail here.
        if status != CmdResponse::Ok as i32 {
            panic(PanicCode::CmdFailed);
        }
        return CmdResponse::Ok;
    }

    let Ok(response) = CmdResponse::try_from(status) else {
        panic(PanicCode::InvalidStatus)
    };
    response
}
