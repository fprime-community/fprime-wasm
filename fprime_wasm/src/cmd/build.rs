//! `fprime-wasm build`: compile the sequences to Wasm.

use super::cargo::{Cargo, Profile};
use super::cli::Build;
use super::symbols;
use anyhow::{Context, Result};
use fprime_test::project::{Project, TARGET, WASM_FEATURE};

/// Returns whether cargo succeeded.
pub fn run(args: &Build) -> Result<bool> {
    let cwd = std::env::current_dir().context("could not read the current directory")?;
    let project = Project::find(&cwd)?;
    build(&project, Profile::from_debug_flag(args.debug), &args.cargo)
}

/// Compiles the sequences; shared with `test`, which needs them built first. Each
/// `.wasm` an optimised build gives gets its `.sym` beside it: see [`symbols`].
pub fn build(project: &Project, profile: Profile, extra: &[String]) -> Result<bool> {
    let (succeeded, executables) = Cargo::new(project.root(), "build")
        .profile(profile)
        .arg("--target")
        .arg(TARGET)
        .arg("--features")
        .arg(WASM_FEATURE)
        .args(extra)
        .run_for_executables()?;
    if !succeeded {
        return Ok(false);
    }

    // Only an optimised link splits out symbols; a debug module keeps its DWARF.
    if profile == Profile::Release {
        for module in symbols::collect(project.root(), profile.directory(), &executables)? {
            eprintln!(
                "warning: no symbols found for {}; `fprime-wasm backtrace` will not resolve \
                 it. Is `linker = \"fprime-wasm\"` set in `.cargo/config.toml`?",
                module.display()
            );
        }
    }
    Ok(true)
}
