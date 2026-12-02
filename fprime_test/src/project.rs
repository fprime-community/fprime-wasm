//! Finding a sequence crate and editing its manifest.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item};

/// The Wasm target sequences build for.
pub const TARGET: &str = "wasm32v1-none";

/// Env var naming which profile a sequence test loads its module from.
pub const TEST_PROFILE_ENV: &str = "FPRIME_TEST_PROFILE";

/// A Cargo crate holding sequences.
pub struct Project {
    /// Directory holding `Cargo.toml`.
    root: PathBuf,
    manifest: DocumentMut,
}

impl Project {
    /// Loads the crate containing `start`, walking up until a `Cargo.toml` with a
    /// `[package]` table turns up.
    pub fn find(start: &Path) -> Result<Project> {
        let start = std::fs::canonicalize(start)
            .with_context(|| format!("could not resolve {}", start.display()))?;

        for directory in start.ancestors() {
            let path = directory.join("Cargo.toml");
            if !path.is_file() {
                continue;
            }
            let manifest = read_manifest(&path)?;
            if manifest.get("package").is_some() {
                return Ok(Project {
                    root: directory.to_path_buf(),
                    manifest,
                });
            }
        }

        bail!(
            "no Cargo crate found in {} or any parent directory. Run `fprime-wasm init` to create \
             one",
            start.display()
        )
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join("Cargo.toml")
    }

    pub fn name(&self) -> Result<&str> {
        self.manifest
            .get("package")
            .and_then(|package| package.get("name"))
            .and_then(Item::as_str)
            .context("the crate's Cargo.toml has no `package.name`")
    }

    /// Path a sequence's source lives at.
    pub fn sequence_source(&self, name: &str) -> PathBuf {
        self.root.join("src").join("bin").join(format!("{name}.rs"))
    }

    /// Path a sequence's tests live at.
    pub fn test_source(&self, name: &str) -> PathBuf {
        self.test_source_dir().join(format!("{name}.rs"))
    }

    /// Directory holding the sequence tests.
    pub fn test_source_dir(&self) -> PathBuf {
        self.root.join("tests")
    }

    /// Directory the `.wasm` artefacts land in for `profile`.
    pub fn artifact_dir(&self, profile: &str) -> Option<PathBuf> {
        if let Some(target) = std::env::var_os("CARGO_TARGET_DIR") {
            let candidate = PathBuf::from(target).join(TARGET).join(profile);
            return candidate.is_dir().then_some(candidate);
        }
        self.root.ancestors().find_map(|directory| {
            let candidate = directory.join("target").join(TARGET).join(profile);
            candidate.is_dir().then_some(candidate)
        })
    }
}

/// The `.wasm` modules in `directory`, sorted. Used both to check every sequence a build
/// produced and to name the ones a test could have meant.
pub fn modules(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut modules: Vec<PathBuf> = std::fs::read_dir(directory)
        .with_context(|| format!("could not list {}", directory.display()))?
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "wasm")
        })
        .collect();
    modules.sort();
    Ok(modules)
}

fn read_manifest(path: &Path) -> Result<DocumentMut> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("could not read {}", path.display()))?;
    text.parse::<DocumentMut>()
        .with_context(|| format!("{} is not valid TOML", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(manifest: &str) -> Project {
        Project {
            root: PathBuf::from("/tmp/sequences"),
            manifest: manifest.parse().expect("valid TOML"),
        }
    }

    const BASE: &str = r#"
[package]
name = "sequences"
version = "0.1.0"
edition = "2024"

[dependencies]
fprime_core = "1.0.0"
"#;

    #[test]
    fn reads_package_name() {
        assert_eq!(project(BASE).name().expect("a name"), "sequences");
    }

    #[test]
    fn missing_name_is_error() {
        let project = project("[package]\nversion = \"0.1.0\"\n");
        assert!(project.name().is_err());
    }

    #[test]
    fn locates_test_source_under_tests_dir() {
        let project = project(BASE);
        assert_eq!(
            project.test_source("safing"),
            PathBuf::from("/tmp/sequences/tests/safing.rs")
        );
        assert_eq!(
            project.test_source_dir(),
            PathBuf::from("/tmp/sequences/tests")
        );
    }

    #[test]
    fn locates_sequence_source_under_src_bin() {
        let project = project(BASE);
        assert_eq!(
            project.sequence_source("safing"),
            PathBuf::from("/tmp/sequences/src/bin/safing.rs")
        );
    }
}
