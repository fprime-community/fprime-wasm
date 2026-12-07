//! The `fprime-wasm` CLI: argument parsing and printing; behaviour lives in [`fprime_wasm`].

mod add;
mod backtrace;
mod build;
mod cargo;
mod cli;
mod dictionary;
mod init;
mod link;
mod test;
mod transform;
mod verify;
mod wasm_opt;

use clap::Parser;
use cli::{Cli, Command};
use std::process::ExitCode;

fn main() -> ExitCode {
    // A scaffolded project names this binary as Cargo's `linker`, so `spacewasm` need not
    // be installed as well, and the link validates against the interpreter `verify` runs.
    // rustc passes the linker's arguments alone; they are `link`'s.
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let cli = if link::invoked_by_rustc(&args) {
        Cli::parse_from(link::as_subcommand(args))
    } else {
        Cli::parse()
    };
    let result = match cli.command {
        Command::Init(args) => init::run(&args),
        Command::Add(args) => add::run(&args),
        Command::Build(args) => build::run(&args),
        Command::Test(args) => test::run(&args),
        Command::Verify(args) => verify::run(&args),
        Command::Backtrace(args) => backtrace::run(&args),
        Command::Transform(args) => transform::command::run(&args),
        Command::Link(args) => link::run(&args),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}
