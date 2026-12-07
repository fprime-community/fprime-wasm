use pretty_assertions::assert_eq;
use std::path::PathBuf;
use std::{env, fs};

pub(crate) fn run_test(file_path: &str) {
    // Compute the path to the FPP input and .ref.txt output
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("src/test");

    let mut json_file = path.clone();
    json_file.push(file_path);
    json_file.set_extension("json");

    let mut ref_file = path.clone();
    ref_file.push(file_path);
    ref_file.set_extension("ref.txt");

    let output = format!("{:#?}", crate::parse(&json_file));

    // Validate the diagnostic messages against the reference file
    match env::var("FPRIME_UPDATE_REF") {
        Ok(_) => {
            // Update the ref file
            fs::write(ref_file, output).expect("failed to write ref.txt")
        }
        Err(_) => {
            // Read and compare against the ref file
            let ref_txt = fs::read_to_string(ref_file).expect("failed to read ref.txt");
            assert_eq!(ref_txt, output)
        }
    }
}

#[test] // Marks this function as a test
fn ref_topology() {
    run_test("RefTopologyDictionary")
}

/// A dictionary from before F Prime exported `FwSizeStoreType` prefixed strings with a `U16`.
#[test]
fn size_store_defaults_to_u16() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/test/RefTopologyDictionary.json");
    let dict = crate::parse(&path);

    assert!(!dict.type_definitions.contains_key(crate::SIZE_STORE_TYPE));
    assert_eq!(dict.size_store_kind(), crate::IntegerKind::U16);
    assert_eq!(dict.size_store_bytes(), 2);
}

/// Current F Prime aliases `FwSizeStoreType` to `FwSizeType`, a `U64` by default.
#[test]
fn size_store_follows_the_alias() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/test/RefTopologyDictionary.json");
    let mut dict = crate::parse(&path);
    dict.type_definitions.insert(
        crate::SIZE_STORE_TYPE.to_string(),
        crate::TypeDefinition::Alias(crate::AliasType {
            qualified_name: crate::SIZE_STORE_TYPE.to_string(),
            type_name: crate::TypeName::QualifiedIdentifier {
                name: "FwSizeType".to_string(),
            },
            underlying_type: crate::TypeName::Integer {
                name: crate::IntegerKind::U64,
            },
            annotation: None,
        }),
    );

    assert_eq!(dict.size_store_kind(), crate::IntegerKind::U64);
    assert_eq!(dict.size_store_bytes(), 8);
}

fn ref_dictionary() -> crate::Dictionary {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/test/RefTopologyDictionary.json");
    crate::parse(&path)
}

fn bool_constant(name: &str, value: i64) -> crate::Constant {
    crate::Constant {
        qualified_name: name.to_string(),
        type_name: crate::TypeName::Integer {
            name: crate::IntegerKind::U64,
        },
        value: crate::Value::Integer(value),
        annotation: None,
    }
}

/// A dictionary that does not export the constants gets F Prime's defaults.
#[test]
fn bool_encoding_defaults_to_fprime() {
    let dict = ref_dictionary();

    assert!(
        !dict
            .constants
            .iter()
            .any(|c| c.qualified_name == crate::SERIALIZE_TRUE_VALUE)
    );
    assert_eq!(dict.bool_encoding(), crate::BoolEncoding::FPRIME_DEFAULT);
}

/// `FW_SERIALIZE_TRUE_VALUE` and `FALSE_VALUE` override the defaults, each on its own.
#[test]
fn bool_encoding_follows_the_constants() {
    let mut dict = ref_dictionary();
    dict.constants
        .push(bool_constant(crate::SERIALIZE_TRUE_VALUE, 0x01));

    assert_eq!(
        dict.bool_encoding(),
        crate::BoolEncoding {
            true_value: 0x01,
            false_value: 0x00
        }
    );

    dict.constants
        .push(bool_constant(crate::SERIALIZE_FALSE_VALUE, 0xAA));
    assert_eq!(dict.bool_encoding().false_value, 0xAA);
}

#[test]
#[should_panic(expected = "a bool is serialized as one byte")]
fn bool_encoding_must_fit_a_byte() {
    let mut dict = ref_dictionary();
    dict.constants
        .push(bool_constant(crate::SERIALIZE_TRUE_VALUE, 0x100));
    dict.bool_encoding();
}

#[test]
#[should_panic(expected = "must be an integer")]
fn bool_encoding_must_be_an_integer() {
    let mut dict = ref_dictionary();
    dict.constants.push(crate::Constant {
        value: crate::Value::Bool(true),
        ..bool_constant(crate::SERIALIZE_TRUE_VALUE, 0xFF)
    });
    dict.bool_encoding();
}

#[test]
#[should_panic(expected = "could not be read back")]
fn bool_encoding_must_tell_true_from_false() {
    let mut dict = ref_dictionary();
    dict.constants
        .push(bool_constant(crate::SERIALIZE_TRUE_VALUE, 0));
    dict.bool_encoding();
}
