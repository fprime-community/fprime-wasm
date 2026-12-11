//! Generating a sequence project, and adding sequences to one.

mod manifest;
mod name;
mod plan;
pub mod template;
mod write;

#[cfg(test)]
mod fixture;

pub use manifest::DependencySpec;
pub use name::{crate_name_from_directory, valid_name};
pub use plan::{File, Plan, sequence, test};
pub use write::{Added, Written, add_sequence, write};

/// Stack the linker reserves at the bottom of guest linear memory, in bytes.
///
/// Sized for the deepest thing a sequence does without meaning to: formatting a float into
/// an event. `core::fmt` prints most floats to their shortest digits (`{}`) with a few
/// hundred bytes of stack, but for a fraction of a percent of them it falls back to exact
/// arithmetic on big numbers kept on the stack and takes 1.9 KiB. To a fixed number of digits
/// (`{:.2}`) it takes up to 2.4 KiB, and can take over 2 KiB whatever the float. The rest is
/// for the frames a sequence has of its own by then; `crates/interp/tests/float.rs` holds
/// the default to that.
///
/// A sequence that formats no floats needs a fraction of this: the deepest of `core_fuzz`'s
/// probes that do not uses about 700 bytes.
pub const DEFAULT_STACK_SIZE: usize = 3072;

/// Sequence `init` creates when none is named.
pub const DEFAULT_SEQUENCE: &str = "startup";

/// The Cargo `linker` a project uses: this binary, which links through `spacewasm_tools`.
pub const LINKER: &str = "fprime-wasm";

/// Where a copied dictionary goes, relative to the crate root.
pub const DICTIONARY_DIR: &str = "dictionary";
