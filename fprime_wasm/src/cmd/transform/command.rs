//! `fprime-wasm transform`: the steps a sequence needs after linking, on any `.wasm`,
//! without Cargo: for sequences some other toolchain builds.

use super::{FILE, Transform, header::Header, only, split::Split};
use crate::cli::Transform as Args;
use crate::wasm_opt;
use anyhow::{Result, bail};
use fprime_test::fprime::Fprime;
use spacewasm_tools::Optimizer;

pub fn run(args: &Args) -> Result<()> {
    if args.output.is_some() && args.modules.len() > 1 {
        bail!("`--output` names one module's output; give one module, or none");
    }
    let mut transforms = only(pipeline(args)?, &args.only);
    for input in &args.modules {
        let output = args.output.as_ref().unwrap_or(input);
        super::apply(&mut transforms, input, output)?;
        println!("{:>12} {}", "Transformed", output.display());
    }
    Ok(())
}

/// [`FILE`]'s transforms, in its order.
fn pipeline(args: &Args) -> Result<Vec<Box<dyn Transform>>> {
    let mut transforms: Vec<Box<dyn Transform>> = Vec::new();
    if args.only.is_empty() || args.only.iter().any(|name| name == "split") {
        transforms.push(Box::new(Split {
            optimizer: optimizer(args)?,
        }));
    }
    transforms.push(Box::new(Header));
    debug_assert!(transforms.iter().all(|t| FILE.contains(&t.name())));
    Ok(transforms)
}

/// `wasm-opt` as the linker would run it for `--fprime-version`: its feature set, then
/// `--opt`'s flags.
fn optimizer(args: &Args) -> Result<Option<Optimizer>> {
    let flags: Vec<String> = args.opt.split_whitespace().map(str::to_string).collect();
    if flags == ["none"] {
        return Ok(None);
    }
    if let Some(flag) = flags.iter().find(|flag| is_feature_flag(flag)) {
        bail!("`--opt` sets `{flag}`, but the feature set is the F Prime release's; leave it out");
    }
    let fprime = match &args.fprime_version {
        Some(fprime) => fprime.clone(),
        None => Fprime::configured(None)?.unwrap_or_else(Fprime::latest),
    };
    let program = wasm_opt::program()?;
    Ok(Some(match fprime.older_interpreter() {
        Some(release) => Optimizer::held_to(program, release, &flags),
        None => Optimizer::held(program, &flags),
    }))
}

/// Mirrors the check `spacewasm_tools` makes of `SPACEWASM_OPT`.
fn is_feature_flag(flag: &str) -> bool {
    flag.starts_with("--enable-")
        || flag.starts_with("--disable-")
        || matches!(
            flag,
            "--mvp-features" | "-mvp" | "--all-features" | "-all" | "--detect-features"
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    fn parse(args: &[&str]) -> Args {
        match Cli::try_parse_from(args).expect("parses").command {
            Command::Transform(transform) => transform,
            _ => unreachable!(),
        }
    }

    fn names(args: &Args) -> Vec<&'static str> {
        only(pipeline(args).unwrap(), &args.only)
            .iter()
            .map(|t| t.name())
            .collect()
    }

    #[test]
    fn runs_split_then_header_by_default() {
        let args = parse(&["fprime-wasm", "transform", "a.wasm", "--opt", "none"]);
        assert_eq!(names(&args), FILE);
    }

    #[test]
    fn header_alone_needs_no_wasm_opt() {
        let args = parse(&["fprime-wasm", "transform", "a.wasm", "--only", "header"]);
        assert_eq!(names(&args), ["header"]);
    }

    #[test]
    fn feature_flags_are_refused() {
        let args = parse(&[
            "fprime-wasm",
            "transform",
            "a.wasm",
            "--opt",
            "-Os --enable-simd",
        ]);
        assert!(optimizer(&args).is_err());
    }

    #[test]
    fn only_build_transforms_are_refused() {
        assert!(
            Cli::try_parse_from(["fprime-wasm", "transform", "a.wasm", "--only", "symbols"])
                .is_err()
        );
    }
}
