//! `core_fuzz`: runs the `probes` modules against a host that feeds them random, extreme and
//! malformed values, and checks each run against an independent model of what `fprime_core`
//! must do. See `README.md`.

mod case;
mod model;
mod oracle;
// Its Rust-spelling helpers are for `probes`' build script, which includes this file too.
#[allow(dead_code)]
mod plan;
mod rng;

use case::{Family, Inputs, Probes};
use fprime_test::interpreter::{self, Limits, host::script};
use rng::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage: core_fuzz [--seconds S] [--cases N] [--start SEED] [--family F,...]
                 [--ignore CATEGORY,...] [--target-dir DIR] [--repro SEED]

Build the probes first:
    cargo build --release --target wasm32v1-none -p probes

--seconds   stop after this long (default 60 unless --cases is given)
--cases     stop after this many cases
--start     first case seed (default 1); each case's seed is the one after the last
--family    serial, telemetry, parameter, command, time (default all)
--ignore    finding categories not to report, e.g. non-utf8-accepted
--repro     run one seed and print everything about it; give the same --family
--big-stack target dir of a build of the probes with a larger guest stack (default
            <target-dir>/probes-8k), to tell a stack overflow from any other memory trap:
    cargo build --release --target wasm32v1-none -p probes --target-dir target/probes-8k \\
        --config 'target.wasm32v1-none.rustflags=[\"-Clink-args=-zstack-size=8192\"]'";

struct Options {
    seconds: Option<f64>,
    cases: Option<u64>,
    start: u64,
    families: Vec<Family>,
    ignore: BTreeSet<String>,
    target_dir: PathBuf,
    big_stack: Option<PathBuf>,
    repro: Option<u64>,
}

fn parse() -> Result<Options, String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut options = Options {
        seconds: None,
        cases: None,
        start: 1,
        families: Family::ALL.to_vec(),
        ignore: BTreeSet::new(),
        target_dir: manifest.join("../../target"),
        big_stack: None,
        repro: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--help" || flag == "-h" {
            return Err(USAGE.to_string());
        }
        let value = args
            .next()
            .ok_or_else(|| format!("`{flag}` needs a value\n\n{USAGE}"))?;
        let number = |v: &str| {
            v.parse::<u64>()
                .map_err(|_| format!("`{flag}` needs a number, not `{v}`"))
        };
        match flag.as_str() {
            "--seconds" => {
                options.seconds = Some(
                    value
                        .parse()
                        .map_err(|_| format!("`--seconds` needs a number, not `{value}`"))?,
                )
            }
            "--cases" => options.cases = Some(number(&value)?),
            "--start" => options.start = number(&value)?,
            "--repro" => options.repro = Some(number(&value)?),
            "--target-dir" => options.target_dir = PathBuf::from(value),
            "--big-stack" => options.big_stack = Some(PathBuf::from(value)),
            "--ignore" => options.ignore = value.split(',').map(str::to_string).collect(),
            "--family" => {
                options.families = value
                    .split(',')
                    .map(|name| Family::parse(name).ok_or_else(|| format!("no family `{name}`")))
                    .collect::<Result<_, _>>()?
            }
            _ => return Err(format!("unexpected argument `{flag}`\n\n{USAGE}")),
        }
    }
    if options.seconds.is_none() && options.cases.is_none() {
        options.seconds = Some(60.0);
    }
    Ok(options)
}

/// The interpreter limits a probe runs under: the on-board defaults, but with room for the
/// probe modules, which hold a probe for every dictionary type and need more heap than one
/// sequence would.
fn limits() -> Limits {
    Limits {
        heap_pages: 32,
        // Room for the big-stack build's 8 KiB stack on top of its data.
        guest_memory: 64 * 1024,
        ..Limits::default()
    }
}

struct Fuzzer {
    probes: Probes,
    modules: BTreeMap<Family, Vec<u8>>,
    /// The same probes linked with a larger guest stack, when built.
    big_stack: Option<BTreeMap<Family, Vec<u8>>>,
    families: Vec<Family>,
    limits: Limits,
}

