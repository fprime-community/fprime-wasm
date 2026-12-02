//! What `build` does to each `.wasm` Cargo hands out, after Cargo is done with it.
//!
//! * `symbols` — puts the linker's `.sym` beside the module
//!
//! Cargo copies every module out of its build directory afresh on each build, even one
//! that compiles nothing, so a transform always starts from the linker's output and need
//! not be idempotent.

mod symbols;

use super::cargo::Profile;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// The build the modules came from.
pub struct Build<'a> {
    pub root: &'a Path,
    pub profile: Profile,
}

/// One module, as the transforms before this one left it.
pub struct Module {
    pub path: PathBuf,
    bytes: Vec<u8>,
    changed: bool,
}

impl Module {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Replaces the module; written back once every transform has run.
    #[allow(dead_code)] // No transform rewrites a module yet.
    pub fn set_bytes(&mut self, bytes: Vec<u8>) {
        self.changed |= bytes != self.bytes;
        self.bytes = bytes;
    }
}

pub trait Transform {
    /// For error messages.
    fn name(&self) -> &str;

    /// A problem worth reporting but not worth failing the build on is printed as a
    /// warning; `Err` fails it.
    fn apply(&mut self, build: &Build, module: &mut Module) -> Result<()>;
}

/// Every transform `build` runs, in order. `symbols` comes first: the `.sym` it finds
/// must describe the module byte for byte, so whatever changes the module after it
/// leaves `backtrace` refusing the pair.
pub fn pipeline() -> Vec<Box<dyn Transform>> {
    vec![Box::new(symbols::Symbols::default())]
}

/// Runs `transforms` over each of `modules` in turn.
pub fn run(
    transforms: &mut [Box<dyn Transform>],
    build: &Build,
    modules: &[PathBuf],
) -> Result<()> {
    for path in modules {
        let bytes =
            std::fs::read(path).with_context(|| format!("could not read {}", path.display()))?;
        let mut module = Module {
            path: path.clone(),
            bytes,
            changed: false,
        };
        for transform in transforms.iter_mut() {
            transform
                .apply(build, &mut module)
                .with_context(|| format!("`{}` failed on {}", transform.name(), path.display()))?;
        }
        if module.changed {
            std::fs::write(path, &module.bytes)
                .with_context(|| format!("could not write {}", path.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Append(u8);

    impl Transform for Append {
        fn name(&self) -> &str {
            "append"
        }

        fn apply(&mut self, _: &Build, module: &mut Module) -> Result<()> {
            let mut bytes = module.bytes().to_vec();
            bytes.push(self.0);
            module.set_bytes(bytes);
            Ok(())
        }
    }

    #[test]
    fn transforms_chain_and_write_back_once() {
        let dir =
            std::env::temp_dir().join(format!("fprime-wasm-transform-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("seq.wasm");
        std::fs::write(&path, b"m").unwrap();

        let mut transforms: Vec<Box<dyn Transform>> =
            vec![Box::new(Append(b'1')), Box::new(Append(b'2'))];
        let build = Build {
            root: &dir,
            profile: Profile::Release,
        };
        run(&mut transforms, &build, std::slice::from_ref(&path)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"m12");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unchanged_modules_are_not_rewritten() {
        let mut module = Module {
            path: PathBuf::new(),
            bytes: b"m".to_vec(),
            changed: false,
        };
        module.set_bytes(b"m".to_vec());
        assert!(!module.changed);
    }
}
