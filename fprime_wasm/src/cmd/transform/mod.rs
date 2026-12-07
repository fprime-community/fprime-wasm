//! What a sequence needs after linking: run by `build` over what Cargo hands out, and by
//! `transform` over any `.wasm`.
//!
//! * `symbols` — puts the linker's `.sym` beside a Cargo-built module
//! * `split` — the linker's `wasm-opt` and `.sym` split, for a module linked elsewhere
//! * `header` — prefixes the `fp1` section, the CRC32 a loader checks
//! * `crc32` — F Prime's CRC32
//! * `command` — `fprime-wasm transform`
//!
//! Cargo copies every module out of its build directory afresh on each build, even one
//! that compiles nothing, so `build`'s transforms always start from the linker's output.

pub mod command;
mod crc32;
mod header;
mod split;
mod symbols;

use super::cargo::Profile;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// One module, as the transforms before this one left it.
pub struct Module {
    /// Where it will be written; a transform's own files go beside it.
    pub path: PathBuf,
    bytes: Vec<u8>,
    changed: bool,
}

impl Module {
    pub fn new(path: PathBuf, bytes: Vec<u8>) -> Module {
        Module {
            path,
            bytes,
            changed: false,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Replaces the module; written back once every transform has run.
    pub fn set_bytes(&mut self, bytes: Vec<u8>) {
        self.changed |= bytes != self.bytes;
        self.bytes = bytes;
    }
}

pub trait Transform {
    /// What `--transform` and `--only` call it.
    fn name(&self) -> &'static str;

    /// A problem worth reporting but not worth failing on is printed as a warning;
    /// `Err` fails it.
    fn apply(&mut self, module: &mut Module) -> Result<()>;
}

/// `build`'s transforms, in [`build_pipeline`]'s order.
pub const BUILD: [&str; 2] = ["symbols", "header"];
/// `transform`'s, in its order. `split` stands in for `symbols`: no linker ran to write
/// a `.sym` to find.
pub const FILE: [&str; 2] = ["split", "header"];

/// Every transform `build` runs, in order. A `.sym` describes only the module's code, so
/// a transform may change any other section; `header` goes last, so its CRC covers
/// whatever the others changed.
pub fn build_pipeline(root: &Path, profile: Profile) -> Vec<Box<dyn Transform>> {
    vec![
        Box::new(symbols::Symbols::new(root, profile)),
        Box::new(header::Header),
    ]
}

/// `transforms` less those not `named`; none named keeps them all. Order is unchanged.
pub fn only(mut transforms: Vec<Box<dyn Transform>>, named: &[String]) -> Vec<Box<dyn Transform>> {
    if !named.is_empty() {
        transforms.retain(|transform| named.iter().any(|name| name == transform.name()));
    }
    transforms
}

/// What of `build`'s pipeline to run, and on what; empty means all.
#[derive(Default)]
pub struct Selection<'a> {
    /// Transform names, from [`BUILD`].
    pub transforms: &'a [String],
    /// Module file stems: Cargo's binary names.
    pub bins: &'a [String],
}

impl Selection<'_> {
    pub fn pipeline(&self, root: &Path, profile: Profile) -> Vec<Box<dyn Transform>> {
        only(build_pipeline(root, profile), self.transforms)
    }

    /// Those of `modules` selected. `Err` names a selected binary not among them, which
    /// is most likely a typo, or one left out of the build by a Cargo argument.
    pub fn modules(&self, modules: &[PathBuf]) -> Result<Vec<PathBuf>> {
        if self.bins.is_empty() {
            return Ok(modules.to_vec());
        }
        let stem = |path: &PathBuf| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        };
        if let Some(missing) = self.bins.iter().find(|bin| {
            !modules
                .iter()
                .any(|path| stem(path).as_deref() == Some(bin.as_str()))
        }) {
            let built: Vec<String> = modules.iter().filter_map(stem).collect();
            anyhow::bail!(
                "no sequence `{missing}` was built; built: {}",
                if built.is_empty() {
                    "none".to_string()
                } else {
                    built.join(", ")
                }
            );
        }
        Ok(modules
            .iter()
            .filter(|path| stem(path).is_some_and(|stem| self.bins.contains(&stem)))
            .cloned()
            .collect())
    }
}

