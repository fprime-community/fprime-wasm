//! `fprime-wasm link`: what Cargo runs as the project's `linker`.
//!
//! Cargo's `linker` is a program with no arguments of its own, so rustc invokes this
//! binary with the linker's arguments alone, and [`invoked_by_rustc`] recognises them
//! and routes them here. Run by hand, `fprime-wasm link -- <ARGS>` does the same.
//!
//! The link itself is `spacewasm_tools`'; this points it at the bundled `wasm-opt`, and
//! holds it to the F Prime `[env] FPRIME_VERSION` names.

use super::cli::Link;
use super::wasm_opt;
use anyhow::{Result, anyhow, bail};
use std::ffi::OsString;

/// Whether `args`, without the program name, are rustc invoking its linker.
///
/// rustc treats a linker whose name it does not recognise as the target's default
/// flavor, `wasm-lld` for every wasm target, and starts every command line for that
/// flavor with `-flavor wasm` (`Command::lld`, in rustc_codegen_ssa/src/back/command.rs),
/// before the arguments it moves into an `@file` when the command line is too long. No
/// subcommand or flag of this tool is spelt `-flavor`.
pub fn invoked_by_rustc(args: &[OsString]) -> bool {
    matches!(args, [flag, flavor, ..] if flag == "-flavor" && flavor == "wasm")
}

/// The command line `args` stand for, when [`invoked_by_rustc`]: `link`, then
/// everything after `--`, so that no linker argument is taken for one of ours.
pub fn as_subcommand(args: Vec<OsString>) -> Vec<OsString> {
    let mut argv: Vec<OsString> = vec!["fprime-wasm".into(), "link".into(), "--".into()];
    argv.extend(args);
    argv
}

/// `Err` if the link failed. The linker prints why it failed itself.
pub fn run(args: &Link) -> Result<()> {
    wasm_opt::select_for_link(&args.args)?;
    let release = fprime_test::fprime::Fprime::configured(None)?
        .and_then(|fprime| fprime.older_interpreter());
    match spacewasm_tools::link_for(&args.args, release) {
        Ok(true) => Ok(()),
        Ok(false) => bail!("the linker failed"),
        Err(err) => Err(anyhow!("{err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn recognises_rustcs_wasm_linker_command_line() {
        // As captured from rustc 1.99 linking for wasm32v1-none.
        assert!(invoked_by_rustc(&args(&[
            "-flavor", "wasm", "--export", "f", "-o", "a.wasm", "-O3"
        ])));
        // rustc's fallback when the command line is too long.
        assert!(invoked_by_rustc(&args(&[
            "-flavor",
            "wasm",
            "@/tmp/linker-arguments"
        ])));
    }

    #[test]
    fn leaves_everything_else_to_the_cli() {
        assert!(!invoked_by_rustc(&args(&[])));
        assert!(!invoked_by_rustc(&args(&["build"])));
        assert!(!invoked_by_rustc(&args(&["-flavor"])));
        // Another flavor is another target, which this links nothing for.
        assert!(!invoked_by_rustc(&args(&["-flavor", "gnu", "-o", "a.out"])));
    }

    #[test]
    fn linker_arguments_reach_the_subcommand_untouched() {
        use super::super::cli::{Cli, Command};
        use clap::Parser;
        let linker = args(&[
            "-flavor", "wasm", "-h", "--help", "-o", "a.wasm", "--", "-O3",
        ]);
        let cli = Cli::try_parse_from(as_subcommand(linker.clone())).expect("parses");
        match cli.command {
            Command::Link(link) => assert_eq!(link.args, linker),
            _ => panic!("not `link`"),
        }
    }

    #[test]
    fn link_runs_by_hand_too() {
        use super::super::cli::{Cli, Command};
        use clap::Parser;
        let cli =
            Cli::try_parse_from(["fprime-wasm", "link", "--", "-flavor", "wasm"]).expect("parses");
        assert!(
            matches!(cli.command, Command::Link(link) if link.args == args(&["-flavor", "wasm"]))
        );
        assert!(Cli::try_parse_from(["fprime-wasm", "link"]).is_err());
    }
}