impl Fuzzer {
    /// The case `seed` names: the family and probe come from the seed too.
    fn case(&self, seed: u64) -> case::Case {
        let mut rng = Rng::new(seed);
        let family = *rng.pick(&self.families);
        let index = rng.below(self.probes.count(family));
        self.probes.case(family, index, &mut rng)
    }

    fn run(&self, case: &case::Case) -> Result<interpreter::Report, String> {
        self.run_module(&self.modules, case)
    }

    fn run_module(
        &self,
        modules: &BTreeMap<Family, Vec<u8>>,
        case: &case::Case,
    ) -> Result<interpreter::Report, String> {
        let module = modules[&case.family].clone();
        let inputs: Inputs = case.inputs.clone();
        interpreter::run(module, &self.limits, Some(script::shared(inputs)))
            .map_err(|err| format!("{err:#}"))
    }

    /// Run `case` and judge it. A memory trap, or a run that used the whole guest stack, is
    /// run again against the big-stack build. If the trap goes away there, the stack was its
    /// cause: that is one finding, saying how much stack the case needed, and whatever the
    /// big-stack run then gets wrong — which the overflow hid — is another.
    fn examine(&self, case: &case::Case) -> Vec<oracle::Finding> {
        let report = match self.run(case) {
            Ok(report) => report,
            Err(err) => {
                return vec![oracle::Finding {
                    category: "harness",
                    detail: format!("{}: the interpreter failed: {err}", case.label),
                }];
            }
        };
        let Some(found) = oracle::check(case, &report) else {
            return Vec::new();
        };
        let memory_trap = |r: &interpreter::Report| matches!(&r.outcome, interpreter::Outcome::Trapped(why) if why != "Host");
        if !(memory_trap(&report) || found.category == "stack") {
            return vec![found];
        }
        let Some(big) = &self.big_stack else {
            return vec![found];
        };
        let Ok(big_report) = self.run_module(big, case) else {
            return vec![found];
        };
        if memory_trap(&big_report) {
            return vec![found];
        }
        let reserved = report.guest_stack.as_ref().map_or(0, |s| s.reserved);
        let needed = big_report.guest_stack.as_ref().map_or(0, |s| s.used);
        let mut findings = vec![oracle::Finding {
            category: if memory_trap(&report) {
                "stack-overflow"
            } else {
                "stack"
            },
            detail: format!(
                "{}: needs {needed} bytes of guest stack, {reserved} reserved ({:?})",
                case.label, report.outcome
            ),
        }];
        findings.extend(oracle::check(case, &big_report));
        findings
    }
}

