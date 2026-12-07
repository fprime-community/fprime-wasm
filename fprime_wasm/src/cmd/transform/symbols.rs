//! Putting each sequence's `.sym` beside the `.wasm` Cargo hands out.
//!
//! The linker writes `<bin>.sym` beside the module it links, in Cargo's build directory;
//! Cargo copies only the module out to `target/<triple>/<profile>/`, and where it links is
//! its own business (it moved in Cargo 1.100). So the `.sym` is found by what it holds:
//! the one whose code hash is that `.wasm`'s.

use super::{Module, Transform};
use crate::cargo::Profile;
use anyhow::{Context, Result};
use fprime_test::project::TARGET;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Symbols {
    /// The crate root.
    root: PathBuf,
    profile: Profile,
    /// Where the linker wrote; `cargo metadata` is asked once per build.
    search: Option<PathBuf>,
}

impl Symbols {
    pub fn new(root: &Path, profile: Profile) -> Symbols {
        Symbols {
            root: root.to_path_buf(),
            profile,
            search: None,
        }
    }
}

impl Transform for Symbols {
    fn name(&self) -> &'static str {
        "symbols"
    }

    fn apply(&mut self, module: &mut Module) -> Result<()> {
        // Only an optimised link splits out symbols; a debug module keeps its DWARF.
        if self.profile != Profile::Release {
            return Ok(());
        }
        let search = match &self.search {
            Some(search) => search,
            None => self.search.insert(
                build_directory(&self.root)?
                    .join(TARGET)
                    .join(self.profile.directory()),
            ),
        };
        let name = format!(
            "{}.sym",
            module.path.file_stem().unwrap_or_default().display()
        );
        let mut found = None;
        walk(search, &mut |path| {
            if found.is_none()
                && path.file_name().is_some_and(|file| *file == *name)
                && std::fs::read(path).is_ok_and(|symbols| {
                    spacewasm_tools::Symbols::parse(&symbols, module.bytes()).is_ok()
                })
            {
                found = Some(path.to_path_buf());
            }
        });
        match found {
            Some(found) => {
                let beside = module.path.with_extension("sym");
                if found != beside {
                    std::fs::copy(&found, &beside).with_context(|| {
                        format!("could not copy {} to {}", found.display(), beside.display())
                    })?;
                }
            }
            None => eprintln!(
                "warning: no symbols found for {}; `fprime-wasm backtrace` will not resolve \
                 it. Is `linker = \"fprime-wasm\"` set in `.cargo/config.toml`?",
                module.path.display()
            ),
        }
        Ok(())
    }
}

/// Cargo's `build_directory`, or its `target_directory` before Cargo reported one.
fn build_directory(root: &Path) -> Result<PathBuf> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = Command::new(&cargo)
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .with_context(|| format!("could not run `{cargo} metadata`"))?;
    anyhow::ensure!(
        output.status.success(),
        "`{cargo} metadata` failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("`cargo metadata` printed no JSON")?;
    ["build_directory", "target_directory"]
        .iter()
        .find_map(|key| metadata.get(key)?.as_str())
        .map(PathBuf::from)
        .context("`cargo metadata` names no build directory")
}

fn walk(dir: &Path, visit: &mut dyn FnMut(&Path)) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&path, visit),
            Ok(kind) if kind.is_file() => visit(&path),
            _ => {}
        }
    }
}
