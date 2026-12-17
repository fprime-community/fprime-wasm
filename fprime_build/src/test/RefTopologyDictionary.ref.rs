#[allow(unused_imports)]
use fprime_core::*;
const __SCRATCH_SIZE: usize = 246usize;
static mut __SCRATCH: [u8; __SCRATCH_SIZE] = [0x0; __SCRATCH_SIZE];
const __TIME_SIZE: usize = crate::Dict::Fw::TimeValue::SIZE;
static mut __TIME: [u8; __TIME_SIZE] = [0; __TIME_SIZE];
pub type String<const N: usize> = fprime_core::String<N, crate::Dict::FwSizeStoreType>;
/// How this dictionary's F Prime serializes what its configuration decides without
/// changing sizes, today a `bool`: what every `Serializable` call takes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wire;
impl fprime_core::WireFormat for Wire {
    #[inline(always)]
    fn bool_true(self) -> u8 {
        crate::Dict::FW_SERIALIZE_TRUE_VALUE as u8
    }
    #[inline(always)]
    fn bool_false(self) -> u8 {
        crate::Dict::FW_SERIALIZE_FALSE_VALUE as u8
    }
}
#[doc(hidden)]
pub use Wire as __fprime_serial_needs_the_sequence_crate_glob_import;
pub fn now() -> crate::Dict::Fw::TimeValue {
    use fprime_core::Serializable;
    let mut buf: [u8; crate::Dict::Fw::TimeValue::SIZE] = [0; crate::Dict::Fw::TimeValue::SIZE];
    unsafe {
        fprime_core::time::time_read(&mut buf);
    }
    crate::Dict::Fw::TimeValue::deserialize(&buf, crate::Wire)
}
impl PartialOrd for crate::Dict::Fw::TimeValue {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        if self.timeBase != other.timeBase {
            fprime_core::panic(fprime_core::PanicCode::TimeBaseIncomparable);
        } else if self.timeContext != other.timeContext {
            fprime_core::panic(fprime_core::PanicCode::TimeContextIncomparable);
        }
        match self.seconds.partial_cmp(&other.seconds) {
            Some(core::cmp::Ordering::Equal) => {}
            ord => return ord,
        }
        self.useconds.partial_cmp(&other.useconds)
    }
}
pub mod Dict {
    #[allow(unused_imports)]
    use fprime_core::*;
    /// The id type.
    pub type FwIdType = u32;
    /// The type of a command opcode
    pub type FwOpcodeType = crate::Dict::FwIdType;
    /// The unsigned type of larger sizes internal to the software.
    pub type FwSizeType = crate::Dict::PlatformSizeType;
    /// The type used to serialize a time context value
    pub type FwTimeContextStoreType = u8;
    /// The unsigned type of larger sizes internal to the software.
    pub type PlatformSizeType = u64;
    /// Time base for a time stamp
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
    #[repr(u16)]
    pub enum TimeBase {
        TB_NONE = 0,
        TB_PROC_TIME = 1,
        TB_WORKSTATION_TIME = 2,
        TB_SC_TIME = 3,
    }
    /// The type used to serialize a size value
    pub type FwSizeStoreType = u16;
    /// Value encoded during serialization for boolean true
    pub const FW_SERIALIZE_TRUE_VALUE: u64 = 0xFF;
    /// Value encoded during serialization for boolean false
    pub const FW_SERIALIZE_FALSE_VALUE: u64 = 0x0;
    pub mod Fw {
        #[allow(unused_imports)]
        use fprime_core::*;
        /// The status of a command
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
        #[repr(u8)]
        pub enum CmdResponse {
            OK = 0,
            INVALID_OPCODE = 1,
            VALIDATION_ERROR = 2,
            FORMAT_ERROR = 3,
            EXECUTION_ERROR = 4,
            BUSY = 5,
        }
        /// Enabled or not
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
        #[repr(u8)]
        pub enum Enabled {
            DISABLED = 0,
            ENABLED = 1,
        }
        /// A time stamp
        #[derive(Clone, Debug, PartialEq, Serializable)]
        pub struct TimeValue {
            pub timeBase: crate::Dict::TimeBase,
            pub timeContext: crate::Dict::FwTimeContextStoreType,
            pub seconds: u32,
            pub useconds: u32,
        }
        pub mod DpCfg {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Data product processing type
            #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
            #[repr(u8)]
            pub enum ProcType {
                PROC_TYPE_NONE = 0,
                PROC_TYPE_ZLIB_DEFLATE = 1,
                PROC_TYPE_ONE = 2,
                PROC_TYPE_TWO = 4,
            }
        }
    }
    pub mod Ref {
        #[allow(unused_imports)]
        use fprime_core::*;
        /// An alias of a scalar
        pub type AliasedU32 = u32;
        /// An enumeration with an i32 representation
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
        #[repr(i32)]
        pub enum Choice {
            ONE = 0,
            TWO = 1,
            RED = 2,
            BLUE = 3,
        }
        /// A structure of enumerations
        #[derive(Clone, Debug, PartialEq, Serializable)]
        pub struct ChoicePair {
            pub firstChoice: crate::Dict::Ref::Choice,
            pub secondChoice: crate::Dict::Ref::Choice,
        }
        /// A structure with a nested array, a nested structure and a member array
        #[derive(Clone, Debug, PartialEq, Serializable)]
        pub struct ChoiceSlurry {
            pub tooManyChoices: crate::Dict::Ref::TooManyChoices,
            pub separateChoice: crate::Dict::Ref::Choice,
            pub choicePair: crate::Dict::Ref::ChoicePair,
            pub choiceAsMemberArray: [u8; 2],
        }
        /// An array of enumerations
        pub type ManyChoices = [crate::Dict::Ref::Choice; 2];
        /// Every scalar width in one structure
        #[derive(Clone, Debug, PartialEq, Serializable)]
        pub struct ScalarStruct {
            pub i8: i8,
            pub i16: i16,
            pub i32: i32,
            pub i64: i64,
            pub u8: u8,
            pub u16: u16,
            pub u32: u32,
            pub u64: u64,
            pub f32: f32,
            pub f64: f64,
        }
        /// An array of arrays
        pub type TooManyChoices = [crate::Dict::Ref::ManyChoices; 2];
        /// An enumeration wide enough to need an i64 on the wire
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
        #[repr(i64)]
        pub enum WideChoice {
            WIDE_LOW = -4294967296,
            WIDE_ZERO = 0,
            WIDE_HIGH = 4294967296,
        }
        /// An integer constant
        pub const dimension: u32 = 3;
        pub mod DpDemo {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// An array of booleans
            pub type BooleanArray = [bool; 2];
            /// A colour
            #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
            #[repr(i32)]
            pub enum ColorEnum {
                RED = 0,
                GREEN = 1,
                BLUE = 2,
            }
            /// A structure with a string member
            #[derive(Clone, Debug, PartialEq, Serializable)]
            pub struct ColorInfoStruct {
                pub color: crate::Dict::Ref::DpDemo::ColorEnum,
                pub name: crate::String<40>,
            }
            /// How a data product is requested
            #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
            #[repr(i32)]
            pub enum DpReqType {
                IMMEDIATE = 0,
                ASYNC = 1,
            }
            /// An array of enumerations
            pub type EnumArray = [crate::Dict::Ref::DpDemo::ColorEnum; 3];
            /// An array of floats
            pub type F32Array = [f32; 3];
            /// An array of strings
            pub type StringArray = [crate::String<80>; 2];
            /// An array of scalars
            pub type U32Array = [u32; 5];
            /// Another integer constant
            pub const stringSize: u32 = 80;
        }
        pub mod SignalGen {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Declared a second time, so a bare constant only resolves via its receiver
            #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
            #[repr(i32)]
            pub enum DpReqType {
                IMMEDIATE = 0,
                ASYNC = 1,
            }
        }
    }
    pub mod Svc {
        #[allow(unused_imports)]
        use fprime_core::*;
        pub mod EventManager {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Enabled or not, with the opposite ordering to Fw.Enabled
            #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
            #[repr(u8)]
            pub enum Enabled {
                ENABLED = 0,
                DISABLED = 1,
            }
            /// Severity of an event filter
            #[derive(Clone, Copy, Debug, Eq, PartialEq, Serializable)]
            #[repr(u8)]
            pub enum FilterSeverity {
                WARNING_HI = 0,
                WARNING_LO = 1,
                COMMAND = 2,
                ACTIVITY_HI = 3,
                ACTIVITY_LO = 4,
                DIAGNOSTIC = 5,
            }
        }
        pub mod Fpy {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// A string constant
            pub const DEFAULT_SEQ_BASE_DIR: &'static str = "/seq";
        }
    }
}
pub mod Cmd {
    #[allow(unused_imports)]
    use fprime_core::*;
    #[allow(unused_imports)]
    use super::Dict::FwOpcodeType;
    #[allow(unused_imports)]
    use super::{__SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
    pub mod Ref {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
        /// An instance of `Ref.DpDemo`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct DpDemo {
            pub base_id: crate::Dict::FwIdType,
        }
        impl DpDemo {
            /// Select a colour
            ///
            ///  * `color`
            #[fprime_command(offset = 0x0)]
            pub fn SelectColor(
                &self,
                color: crate::Dict::Ref::DpDemo::ColorEnum,
            ) -> fprime_core::CmdResponse {}
            /// Request a data product
            ///
            ///  * `reqType`
            ///  * `priority`
            ///  * `proc`
            #[fprime_command(offset = 0x1)]
            pub fn Dp(
                &self,
                reqType: crate::Dict::Ref::DpDemo::DpReqType,
                priority: u32,
                proc: crate::Dict::Fw::DpCfg::ProcType,
            ) -> fprime_core::CmdResponse {}
        }
        /// An instance of `Ref.RecvBuff`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct RecvBuff {
            pub base_id: crate::Dict::FwIdType,
        }
        impl RecvBuff {}
        /// An instance of `Ref.SignalGen`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct SignalGen {
            pub base_id: crate::Dict::FwIdType,
        }
        impl SignalGen {
            /// Request a data product from the signal generator
            ///
            ///  * `reqType`
            ///  * `records`
            ///  * `priority`
            #[fprime_command(offset = 0x3)]
            pub fn Dp(
                &self,
                reqType: crate::Dict::Ref::SignalGen::DpReqType,
                records: u32,
                priority: u32,
            ) -> fprime_core::CmdResponse {}
        }
        /// An instance of `Ref.TypeDemo`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct TypeDemo {
            pub base_id: crate::Dict::FwIdType,
        }
        impl TypeDemo {
            /// A single enumeration
            ///
            ///  * `choice`
            #[fprime_command(offset = 0x0)]
            pub fn CHOICE(
                &self,
                choice: crate::Dict::Ref::Choice,
            ) -> fprime_core::CmdResponse {}
            /// An array of enumerations
            ///
            ///  * `choices`
            #[fprime_command(offset = 0x3)]
            pub fn CHOICES(
                &self,
                choices: crate::Dict::Ref::ManyChoices,
            ) -> fprime_core::CmdResponse {}
            /// A structure of enumerations
            ///
            ///  * `choices`
            #[fprime_command(offset = 0xB)]
            pub fn CHOICE_PAIR(
                &self,
                choices: crate::Dict::Ref::ChoicePair,
            ) -> fprime_core::CmdResponse {}
            /// A structure with scalars either side of it
            ///
            ///  * `repeat`
            ///  * `choices`
            ///  * `repeat_max`
            #[fprime_command(offset = 0xC)]
            pub fn CHOICE_PAIR_WITH_FRIENDS(
                &self,
                repeat: u8,
                choices: crate::Dict::Ref::ChoicePair,
                repeat_max: u8,
            ) -> fprime_core::CmdResponse {}
            /// A nested structure, the deepest shape in the dictionary
            ///
            ///  * `choices`
            #[fprime_command(offset = 0xF)]
            pub fn GLUTTON_OF_CHOICE(
                &self,
                choices: crate::Dict::Ref::ChoiceSlurry,
            ) -> fprime_core::CmdResponse {}
            /// Every scalar width, inside a structure
            ///
            ///  * `scalar_input`
            #[fprime_command(offset = 0x15)]
            pub fn SEND_SCALARS(
                &self,
                scalar_input: crate::Dict::Ref::ScalarStruct,
            ) -> fprime_core::CmdResponse {}
            /// Every integer width as a separate argument
            ///
            ///  * `a`
            ///  * `b`
            ///  * `c`
            ///  * `d`
            ///  * `e`
            ///  * `f`
            ///  * `g`
            ///  * `h`
            #[fprime_command(offset = 0x16)]
            pub fn SEND_INTS(
                &self,
                a: u8,
                b: i8,
                c: u16,
                d: i16,
                e: u32,
                f: i32,
                g: u64,
                h: i64,
            ) -> fprime_core::CmdResponse {}
            /// Both float widths
            ///
            ///  * `single`
            ///  * `double`
            #[fprime_command(offset = 0x17)]
            pub fn SEND_FLOATS(
                &self,
                single: f32,
                double: f64,
            ) -> fprime_core::CmdResponse {}
            /// A boolean argument
            ///
            ///  * `flag`
            #[fprime_command(offset = 0x18)]
            pub fn SEND_BOOL(&self, flag: bool) -> fprime_core::CmdResponse {}
            /// An argument whose type is an alias
            ///
            ///  * `aliased`
            #[fprime_command(offset = 0x19)]
            pub fn SEND_ALIAS(
                &self,
                aliased: crate::Dict::Ref::AliasedU32,
            ) -> fprime_core::CmdResponse {}
            /// An enumeration that needs an i64 on the wire
            ///
            ///  * `choice`
            #[fprime_command(offset = 0x1A)]
            pub fn SEND_WIDE_CHOICE(
                &self,
                choice: crate::Dict::Ref::WideChoice,
            ) -> fprime_core::CmdResponse {}
            /// A string short enough to make truncation easy to hit
            ///
            ///  * `tiny`
            #[fprime_command(offset = 0x1B)]
            pub fn SEND_TINY_STRING(
                &self,
                tiny: crate::String<8>,
            ) -> fprime_core::CmdResponse {}
            /// An array of arrays
            ///
            ///  * `choices`
            #[fprime_command(offset = 0x1C)]
            pub fn SEND_2D(
                &self,
                choices: crate::Dict::Ref::TooManyChoices,
            ) -> fprime_core::CmdResponse {}
            /// An array of scalars
            ///
            ///  * `values`
            #[fprime_command(offset = 0x1D)]
            pub fn SEND_U32_ARRAY(
                &self,
                values: crate::Dict::Ref::DpDemo::U32Array,
            ) -> fprime_core::CmdResponse {}
            /// An array of booleans
            ///
            ///  * `flags`
            #[fprime_command(offset = 0x1E)]
            pub fn SEND_BOOL_ARRAY(
                &self,
                flags: crate::Dict::Ref::DpDemo::BooleanArray,
            ) -> fprime_core::CmdResponse {}
            /// An array of floats
            ///
            ///  * `values`
            #[fprime_command(offset = 0x1F)]
            pub fn SEND_FLOAT_ARRAY(
                &self,
                values: crate::Dict::Ref::DpDemo::F32Array,
            ) -> fprime_core::CmdResponse {}
            /// An array of enumerations of a different width
            ///
            ///  * `colors`
            #[fprime_command(offset = 0x20)]
            pub fn SEND_COLOR_ARRAY(
                &self,
                colors: crate::Dict::Ref::DpDemo::EnumArray,
            ) -> fprime_core::CmdResponse {}
            /// An array of strings, which cannot be encoded at compile time
            ///
            ///  * `names`
            #[fprime_command(offset = 0x21)]
            pub fn SEND_NAMES(
                &self,
                r#names: crate::Dict::Ref::DpDemo::StringArray,
            ) -> fprime_core::CmdResponse {}
            /// A structure with a string member, which cannot be encoded at compile time
            ///
            ///  * `info`
            #[fprime_command(offset = 0x22)]
            pub fn SEND_COLOR_INFO(
                &self,
                info: crate::Dict::Ref::DpDemo::ColorInfoStruct,
            ) -> fprime_core::CmdResponse {}
        }
    }
    pub mod Svc {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
        /// An instance of `Svc.CommandDispatcher`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct CommandDispatcher {
            pub base_id: crate::Dict::FwIdType,
        }
        impl CommandDispatcher {
            /// No-op command
            #[fprime_command(offset = 0x0)]
            pub fn CMD_NO_OP(&self) -> fprime_core::CmdResponse {}
            /// No-op command with a string argument
            ///
            ///  * `arg1`
            #[fprime_command(offset = 0x1)]
            pub fn CMD_NO_OP_STRING(
                &self,
                arg1: crate::String<40>,
            ) -> fprime_core::CmdResponse {}
            /// A command with a signed, a float and an unsigned argument
            ///
            ///  * `arg1`
            ///  * `arg2`
            ///  * `arg3`
            #[fprime_command(offset = 0x2)]
            pub fn CMD_TEST_CMD_1(
                &self,
                arg1: i32,
                arg2: f32,
                arg3: u8,
            ) -> fprime_core::CmdResponse {}
        }
        /// An instance of `Svc.EventManager`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EventManager {
            pub base_id: crate::Dict::FwIdType,
        }
        impl EventManager {
            /// Set the event filter
            ///
            ///  * `filterLevel`
            ///  * `filterEnabled`
            #[fprime_command(offset = 0x0)]
            pub fn SET_EVENT_FILTER(
                &self,
                filterLevel: crate::Dict::Svc::EventManager::FilterSeverity,
                filterEnabled: crate::Dict::Svc::EventManager::Enabled,
            ) -> fprime_core::CmdResponse {}
        }
        /// An instance of `Svc.Health`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Health {
            pub base_id: crate::Dict::FwIdType,
        }
        impl Health {
            /// Enable or disable pinging of one entry
            ///
            ///  * `entry`
            ///  * `enable`
            #[fprime_command(offset = 0x1)]
            pub fn HLTH_PING_ENABLE(
                &self,
                entry: crate::String<40>,
                enable: crate::Dict::Fw::Enabled,
            ) -> fprime_core::CmdResponse {}
        }
        /// An instance of `Svc.WasmSequencer`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct WasmSequencer {
            pub base_id: crate::Dict::FwIdType,
        }
        impl WasmSequencer {
            /// Load a sequence
            ///
            ///  * `fileName`
            #[fprime_command(offset = 0x2)]
            pub fn LOAD(
                &self,
                fileName: crate::String<240>,
            ) -> fprime_core::CmdResponse {}
            /// Pauses the execution of the sequencer, just before it is about to start spinning.
            /// This simply pends a pause flag that will be taken before the sequence engine starts
            /// up again.
            ///
            /// This command completes immediately
            #[fprime_command(offset = 0x5)]
            pub fn PAUSE(&self) -> fprime_core::CmdResponse {}
            /// Resume the sequence from a paused state
            #[fprime_command(offset = 0x6)]
            pub fn CONTINUE(&self) -> fprime_core::CmdResponse {}
        }
        impl WasmSequencer {
            /// Every instance in the topology, as the topology's own constants.
            pub const INSTANCES: [Self; 2] = [
                crate::Cmd::Ref.wasmSeq,
                crate::Cmd::Ref.wasmSeq2,
            ];
            /// The engine running this sequence, or `None` when it is not one of
            /// [`Self::INSTANCES`] — a module built against a different topology.
            pub fn try_current() -> Option<Self> {
                let base_id = fprime_core::engine_base_id();
                Self::INSTANCES
                    .into_iter()
                    .find(|instance| instance.base_id as u64 == base_id)
            }
            /// The engine running this sequence.
            ///
            /// Fails the sequence with `PanicCode::UnknownEngine` if it is not one of
            /// [`Self::INSTANCES`].
            pub fn current() -> Self {
                match Self::try_current() {
                    Some(engine) => engine,
                    None => fprime_core::panic(fprime_core::PanicCode::UnknownEngine),
                }
            }
        }
    }
    pub struct CdhCore_Instances {
        /// `CdhCore.cmdDisp`, an instance of `Svc.CommandDispatcher`.
        pub cmdDisp: crate::Cmd::Svc::CommandDispatcher,
        /// `CdhCore.events`, an instance of `Svc.EventManager`.
        pub events: crate::Cmd::Svc::EventManager,
        /// `CdhCore.health`, an instance of `Svc.Health`.
        pub health: crate::Cmd::Svc::Health,
    }
    pub struct Ref_Instances {
        /// `Ref.SG1`, an instance of `Ref.SignalGen`.
        pub SG1: crate::Cmd::Ref::SignalGen,
        /// `Ref.dpDemo`, an instance of `Ref.DpDemo`.
        pub dpDemo: crate::Cmd::Ref::DpDemo,
        /// `Ref.recvBuffComp`, an instance of `Ref.RecvBuff`.
        pub recvBuffComp: crate::Cmd::Ref::RecvBuff,
        /// `Ref.typeDemo`, an instance of `Ref.TypeDemo`.
        pub typeDemo: crate::Cmd::Ref::TypeDemo,
        /// `Ref.wasmSeq`, an instance of `Svc.WasmSequencer`.
        pub wasmSeq: crate::Cmd::Svc::WasmSequencer,
        /// `Ref.wasmSeq2`, an instance of `Svc.WasmSequencer`.
        pub wasmSeq2: crate::Cmd::Svc::WasmSequencer,
    }
    pub const CdhCore: CdhCore_Instances = CdhCore_Instances {
        cmdDisp: crate::Cmd::Svc::CommandDispatcher {
            base_id: 0x1000000,
        },
        events: crate::Cmd::Svc::EventManager {
            base_id: 0x1001000,
        },
        health: crate::Cmd::Svc::Health {
            base_id: 0x1002000,
        },
    };
    pub const Ref: Ref_Instances = Ref_Instances {
        SG1: crate::Cmd::Ref::SignalGen {
            base_id: 0x10011000,
        },
        dpDemo: crate::Cmd::Ref::DpDemo {
            base_id: 0xA10,
        },
        recvBuffComp: crate::Cmd::Ref::RecvBuff {
            base_id: 0x10022000,
        },
        typeDemo: crate::Cmd::Ref::TypeDemo {
            base_id: 0x10005000,
        },
        wasmSeq: crate::Cmd::Svc::WasmSequencer {
            base_id: 0x10007000,
        },
        wasmSeq2: crate::Cmd::Svc::WasmSequencer {
            base_id: 0x10008000,
        },
    };
}
pub mod Tlm {
    #[allow(unused_imports)]
    use fprime_core::*;
    #[allow(unused_imports)]
    use super::Dict::FwOpcodeType;
    #[allow(unused_imports)]
    use super::{__SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
    pub mod Ref {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
        /// An instance of `Ref.DpDemo`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct DpDemo {
            pub base_id: crate::Dict::FwIdType,
        }
        impl DpDemo {}
        /// An instance of `Ref.RecvBuff`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct RecvBuff {
            pub base_id: crate::Dict::FwIdType,
        }
        impl RecvBuff {}
        /// An instance of `Ref.SignalGen`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct SignalGen {
            pub base_id: crate::Dict::FwIdType,
        }
        impl SignalGen {}
        /// An instance of `Ref.TypeDemo`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct TypeDemo {
            pub base_id: crate::Dict::FwIdType,
        }
        impl TypeDemo {
            /// An enumeration channel
            #[fprime_telemetry(offset = 0x0)]
            pub fn ChoiceCh(
                &self,
            ) -> (crate::Dict::Ref::Choice, crate::Dict::Fw::TimeValue) {}
            /// An array channel
            #[fprime_telemetry(offset = 0x1)]
            pub fn ChoicesCh(
                &self,
            ) -> (crate::Dict::Ref::ManyChoices, crate::Dict::Fw::TimeValue) {}
            /// A string channel
            #[fprime_telemetry(offset = 0x2)]
            pub fn NameCh(&self) -> (crate::String<40>, crate::Dict::Fw::TimeValue) {}
            /// A structure channel
            #[fprime_telemetry(offset = 0x9)]
            pub fn ScalarStructCh(
                &self,
            ) -> (crate::Dict::Ref::ScalarStruct, crate::Dict::Fw::TimeValue) {}
            /// A u8 channel
            #[fprime_telemetry(offset = 0xA)]
            pub fn ScalarU8Ch(&self) -> (u8, crate::Dict::Fw::TimeValue) {}
            /// A u16 channel
            #[fprime_telemetry(offset = 0xB)]
            pub fn ScalarU16Ch(&self) -> (u16, crate::Dict::Fw::TimeValue) {}
            /// A u32 channel
            #[fprime_telemetry(offset = 0xC)]
            pub fn ScalarU32Ch(&self) -> (u32, crate::Dict::Fw::TimeValue) {}
            /// A u64 channel
            #[fprime_telemetry(offset = 0xD)]
            pub fn ScalarU64Ch(&self) -> (u64, crate::Dict::Fw::TimeValue) {}
            /// An i8 channel
            #[fprime_telemetry(offset = 0xE)]
            pub fn ScalarI8Ch(&self) -> (i8, crate::Dict::Fw::TimeValue) {}
            /// An i16 channel
            #[fprime_telemetry(offset = 0xF)]
            pub fn ScalarI16Ch(&self) -> (i16, crate::Dict::Fw::TimeValue) {}
            /// An i32 channel
            #[fprime_telemetry(offset = 0x10)]
            pub fn ScalarI32Ch(&self) -> (i32, crate::Dict::Fw::TimeValue) {}
            /// An i64 channel
            #[fprime_telemetry(offset = 0x11)]
            pub fn ScalarI64Ch(&self) -> (i64, crate::Dict::Fw::TimeValue) {}
            /// An f32 channel
            #[fprime_telemetry(offset = 0x12)]
            pub fn ScalarF32Ch(&self) -> (f32, crate::Dict::Fw::TimeValue) {}
            /// An f64 channel
            #[fprime_telemetry(offset = 0x13)]
            pub fn ScalarF64Ch(&self) -> (f64, crate::Dict::Fw::TimeValue) {}
        }
    }
    pub mod Svc {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
        /// An instance of `Svc.CommandDispatcher`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct CommandDispatcher {
            pub base_id: crate::Dict::FwIdType,
        }
        impl CommandDispatcher {
            /// Commands dispatched
            #[fprime_telemetry(offset = 0x0)]
            pub fn CommandsDispatched(&self) -> (u32, crate::Dict::Fw::TimeValue) {}
        }
        /// An instance of `Svc.EventManager`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EventManager {
            pub base_id: crate::Dict::FwIdType,
        }
        impl EventManager {
            /// Events dropped, typed through an alias chain
            #[fprime_telemetry(offset = 0x0)]
            pub fn EventsDropped(
                &self,
            ) -> (crate::Dict::FwSizeType, crate::Dict::Fw::TimeValue) {}
        }
        /// An instance of `Svc.Health`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Health {
            pub base_id: crate::Dict::FwIdType,
        }
        impl Health {}
        /// An instance of `Svc.WasmSequencer`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct WasmSequencer {
            pub base_id: crate::Dict::FwIdType,
        }
        impl WasmSequencer {
            /// Sequences successfully completed
            #[fprime_telemetry(offset = 0x2)]
            pub fn SequencesSucceeded(&self) -> (u64, crate::Dict::Fw::TimeValue) {}
            /// Sequences that failed to validate or execute
            #[fprime_telemetry(offset = 0x3)]
            pub fn SequencesFailed(&self) -> (u64, crate::Dict::Fw::TimeValue) {}
        }
        impl WasmSequencer {
            /// Every instance in the topology, as the topology's own constants.
            pub const INSTANCES: [Self; 2] = [
                crate::Tlm::Ref.wasmSeq,
                crate::Tlm::Ref.wasmSeq2,
            ];
            /// The engine running this sequence, or `None` when it is not one of
            /// [`Self::INSTANCES`] — a module built against a different topology.
            pub fn try_current() -> Option<Self> {
                let base_id = fprime_core::engine_base_id();
                Self::INSTANCES
                    .into_iter()
                    .find(|instance| instance.base_id as u64 == base_id)
            }
            /// The engine running this sequence.
            ///
            /// Fails the sequence with `PanicCode::UnknownEngine` if it is not one of
            /// [`Self::INSTANCES`].
            pub fn current() -> Self {
                match Self::try_current() {
                    Some(engine) => engine,
                    None => fprime_core::panic(fprime_core::PanicCode::UnknownEngine),
                }
            }
        }
    }
    pub struct CdhCore_Instances {
        /// `CdhCore.cmdDisp`, an instance of `Svc.CommandDispatcher`.
        pub cmdDisp: crate::Tlm::Svc::CommandDispatcher,
        /// `CdhCore.events`, an instance of `Svc.EventManager`.
        pub events: crate::Tlm::Svc::EventManager,
        /// `CdhCore.health`, an instance of `Svc.Health`.
        pub health: crate::Tlm::Svc::Health,
    }
    pub struct Ref_Instances {
        /// `Ref.SG1`, an instance of `Ref.SignalGen`.
        pub SG1: crate::Tlm::Ref::SignalGen,
        /// `Ref.dpDemo`, an instance of `Ref.DpDemo`.
        pub dpDemo: crate::Tlm::Ref::DpDemo,
        /// `Ref.recvBuffComp`, an instance of `Ref.RecvBuff`.
        pub recvBuffComp: crate::Tlm::Ref::RecvBuff,
        /// `Ref.typeDemo`, an instance of `Ref.TypeDemo`.
        pub typeDemo: crate::Tlm::Ref::TypeDemo,
        /// `Ref.wasmSeq`, an instance of `Svc.WasmSequencer`.
        pub wasmSeq: crate::Tlm::Svc::WasmSequencer,
        /// `Ref.wasmSeq2`, an instance of `Svc.WasmSequencer`.
        pub wasmSeq2: crate::Tlm::Svc::WasmSequencer,
    }
    pub const CdhCore: CdhCore_Instances = CdhCore_Instances {
        cmdDisp: crate::Tlm::Svc::CommandDispatcher {
            base_id: 0x1000000,
        },
        events: crate::Tlm::Svc::EventManager {
            base_id: 0x1001000,
        },
        health: crate::Tlm::Svc::Health {
            base_id: 0x1002000,
        },
    };
    pub const Ref: Ref_Instances = Ref_Instances {
        SG1: crate::Tlm::Ref::SignalGen {
            base_id: 0x10011000,
        },
        dpDemo: crate::Tlm::Ref::DpDemo {
            base_id: 0xA10,
        },
        recvBuffComp: crate::Tlm::Ref::RecvBuff {
            base_id: 0x10022000,
        },
        typeDemo: crate::Tlm::Ref::TypeDemo {
            base_id: 0x10005000,
        },
        wasmSeq: crate::Tlm::Svc::WasmSequencer {
            base_id: 0x10007000,
        },
        wasmSeq2: crate::Tlm::Svc::WasmSequencer {
            base_id: 0x10008000,
        },
    };
}
pub mod Prm {
    #[allow(unused_imports)]
    use fprime_core::*;
    #[allow(unused_imports)]
    use super::Dict::FwOpcodeType;
    #[allow(unused_imports)]
    use super::{__SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
    pub mod Ref {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
        /// An instance of `Ref.DpDemo`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct DpDemo {
            pub base_id: crate::Dict::FwIdType,
        }
        impl DpDemo {}
        /// An instance of `Ref.RecvBuff`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct RecvBuff {
            pub base_id: crate::Dict::FwIdType,
        }
        impl RecvBuff {
            /// A u32 parameter
            #[fprime_parameter(offset = 0x0)]
            pub fn parameter1(&self) -> u32 {}
        }
        /// An instance of `Ref.SignalGen`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct SignalGen {
            pub base_id: crate::Dict::FwIdType,
        }
        impl SignalGen {}
        /// An instance of `Ref.TypeDemo`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct TypeDemo {
            pub base_id: crate::Dict::FwIdType,
        }
        impl TypeDemo {
            /// An enumeration parameter
            #[fprime_parameter(offset = 0x0)]
            pub fn CHOICE_PRM(&self) -> crate::Dict::Ref::Choice {}
        }
    }
    pub mod Svc {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
        /// An instance of `Svc.CommandDispatcher`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct CommandDispatcher {
            pub base_id: crate::Dict::FwIdType,
        }
        impl CommandDispatcher {}
        /// An instance of `Svc.EventManager`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EventManager {
            pub base_id: crate::Dict::FwIdType,
        }
        impl EventManager {}
        /// An instance of `Svc.Health`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Health {
            pub base_id: crate::Dict::FwIdType,
        }
        impl Health {}
        /// An instance of `Svc.WasmSequencer`: its base ID, from which each item's ID is an offset.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct WasmSequencer {
            pub base_id: crate::Dict::FwIdType,
        }
        impl WasmSequencer {
            /// A u64 parameter
            #[fprime_parameter(offset = 0x1)]
            pub fn INSTRUCTION_FUEL(&self) -> u64 {}
        }
        impl WasmSequencer {
            /// Every instance in the topology, as the topology's own constants.
            pub const INSTANCES: [Self; 2] = [
                crate::Prm::Ref.wasmSeq,
                crate::Prm::Ref.wasmSeq2,
            ];
            /// The engine running this sequence, or `None` when it is not one of
            /// [`Self::INSTANCES`] — a module built against a different topology.
            pub fn try_current() -> Option<Self> {
                let base_id = fprime_core::engine_base_id();
                Self::INSTANCES
                    .into_iter()
                    .find(|instance| instance.base_id as u64 == base_id)
            }
            /// The engine running this sequence.
            ///
            /// Fails the sequence with `PanicCode::UnknownEngine` if it is not one of
            /// [`Self::INSTANCES`].
            pub fn current() -> Self {
                match Self::try_current() {
                    Some(engine) => engine,
                    None => fprime_core::panic(fprime_core::PanicCode::UnknownEngine),
                }
            }
        }
    }
    pub struct CdhCore_Instances {
        /// `CdhCore.cmdDisp`, an instance of `Svc.CommandDispatcher`.
        pub cmdDisp: crate::Prm::Svc::CommandDispatcher,
        /// `CdhCore.events`, an instance of `Svc.EventManager`.
        pub events: crate::Prm::Svc::EventManager,
        /// `CdhCore.health`, an instance of `Svc.Health`.
        pub health: crate::Prm::Svc::Health,
    }
    pub struct Ref_Instances {
        /// `Ref.SG1`, an instance of `Ref.SignalGen`.
        pub SG1: crate::Prm::Ref::SignalGen,
        /// `Ref.dpDemo`, an instance of `Ref.DpDemo`.
        pub dpDemo: crate::Prm::Ref::DpDemo,
        /// `Ref.recvBuffComp`, an instance of `Ref.RecvBuff`.
        pub recvBuffComp: crate::Prm::Ref::RecvBuff,
        /// `Ref.typeDemo`, an instance of `Ref.TypeDemo`.
        pub typeDemo: crate::Prm::Ref::TypeDemo,
        /// `Ref.wasmSeq`, an instance of `Svc.WasmSequencer`.
        pub wasmSeq: crate::Prm::Svc::WasmSequencer,
        /// `Ref.wasmSeq2`, an instance of `Svc.WasmSequencer`.
        pub wasmSeq2: crate::Prm::Svc::WasmSequencer,
    }
    pub const CdhCore: CdhCore_Instances = CdhCore_Instances {
        cmdDisp: crate::Prm::Svc::CommandDispatcher {
            base_id: 0x1000000,
        },
        events: crate::Prm::Svc::EventManager {
            base_id: 0x1001000,
        },
        health: crate::Prm::Svc::Health {
            base_id: 0x1002000,
        },
    };
    pub const Ref: Ref_Instances = Ref_Instances {
        SG1: crate::Prm::Ref::SignalGen {
            base_id: 0x10011000,
        },
        dpDemo: crate::Prm::Ref::DpDemo {
            base_id: 0xA10,
        },
        recvBuffComp: crate::Prm::Ref::RecvBuff {
            base_id: 0x10022000,
        },
        typeDemo: crate::Prm::Ref::TypeDemo {
            base_id: 0x10005000,
        },
        wasmSeq: crate::Prm::Svc::WasmSequencer {
            base_id: 0x10007000,
        },
        wasmSeq2: crate::Prm::Svc::WasmSequencer {
            base_id: 0x10008000,
        },
    };
}
pub mod Konst {
    #[allow(unused_imports)]
    use fprime_core::*;
    pub mod CdhCore {
        #[allow(unused_imports)]
        use fprime_core::*;
        pub mod cmdDisp {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CMD_NO_OP__size() -> usize {
                4
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CMD_NO_OP__encode<const N: usize>() -> [u8; N] {
                let mut __buf = [0u8; N];
                let __offset = put_u32(&mut __buf, 0, 16777216);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CMD_NO_OP_STRING__size(arg1: &str) -> usize {
                4 + str_len(arg1, 40, 2)
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CMD_NO_OP_STRING__encode<const N: usize>(
                arg1: &str,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 16777217);
                __offset = put_str(&mut __buf, __offset, arg1, 40, 2);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CMD_TEST_CMD_1__size(arg1: i32, arg2: f32, arg3: u8) -> usize {
                13
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CMD_TEST_CMD_1__encode<const N: usize>(
                arg1: i32,
                arg2: f32,
                arg3: u8,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 16777218);
                __offset = put_i32(&mut __buf, __offset, arg1);
                __offset = put_f32(&mut __buf, __offset, arg2);
                __offset = put_u8(&mut __buf, __offset, arg3);
                assert!(__offset == N);
                __buf
            }
        }
        pub mod events {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SET_EVENT_FILTER__size(
                filterLevel: crate::Dict::Svc::EventManager::FilterSeverity,
                filterEnabled: crate::Dict::Svc::EventManager::Enabled,
            ) -> usize {
                6
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SET_EVENT_FILTER__encode<const N: usize>(
                filterLevel: crate::Dict::Svc::EventManager::FilterSeverity,
                filterEnabled: crate::Dict::Svc::EventManager::Enabled,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 16781312);
                __offset = put_u8(&mut __buf, __offset, filterLevel as u8);
                __offset = put_u8(&mut __buf, __offset, filterEnabled as u8);
                assert!(__offset == N);
                __buf
            }
        }
        pub mod health {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn HLTH_PING_ENABLE__size(
                entry: &str,
                enable: crate::Dict::Fw::Enabled,
            ) -> usize {
                5 + str_len(entry, 40, 2)
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn HLTH_PING_ENABLE__encode<const N: usize>(
                entry: &str,
                enable: crate::Dict::Fw::Enabled,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 16785409);
                __offset = put_str(&mut __buf, __offset, entry, 40, 2);
                __offset = put_u8(&mut __buf, __offset, enable as u8);
                assert!(__offset == N);
                __buf
            }
        }
    }
    pub mod Ref {
        #[allow(unused_imports)]
        use fprime_core::*;
        pub mod SG1 {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn Dp__size(
                reqType: crate::Dict::Ref::SignalGen::DpReqType,
                records: u32,
                priority: u32,
            ) -> usize {
                16
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn Dp__encode<const N: usize>(
                reqType: crate::Dict::Ref::SignalGen::DpReqType,
                records: u32,
                priority: u32,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268505091);
                __offset = put_i32(&mut __buf, __offset, reqType as i32);
                __offset = put_u32(&mut __buf, __offset, records);
                __offset = put_u32(&mut __buf, __offset, priority);
                assert!(__offset == N);
                __buf
            }
        }
        pub mod dpDemo {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SelectColor__size(
                color: crate::Dict::Ref::DpDemo::ColorEnum,
            ) -> usize {
                8
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SelectColor__encode<const N: usize>(
                color: crate::Dict::Ref::DpDemo::ColorEnum,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 2576);
                __offset = put_i32(&mut __buf, __offset, color as i32);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn Dp__size(
                reqType: crate::Dict::Ref::DpDemo::DpReqType,
                priority: u32,
                proc: crate::Dict::Fw::DpCfg::ProcType,
            ) -> usize {
                13
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn Dp__encode<const N: usize>(
                reqType: crate::Dict::Ref::DpDemo::DpReqType,
                priority: u32,
                proc: crate::Dict::Fw::DpCfg::ProcType,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 2577);
                __offset = put_i32(&mut __buf, __offset, reqType as i32);
                __offset = put_u32(&mut __buf, __offset, priority);
                __offset = put_u8(&mut __buf, __offset, proc as u8);
                assert!(__offset == N);
                __buf
            }
        }
        pub mod typeDemo {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CHOICE__size(choice: crate::Dict::Ref::Choice) -> usize {
                8
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CHOICE__encode<const N: usize>(
                choice: crate::Dict::Ref::Choice,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455936);
                __offset = put_i32(&mut __buf, __offset, choice as i32);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CHOICES__size(choices: crate::Dict::Ref::ManyChoices) -> usize {
                12
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CHOICES__encode<const N: usize>(
                choices: crate::Dict::Ref::ManyChoices,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455939);
                let mut __i0 = 0;
                while __i0 < 2 {
                    __offset = put_i32(&mut __buf, __offset, choices[__i0] as i32);
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CHOICE_PAIR__size(
                choices: crate::Dict::Ref::ChoicePair,
            ) -> usize {
                12
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CHOICE_PAIR__encode<const N: usize>(
                choices: crate::Dict::Ref::ChoicePair,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455947);
                __offset = put_i32(&mut __buf, __offset, choices.firstChoice as i32);
                __offset = put_i32(&mut __buf, __offset, choices.secondChoice as i32);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CHOICE_PAIR_WITH_FRIENDS__size(
                repeat: u8,
                choices: crate::Dict::Ref::ChoicePair,
                repeat_max: u8,
            ) -> usize {
                14
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CHOICE_PAIR_WITH_FRIENDS__encode<const N: usize>(
                repeat: u8,
                choices: crate::Dict::Ref::ChoicePair,
                repeat_max: u8,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455948);
                __offset = put_u8(&mut __buf, __offset, repeat);
                __offset = put_i32(&mut __buf, __offset, choices.firstChoice as i32);
                __offset = put_i32(&mut __buf, __offset, choices.secondChoice as i32);
                __offset = put_u8(&mut __buf, __offset, repeat_max);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn GLUTTON_OF_CHOICE__size(
                choices: crate::Dict::Ref::ChoiceSlurry,
            ) -> usize {
                34
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn GLUTTON_OF_CHOICE__encode<const N: usize>(
                choices: crate::Dict::Ref::ChoiceSlurry,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455951);
                let mut __i0 = 0;
                while __i0 < 2 {
                    let mut __i1 = 0;
                    while __i1 < 2 {
                        __offset = put_i32(
                            &mut __buf,
                            __offset,
                            choices.tooManyChoices[__i0][__i1] as i32,
                        );
                        __i1 += 1;
                    }
                    __i0 += 1;
                }
                __offset = put_i32(&mut __buf, __offset, choices.separateChoice as i32);
                __offset = put_i32(
                    &mut __buf,
                    __offset,
                    choices.choicePair.firstChoice as i32,
                );
                __offset = put_i32(
                    &mut __buf,
                    __offset,
                    choices.choicePair.secondChoice as i32,
                );
                let mut __i0 = 0;
                while __i0 < 2 {
                    __offset = put_u8(
                        &mut __buf,
                        __offset,
                        choices.choiceAsMemberArray[__i0],
                    );
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_SCALARS__size(
                scalar_input: crate::Dict::Ref::ScalarStruct,
            ) -> usize {
                46
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_SCALARS__encode<const N: usize>(
                scalar_input: crate::Dict::Ref::ScalarStruct,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455957);
                __offset = put_i8(&mut __buf, __offset, scalar_input.i8);
                __offset = put_i16(&mut __buf, __offset, scalar_input.i16);
                __offset = put_i32(&mut __buf, __offset, scalar_input.i32);
                __offset = put_i64(&mut __buf, __offset, scalar_input.i64);
                __offset = put_u8(&mut __buf, __offset, scalar_input.u8);
                __offset = put_u16(&mut __buf, __offset, scalar_input.u16);
                __offset = put_u32(&mut __buf, __offset, scalar_input.u32);
                __offset = put_u64(&mut __buf, __offset, scalar_input.u64);
                __offset = put_f32(&mut __buf, __offset, scalar_input.f32);
                __offset = put_f64(&mut __buf, __offset, scalar_input.f64);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_INTS__size(
                a: u8,
                b: i8,
                c: u16,
                d: i16,
                e: u32,
                f: i32,
                g: u64,
                h: i64,
            ) -> usize {
                34
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_INTS__encode<const N: usize>(
                a: u8,
                b: i8,
                c: u16,
                d: i16,
                e: u32,
                f: i32,
                g: u64,
                h: i64,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455958);
                __offset = put_u8(&mut __buf, __offset, a);
                __offset = put_i8(&mut __buf, __offset, b);
                __offset = put_u16(&mut __buf, __offset, c);
                __offset = put_i16(&mut __buf, __offset, d);
                __offset = put_u32(&mut __buf, __offset, e);
                __offset = put_i32(&mut __buf, __offset, f);
                __offset = put_u64(&mut __buf, __offset, g);
                __offset = put_i64(&mut __buf, __offset, h);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_FLOATS__size(single: f32, double: f64) -> usize {
                16
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_FLOATS__encode<const N: usize>(
                single: f32,
                double: f64,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455959);
                __offset = put_f32(&mut __buf, __offset, single);
                __offset = put_f64(&mut __buf, __offset, double);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_BOOL__size(flag: bool) -> usize {
                5
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_BOOL__encode<const N: usize>(flag: bool) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455960);
                __offset = put_bool(&mut __buf, __offset, flag, 0xFF, 0x0);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_ALIAS__size(
                aliased: crate::Dict::Ref::AliasedU32,
            ) -> usize {
                8
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_ALIAS__encode<const N: usize>(
                aliased: crate::Dict::Ref::AliasedU32,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455961);
                __offset = put_u32(&mut __buf, __offset, aliased);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_WIDE_CHOICE__size(
                choice: crate::Dict::Ref::WideChoice,
            ) -> usize {
                12
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_WIDE_CHOICE__encode<const N: usize>(
                choice: crate::Dict::Ref::WideChoice,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455962);
                __offset = put_i64(&mut __buf, __offset, choice as i64);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_TINY_STRING__size(tiny: &str) -> usize {
                4 + str_len(tiny, 8, 2)
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_TINY_STRING__encode<const N: usize>(
                tiny: &str,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455963);
                __offset = put_str(&mut __buf, __offset, tiny, 8, 2);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_2D__size(
                choices: crate::Dict::Ref::TooManyChoices,
            ) -> usize {
                20
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_2D__encode<const N: usize>(
                choices: crate::Dict::Ref::TooManyChoices,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455964);
                let mut __i0 = 0;
                while __i0 < 2 {
                    let mut __i1 = 0;
                    while __i1 < 2 {
                        __offset = put_i32(
                            &mut __buf,
                            __offset,
                            choices[__i0][__i1] as i32,
                        );
                        __i1 += 1;
                    }
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_U32_ARRAY__size(
                values: crate::Dict::Ref::DpDemo::U32Array,
            ) -> usize {
                24
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_U32_ARRAY__encode<const N: usize>(
                values: crate::Dict::Ref::DpDemo::U32Array,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455965);
                let mut __i0 = 0;
                while __i0 < 5 {
                    __offset = put_u32(&mut __buf, __offset, values[__i0]);
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_BOOL_ARRAY__size(
                flags: crate::Dict::Ref::DpDemo::BooleanArray,
            ) -> usize {
                6
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_BOOL_ARRAY__encode<const N: usize>(
                flags: crate::Dict::Ref::DpDemo::BooleanArray,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455966);
                let mut __i0 = 0;
                while __i0 < 2 {
                    __offset = put_bool(&mut __buf, __offset, flags[__i0], 0xFF, 0x0);
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_FLOAT_ARRAY__size(
                values: crate::Dict::Ref::DpDemo::F32Array,
            ) -> usize {
                16
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_FLOAT_ARRAY__encode<const N: usize>(
                values: crate::Dict::Ref::DpDemo::F32Array,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455967);
                let mut __i0 = 0;
                while __i0 < 3 {
                    __offset = put_f32(&mut __buf, __offset, values[__i0]);
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn SEND_COLOR_ARRAY__size(
                colors: crate::Dict::Ref::DpDemo::EnumArray,
            ) -> usize {
                16
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn SEND_COLOR_ARRAY__encode<const N: usize>(
                colors: crate::Dict::Ref::DpDemo::EnumArray,
            ) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268455968);
                let mut __i0 = 0;
                while __i0 < 3 {
                    __offset = put_i32(&mut __buf, __offset, colors[__i0] as i32);
                    __i0 += 1;
                }
                assert!(__offset == N);
                __buf
            }
        }
        pub mod wasmSeq {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn LOAD__size(fileName: &str) -> usize {
                4 + str_len(fileName, 240, 2)
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn LOAD__encode<const N: usize>(fileName: &str) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268464130);
                __offset = put_str(&mut __buf, __offset, fileName, 240, 2);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn PAUSE__size() -> usize {
                4
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn PAUSE__encode<const N: usize>() -> [u8; N] {
                let mut __buf = [0u8; N];
                let __offset = put_u32(&mut __buf, 0, 268464133);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CONTINUE__size() -> usize {
                4
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CONTINUE__encode<const N: usize>() -> [u8; N] {
                let mut __buf = [0u8; N];
                let __offset = put_u32(&mut __buf, 0, 268464134);
                assert!(__offset == N);
                __buf
            }
        }
        pub mod wasmSeq2 {
            #[allow(unused_imports)]
            use fprime_core::*;
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn LOAD__size(fileName: &str) -> usize {
                4 + str_len(fileName, 240, 2)
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn LOAD__encode<const N: usize>(fileName: &str) -> [u8; N] {
                let mut __buf = [0u8; N];
                let mut __offset = put_u32(&mut __buf, 0, 268468226);
                __offset = put_str(&mut __buf, __offset, fileName, 240, 2);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn PAUSE__size() -> usize {
                4
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn PAUSE__encode<const N: usize>() -> [u8; N] {
                let mut __buf = [0u8; N];
                let __offset = put_u32(&mut __buf, 0, 268468229);
                assert!(__offset == N);
                __buf
            }
            /// Wire size of this command with these arguments.
            #[allow(unused_variables)]
            pub const fn CONTINUE__size() -> usize {
                4
            }
            /// The encoded `Fw::ComBuffer` for this command with these arguments.
            ///
            /// `N` must be what the matching `__size` returned; the assertion is
            /// proven during const evaluation, so a mismatch is a compile error and
            /// costs nothing at runtime.
            pub const fn CONTINUE__encode<const N: usize>() -> [u8; N] {
                let mut __buf = [0u8; N];
                let __offset = put_u32(&mut __buf, 0, 268468230);
                assert!(__offset == N);
                __buf
            }
        }
    }
}
