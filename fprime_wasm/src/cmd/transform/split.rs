//! The linker's split, for a module some other toolchain linked: `wasm-opt` held to the
//! release's feature set, and the DWARF moved into `<module>.sym` beside it.

use super::{Module, Transform};
use anyhow::{Result, anyhow, bail};
use spacewasm_tools::Optimizer;
use std::path::{Path, PathBuf};

pub struct Split {
    /// `None` strips without optimising.
    pub optimizer: Option<Optimizer>,
}

impl Transform for Split {
    fn name(&self) -> &'static str {
        "split"
    }

    fn apply(&mut self, module: &mut Module) -> Result<()> {
        // Splitting a split module would overwrite its `.sym` with one that names no lines.
        if !has_debug_info(module.bytes())? {
            bail!(
                "no debug info to split out: split already, or linked without it. Leave \
                 `split` out to only add the header"
            );
        }
        let scratch = Scratch::beside(&module.path)?;
        let split = spacewasm_tools::split(module.bytes(), self.optimizer.as_ref(), &scratch.0)
            .map_err(|err| anyhow!("{err}"))?;
        let symbols = module.path.with_extension("sym");
        std::fs::write(&symbols, &split.symbols)
            .map_err(|err| anyhow!("could not write {}: {err}", symbols.display()))?;
        module.set_bytes(split.module);
        Ok(())
    }
}

fn has_debug_info(module: &[u8]) -> Result<bool> {
    for payload in wasmparser::Parser::new(0).parse_all(module) {
        if let wasmparser::Payload::CustomSection(section) = payload? {
            if section.name() == ".debug_info" {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// A directory beside the module for `wasm-opt`'s files, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn beside(path: &Path) -> Result<Scratch> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let dir = path
            .parent()
            .unwrap_or(Path::new("."))
            .join(format!(".{name}.split-{}", std::process::id()));
        std::fs::create_dir_all(&dir)
            .map_err(|err| anyhow!("could not create {}: {err}", dir.display()))?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module whose only section is a custom one named `name`.
    fn with_custom(name: &str) -> Vec<u8> {
        let mut module = b"\0asm\x01\0\0\0".to_vec();
        module.extend([0, (name.len() + 1) as u8, name.len() as u8]);
        module.extend(name.as_bytes());
        module
    }

    #[test]
    fn refuses_a_module_without_dwarf() {
        let dir = std::env::temp_dir().join(format!("fprime-wasm-split-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut module = Module::new(dir.join("seq.wasm"), with_custom("name"));
        let err = Split { optimizer: None }.apply(&mut module).unwrap_err();
        assert!(err.to_string().contains("no debug info"), "{err}");
        assert!(!dir.join("seq.sym").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_dwarf_by_section_name() {
        assert!(has_debug_info(&with_custom(".debug_info")).unwrap());
        assert!(!has_debug_info(&with_custom(".debug_line")).unwrap());
    }
}
