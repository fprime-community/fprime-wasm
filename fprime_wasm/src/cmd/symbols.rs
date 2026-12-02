//! Putting each sequence's `.sym` beside the `.wasm` Cargo hands out.
//!
//! The linker writes `<bin>.sym` beside the module it links, in Cargo's build directory;
//! Cargo copies only the module out to `target/<triple>/<profile>/`, and where it links is
//! its own business (it moved in Cargo 1.100). So the `.sym` is found by what it holds:
//! the one whose embedded module is that `.wasm`, byte for byte.

use anyhow::{Context, Result};
use fprime_test::project::TARGET;
use spacewasm_tools::Symbols;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Copies the `.sym` for each of `modules`, built with `profile` in the crate at `root`,
/// to beside it. Returns the modules none was found for.
pub fn collect(root: &Path, profile: &str, modules: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let search = build_directory(root)?.join(TARGET).join(profile);
    let mut missing = Vec::new();
    for module in modules {
        let flown = std::fs::read(module)
            .with_context(|| format!("could not read {}", module.display()))?;
        let name = format!("{}.sym", module.file_stem().unwrap_or_default().display());
        let mut found = None;
        walk(&search, &mut |path| {
            if found.is_none()
                && path.file_name().is_some_and(|file| *file == *name)
                && Symbols::read(path).is_ok_and(|symbols| symbols.describes(&flown))
            {
                found = Some(path.to_path_buf());
            }
        });
        match found {
            Some(found) => {
                let beside = module.with_extension("sym");
                if found != beside {
                    std::fs::copy(&found, &beside).with_context(|| {
                        format!("could not copy {} to {}", found.display(), beside.display())
                    })?;
                }
            }
            None => missing.push(module.clone()),
        }
    }
    Ok(missing)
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
