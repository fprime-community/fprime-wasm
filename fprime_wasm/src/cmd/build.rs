//! `fprime-wasm build`: compile the sequences to Wasm.

use super::cargo::{Cargo, Profile};
use super::cli::Build;
use super::transform;
use anyhow::{Context, Result};
use fprime_test::project::{Project, TARGET};

/// Returns whether cargo succeeded.
pub fn run(args: &Build) -> Result<bool> {
    let cwd = std::env::current_dir().context("could not read the current directory")?;
    let project = Project::find(&cwd)?;
    build(&project, Profile::from_debug_flag(args.debug), &args.cargo)
}

/// Compiles the sequences, then runs [`transform::pipeline`] over each `.wasm`; shared
/// with `test` and `verify`, which need them built first.
pub fn build(project: &Project, profile: Profile, extra: &[String]) -> Result<bool> {
    let (succeeded, executables) = Cargo::new(project.root(), "build")
        .profile(profile)
        .arg("--target")
        .arg(TARGET)
        .args(extra)
        .run_for_executables()?;
    if !succeeded {
        return Ok(false);
    }

    let build = transform::Build {
        root: project.root(),
        profile,
    };
    transform::run(&mut transform::pipeline(), &build, &executables)?;
    Ok(true)
}
