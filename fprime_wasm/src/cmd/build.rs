//! `fprime-wasm build`: compile the sequences to Wasm.

use super::cargo::{Cargo, Profile};
use super::cli::Build;
use super::transform;
use anyhow::{Context, Result};
use fprime_test::project::{Project, TARGET};

pub fn run(args: &Build) -> Result<()> {
    let cwd = std::env::current_dir().context("could not read the current directory")?;
    let project = Project::find(&cwd)?;
    let selection = transform::Selection {
        transforms: &args.transforms,
        bins: &args.transform_bins,
    };
    build(
        &project,
        Profile::from_debug_flag(args.debug),
        &args.cargo,
        &selection,
    )
}

/// Compiles the sequences, then runs the `selection` of [`transform::build_pipeline`] over the
/// `.wasm`s it selects; shared with `test` and `verify`, which need them built first and
/// pass [`transform::Selection::default`]: everything.
pub fn build(
    project: &Project,
    profile: Profile,
    extra: &[String],
    selection: &transform::Selection,
) -> Result<()> {
    let executables = Cargo::new(project.root(), "build")
        .profile(profile)
        .arg("--target")
        .arg(TARGET)
        .args(extra)
        .run_for_executables()?;

    let modules = selection.modules(&executables)?;
    transform::run(&mut selection.pipeline(project.root(), profile), &modules)
}
