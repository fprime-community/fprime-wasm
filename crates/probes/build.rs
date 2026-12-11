//! Generates the dictionary, then one probe function per point in `core_fuzz`'s plan.

#[path = "../core_fuzz/src/plan.rs"]
mod plan;

use fprime_dictionary::{Dictionary, TypeName};
use std::fmt::Write;
use std::path::Path;

const DICTIONARY: &str = "../../fprime_dictionary/src/test/RefTopologyDictionary.json";

fn main() {
    fprime_build::generate(DICTIONARY);
    println!("cargo::rerun-if-changed=../core_fuzz/src/plan.rs");

    let dictionary = fprime_dictionary::parse(&std::fs::canonicalize(DICTIONARY).unwrap());
    let mut out = String::new();

    // The plan's ports, by name, so the probes and the fuzzer's model cannot disagree.
    for (name, port) in [
        ("CONTROL_PORT", plan::CONTROL_PORT),
        ("VALUE_PORT", plan::VALUE_PORT),
        ("RESULT_PORT", plan::RESULT_PORT),
    ] {
        writeln!(out, "pub const {name}: i32 = {port};").unwrap();
    }
    writeln!(out).unwrap();

    let serial: Vec<String> = plan::serial_types(&dictionary)
        .iter()
        .map(|ty| {
            let t = plan::rust_type(ty);
            format!(
                "let v = serial_in!({t}, VALUE_PORT).recv_block();\n\
                 {}serial_out!({t}, VALUE_PORT).send(v);",
                events(&dictionary, ty)
            )
        })
        .collect();
    family(&mut out, "serial", &serial);

    let telemetry: Vec<String> = dictionary
        .telemetry_channels
        .iter()
        .map(|channel| {
            let t = plan::rust_type(&channel.type_name);
            let read = plan::accessor("Tlm", &channel.name);
            format!(
                "let (v, _) = {read}();\n{}serial_out!({t}, VALUE_PORT).send(v);",
                events(&dictionary, &channel.type_name)
            )
        })
        .collect();
    family(&mut out, "telemetry", &telemetry);

    let parameter: Vec<String> = dictionary
        .parameters
        .iter()
        .map(|prm| {
            let t = plan::rust_type(&prm.type_name);
            let read = plan::accessor("Prm", &prm.name);
            format!(
                "let v = {read}();\n{}serial_out!({t}, VALUE_PORT).send(v);",
                events(&dictionary, &prm.type_name)
            )
        })
        .collect();
    family(&mut out, "parameter", &parameter);

    let command: Vec<String> = dictionary
        .commands
        .iter()
        .map(|cmd| {
            let mut body = String::new();
            let mut args = Vec::new();
            for (i, param) in cmd.formal_params.iter().enumerate() {
                let t = plan::rust_type(&param.type_name);
                writeln!(body, "let a{i} = serial_in!({t}, VALUE_PORT).recv_block();").unwrap();
                // The accessor takes a string argument as `&str`.
                if is_string(&dictionary, &param.type_name) {
                    args.push(format!("a{i}.as_str()"));
                } else {
                    args.push(format!("a{i}"));
                }
            }
            let call = plan::accessor("Cmd", &cmd.name);
            write!(
                body,
                "let r = {call}({});\n\
                 messagef!(Diagnostic, \"{{:?}}\", r);\n\
                 serial_out!(i32, RESULT_PORT).send(r as i32);",
                args.join(", ")
            )
            .unwrap();
            body
        })
        .collect();
    family(&mut out, "command", &command);

    let dest = Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("probes.rs");
    std::fs::write(dest, out).unwrap();
}

/// What a probe does with a value it read: an event with its `Debug` text, then one with its
/// `Display` text for the types that have one (`core_fuzz`'s model expects exactly these).
fn events(dictionary: &Dictionary, type_name: &TypeName) -> String {
    let mut out = String::from("messagef!(Diagnostic, \"{:?}\", v);\n");
    if matches!(
        dictionary.underlying_type(type_name),
        TypeName::Integer { .. }
            | TypeName::Float { .. }
            | TypeName::Bool
            | TypeName::String { .. }
    ) {
        out.push_str("messagef!(Diagnostic, \"{}\", v);\n");
    }
    out
}

fn is_string(dictionary: &Dictionary, type_name: &TypeName) -> bool {
    matches!(
        dictionary.underlying_type(type_name),
        TypeName::String { .. }
    )
}

/// `pub fn {name}(which: u32)` dispatching to one `#[inline(never)]` function per probe, so
/// each probe stays a function of its own in a backtrace.
fn family(out: &mut String, name: &str, bodies: &[String]) {
    writeln!(out, "pub fn {name}(which: u32) {{\n    match which {{").unwrap();
    for i in 0..bodies.len() {
        writeln!(out, "        {i} => {name}_{i}(),").unwrap();
    }
    writeln!(out, "        _ => {{}}\n    }}\n}}\n").unwrap();
    for (i, body) in bodies.iter().enumerate() {
        writeln!(out, "#[inline(never)]\nfn {name}_{i}() {{\n{body}\n}}\n").unwrap();
    }
}