fn main() -> ExitCode {
    let options = match parse() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };

    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dictionary_path =
        manifest.join("../../fprime_dictionary/src/test/RefTopologyDictionary.json");
    let dictionary = fprime_dictionary::parse(&dictionary_path);

    let mut modules = BTreeMap::new();
    for &family in &options.families {
        let path = options
            .target_dir
            .join("wasm32v1-none/release")
            .join(format!("{}.wasm", family.module()));
        match std::fs::read(&path) {
            Ok(bytes) => {
                modules.insert(family, bytes);
            }
            Err(err) => {
                eprintln!("could not read {}: {err}\n\n{USAGE}", path.display());
                return ExitCode::from(2);
            }
        }
    }
    let big_dir = options
        .big_stack
        .clone()
        .unwrap_or_else(|| options.target_dir.join("probes-8k"));
    let big_stack = options
        .families
        .iter()
        .map(|&family| {
            let path = big_dir
                .join("wasm32v1-none/release")
                .join(format!("{}.wasm", family.module()));
            std::fs::read(path).ok().map(|bytes| (family, bytes))
        })
        .collect::<Option<BTreeMap<_, _>>>();
    if big_stack.is_none() {
        eprintln!(
            "note: no big-stack build in {}; memory traps will not be told apart from stack \
             overflows (see --help)",
            big_dir.display()
        );
    }
    let fuzzer = Fuzzer {
        probes: Probes::new(&dictionary),
        modules,
        big_stack,
        families: options.families.clone(),
        limits: limits(),
    };

    if let Some(seed) = options.repro {
        return repro(&fuzzer, seed);
    }

    let deadline = options
        .seconds
        .map(|s| Instant::now() + Duration::from_secs_f64(s));
    let started = Instant::now();
    // (category, label) -> (cases, first seed, detail)
    let mut findings: BTreeMap<(&'static str, String), (u64, u64, String)> = BTreeMap::new();
    let mut ran: BTreeMap<Family, u64> = BTreeMap::new();
    let mut seed = options.start;
    let mut cases = 0u64;
    // A seed picks its family from the list it ran with, so a repro needs the same list.
    let family_flag = if options.families == Family::ALL {
        String::new()
    } else {
        let names: Vec<&str> = options.families.iter().map(|f| f.name()).collect();
        format!(" --family {}", names.join(","))
    };

    loop {
        if options.cases.is_some_and(|n| cases >= n)
            || deadline.is_some_and(|d| Instant::now() >= d)
        {
            break;
        }
        let case = fuzzer.case(seed);
        *ran.entry(case.family).or_default() += 1;
        for found in fuzzer
            .examine(&case)
            .into_iter()
            .filter(|f| !options.ignore.contains(f.category))
        {
            let entry = findings
                .entry((found.category, case.label.clone()))
                .or_insert_with(|| {
                    println!(
                        "FINDING [{}] seed {seed}\n  {}\n  repro: --repro {seed}{family_flag}\n",
                        found.category,
                        found.detail.replace('\n', "\n  "),
                    );
                    (0, seed, found.detail.clone())
                });
            entry.0 += 1;
        }
        seed += 1;
        cases += 1;
    }

    let elapsed = started.elapsed().as_secs_f64();
    println!(
        "{cases} cases in {elapsed:.1}s ({:.0}/s), seeds {}..{}",
        cases as f64 / elapsed.max(1e-9),
        options.start,
        seed
    );
    for (family, n) in &ran {
        println!("  {:<10} {n}", family.name());
    }
    if findings.is_empty() {
        println!("no findings");
        return ExitCode::SUCCESS;
    }
    println!("\n{} distinct findings:", findings.len());
    for ((category, label), (n, first, _)) in &findings {
        println!("  {category:<24} {label:<40} {n:>6} cases, first seed {first}");
    }
    ExitCode::FAILURE
}

fn repro(fuzzer: &Fuzzer, seed: u64) -> ExitCode {
    let case = fuzzer.case(seed);
    println!("seed {seed}: {} (probe {})", case.label, case.index);
    println!("inputs:");
    let mut ports: Vec<_> = case.inputs.serial.iter().collect();
    ports.sort_by_key(|(port, _)| **port);
    for (port, messages) in ports {
        for message in messages {
            println!("  serial port {port}: {}", hex(message));
        }
    }
    if let Some((id, value, status)) = &case.inputs.telemetry {
        println!("  telemetry {id:#x}: {} status {status}", hex(value));
    }
    if let Some((id, value, status)) = &case.inputs.parameter {
        println!("  parameter {id:#x}: {} status {status}", hex(value));
    }
    if let Some(response) = case.inputs.response {
        println!("  command response: {response}");
    }
    for time in &case.inputs.times {
        println!("  time: {}", hex(time));
    }
    println!("want:");
    for want in &case.want {
        println!("  {want:?}");
    }
    println!("  then {:?}", case.end);

    let report = match fuzzer.run(&case) {
        Ok(report) => report,
        Err(err) => {
            println!("the interpreter failed: {err}");
            return ExitCode::FAILURE;
        }
    };
    println!("got:");
    for got in oracle::observed(&report) {
        println!("  {got:?}");
    }
    println!("  then {:?}", report.outcome);
    for issue in &report.recording.issues {
        println!("  host: {}", issue.message);
    }
    let findings = fuzzer.examine(&case);
    if findings.is_empty() {
        println!("\nno finding");
        return ExitCode::SUCCESS;
    }
    for found in findings {
        println!(
            "\nFINDING [{}]\n  {}",
            found.category,
            found.detail.replace('\n', "\n  ")
        );
    }
    ExitCode::FAILURE
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "(empty)".to_string();
    }
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
