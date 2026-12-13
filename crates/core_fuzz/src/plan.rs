//! Which probes the `probes` modules hold, and in which order.
//!
//! Shared by `probes`' build script, which writes one function per probe, and by the fuzzer,
//! which picks a probe by its index here. Both read the same dictionary through this one
//! file, so the indices cannot drift apart. It is included by path rather than depended on,
//! because a build script cannot depend on the crate that runs the interpreter.

use fprime_dictionary::{Dictionary, FloatKind, IntegerKind, TypeName};

/// The serial port every probe reads its probe index from, as a `u32`.
pub const CONTROL_PORT: i32 = 4;
/// The port a probe reads the values under test from, and echoes them back on.
pub const VALUE_PORT: i32 = 0;
/// The port a probe sends anything else it learned on: a command's response, a comparison.
pub const RESULT_PORT: i32 = 1;

/// Capacities of the standalone strings the serial probe receives, besides the dictionary's
/// own. Zero and one are the edges; 40 is a typical command argument.
pub const STRING_SIZES: &[u32] = &[0, 1, 5, 40];

/// The value types the serial probe receives one of: every primitive, a few strings, and
/// every type the dictionary defines.
pub fn serial_types(dictionary: &Dictionary) -> Vec<TypeName> {
    use IntegerKind::*;

    let mut types: Vec<TypeName> = [U8, I8, U16, I16, U32, I32, U64, I64]
        .into_iter()
        .map(|name| TypeName::Integer { name })
        .collect();
    types.push(TypeName::Float {
        name: FloatKind::F32,
    });
    types.push(TypeName::Float {
        name: FloatKind::F64,
    });
    types.push(TypeName::Bool);
    types.extend(STRING_SIZES.iter().map(|&size| TypeName::String { size }));

    // The map is ordered, so this is too.
    types.extend(
        dictionary
            .type_definitions
            .keys()
            .map(|name| TypeName::QualifiedIdentifier { name: name.clone() }),
    );
    types
}

/// The Rust spelling of `type_name` inside a crate that includes the generated dictionary.
pub fn rust_type(type_name: &TypeName) -> String {
    match type_name {
        TypeName::Integer { name } => format!("{name:?}").to_lowercase(),
        TypeName::Float { name } => format!("{name:?}").to_lowercase(),
        TypeName::Bool => "bool".to_string(),
        TypeName::String { size } => format!("crate::String<{size}>"),
        TypeName::QualifiedIdentifier { name } => {
            let path = fprime_dictionary::naming::definition_path(name).to_string();
            path.replace(' ', "")
        }
    }
}

/// `Tlm::A.b.C` for a point named `A.b.C` in the generated `namespace`.
pub fn accessor(namespace: &str, qualified_name: &str) -> String {
    let mut parts = qualified_name.split('.');
    let first = parts.next().expect("a qualified name has a first segment");
    let rest: Vec<&str> = parts.collect();
    format!("{namespace}::{first}.{}", rest.join("."))
}
