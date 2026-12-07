//! The `fp1` header: a custom section put first, holding the CRC32 of every byte after
//! it, so a loader can check a sequence without knowing how Wasm sections are laid out.
//!
//! Every module then starts with the same 18 bytes:
//!
//! | offset | bytes                     |                                  |
//! |--------|---------------------------|----------------------------------|
//! | 0      | `00 61 73 6D 01 00 00 00` | Wasm magic and version           |
//! | 8      | `00 08`                   | custom section, 8 bytes long     |
//! | 10     | `03 66 70 31`             | its name, `fp1`                  |
//! | 14     | CRC32, big-endian         | of bytes 18 to the end of file   |
//!
//! Big-endian because that is how `Fw::Serialize` reads a `U32`.

use super::crc32::crc32;
use super::{Module, Transform};
use anyhow::{Result, ensure};

const PREAMBLE: [u8; 8] = *b"\0asm\x01\0\0\0";
/// The section's id, size, name length and name: all but the CRC.
const SECTION: [u8; 6] = [0x00, 0x08, 0x03, b'f', b'p', b'1'];
/// Bytes the section adds.
const SECTION_LEN: usize = SECTION.len() + 4;

pub struct Header;

impl Transform for Header {
    fn name(&self) -> &'static str {
        "header"
    }

    fn apply(&mut self, module: &mut Module) -> Result<()> {
        // The `.sym` describes the code alone, which this leaves as it was.
        let bytes = with_header(module.bytes())?;
        module.set_bytes(bytes);
        Ok(())
    }
}

fn with_header(module: &[u8]) -> Result<Vec<u8>> {
    ensure!(module.starts_with(&PREAMBLE), "not a version 1 Wasm module");
    let rest = &module[PREAMBLE.len()..];
    // Headered already, as `transform` run twice leaves it: replaced, not doubled.
    let rest = match rest.strip_prefix(&SECTION) {
        Some(after) if after.len() >= 4 => &after[4..],
        _ => rest,
    };
    let mut out = Vec::with_capacity(module.len() + SECTION_LEN);
    out.extend_from_slice(&PREAMBLE);
    out.extend_from_slice(&SECTION);
    out.extend_from_slice(&crc32(rest).to_be_bytes());
    out.extend_from_slice(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out_the_documented_bytes() {
        let module = b"\0asm\x01\0\0\0\x01\x01\x00";
        let out = with_header(module).unwrap();
        let crc = crc32(&out[18..]);
        assert_eq!(
            &out[18..],
            &module[8..],
            "the CRC covers the module's sections"
        );
        assert_eq!(
            out[..18],
            [
                0x00,
                0x61,
                0x73,
                0x6D,
                0x01,
                0x00,
                0x00,
                0x00,
                0x00,
                0x08,
                0x03,
                b'f',
                b'p',
                b'1',
                (crc >> 24) as u8,
                (crc >> 16) as u8,
                (crc >> 8) as u8,
                crc as u8,
            ]
        );
        assert_eq!(out.len(), module.len() + SECTION_LEN);
    }

    #[test]
    fn is_a_custom_section_wasmparser_reads() {
        let out = with_header(b"\0asm\x01\0\0\0").unwrap();
        let first = wasmparser::Parser::new(0)
            .parse_all(&out)
            .find_map(|payload| match payload.unwrap() {
                wasmparser::Payload::CustomSection(section) => {
                    Some((section.name().to_string(), section.data().to_vec()))
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(first.0, "fp1");
        assert_eq!(first.1, crc32(b"").to_be_bytes());
    }

    #[test]
    fn replaces_a_header_rather_than_adding_another() {
        let module = b"\0asm\x01\0\0\0\x01\x01\x00";
        let once = with_header(module).unwrap();
        assert_eq!(with_header(&once).unwrap(), once);
    }

    #[test]
    fn rejects_what_is_not_wasm() {
        assert!(with_header(b"\0asm\x02\0\0\0").is_err());
        assert!(with_header(b"").is_err());
    }
}