/// Runs `transforms` over each of `modules` in place.
pub fn run(transforms: &mut [Box<dyn Transform>], modules: &[PathBuf]) -> Result<()> {
    for path in modules {
        apply(transforms, path, path)?;
    }
    Ok(())
}

/// Runs `transforms` over the module at `input`, and writes the result to `output`,
/// which may be `input`.
pub fn apply(transforms: &mut [Box<dyn Transform>], input: &Path, output: &Path) -> Result<()> {
    let bytes =
        std::fs::read(input).with_context(|| format!("could not read {}", input.display()))?;
    let mut module = Module::new(output.to_path_buf(), bytes);
    for transform in transforms.iter_mut() {
        transform
            .apply(&mut module)
            .with_context(|| format!("`{}` failed on {}", transform.name(), input.display()))?;
    }
    if module.changed || input != output {
        std::fs::write(output, &module.bytes)
            .with_context(|| format!("could not write {}", output.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Append(u8);

    impl Transform for Append {
        fn name(&self) -> &'static str {
            "append"
        }

        fn apply(&mut self, module: &mut Module) -> Result<()> {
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
        run(&mut transforms, std::slice::from_ref(&path)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"m12");

        // To another file, the input left as it was.
        let copy = dir.join("out.wasm");
        apply(&mut transforms, &path, &copy).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), b"m1212");
        assert_eq!(std::fs::read(&path).unwrap(), b"m12");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn names(transforms: &[Box<dyn Transform>]) -> Vec<String> {
        transforms
            .iter()
            .map(|transform| transform.name().to_string())
            .collect()
    }

    fn build() -> Vec<Box<dyn Transform>> {
        build_pipeline(Path::new("."), Profile::Release)
    }

    #[test]
    fn names_match_the_pipelines() {
        assert_eq!(names(&build()), BUILD);
    }

    #[test]
    fn selection_keeps_pipeline_order() {
        let both = ["header".to_string(), "symbols".to_string()];
        let selection = Selection {
            transforms: &both,
            bins: &[],
        };
        assert_eq!(
            names(&selection.pipeline(Path::new("."), Profile::Release)),
            BUILD
        );

        let header = ["header".to_string()];
        let selection = Selection {
            transforms: &header,
            bins: &[],
        };
        assert_eq!(
            names(&selection.pipeline(Path::new("."), Profile::Release)),
            ["header"]
        );

        assert_eq!(
            names(&Selection::default().pipeline(Path::new("."), Profile::Release)),
            BUILD
        );
    }

    #[test]
    fn selection_filters_modules_by_bin_name() {
        let modules = [PathBuf::from("t/a.wasm"), PathBuf::from("t/b.wasm")];
        assert_eq!(Selection::default().modules(&modules).unwrap(), modules);

        let b = ["b".to_string()];
        let selection = Selection {
            transforms: &[],
            bins: &b,
        };
        assert_eq!(
            selection.modules(&modules).unwrap(),
            [PathBuf::from("t/b.wasm")]
        );

        let typo = ["c".to_string()];
        let selection = Selection {
            transforms: &[],
            bins: &typo,
        };
        let err = selection.modules(&modules).unwrap_err().to_string();
        assert!(err.contains("`c`") && err.contains("a, b"), "{err}");
    }

    #[test]
    fn unchanged_modules_are_not_rewritten() {
        let mut module = Module::new(PathBuf::new(), b"m".to_vec());
        module.set_bytes(b"m".to_vec());
        assert!(!module.changed);
    }
}
