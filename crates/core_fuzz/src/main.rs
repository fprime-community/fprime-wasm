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
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage: core_fuzz [--seconds S] [--cases N] [--start SEED] [--family F,...]
                 [--ignore CATEGORY,...] [--target-dir DIR] [--big-stack DIR]
                 [--repro SEED]

Build the probes first, into a target dir of their own:
    cargo build --release --target wasm32v1-none -p probes --target-dir target/probes

--seconds    stop after this long (default 60 unless --cases is given)
--cases      stop after this many cases
--start      first case seed (default 1); each case's seed is the one after the last
--family     serial, telemetry, parameter, command, time (default all)
--ignore     finding categories to look past, e.g. non-utf8-accepted: a case is judged
             by the first thing it gets wrong that is not one of these
--repro      run one seed and print everything about it; give the same --family and
             --ignore
--target-dir target dir the probes were built into (default target/probes)
--big-stack  target dir of a build of the probes with a larger guest stack (default
             <target-dir>-8k), to tell a stack overflow from any other memory trap:
    cargo build --release --target wasm32v1-none -p probes --target-dir target/probes-8k \\
        --config 'target.wasm32v1-none.rustflags=[\"-Clink-args=-zstack-size=8192\"]'";

/// Every flag; each takes a value.
const FLAGS: &[&str] = &[
    "--seconds",
    "--cases",
    "--start",
    "--family",
    "--ignore",
    "--target-dir",
    "--big-stack",
    "--repro",
];

struct Options {
    seconds: Option<Duration>,
    cases: Option<u64>,
    start: u64,
    families: Vec<Family>,
    ignore: BTreeSet<String>,
    target_dir: PathBuf,
    big_stack: Option<PathBuf>,
    repro: Option<u64>,
}

fn parse() -> Result<Options, String> {
    let mut options = Options {
        seconds: None,
        cases: None,
        start: 1,
        families: Family::ALL.to_vec(),
        ignore: BTreeSet::new(),
        target_dir: workspace().join("target/probes"),
        big_stack: None,
        repro: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--help" || flag == "-h" {
            return Err(USAGE.to_string());
        }
        if !FLAGS.contains(&flag.as_str()) {
            return Err(format!("unexpected argument `{flag}`\n\n{USAGE}"));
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
                options.seconds = Some(seconds(&value).ok_or_else(|| {
                    format!("`--seconds` needs a length of time in seconds, not `{value}`")
                })?)
            }
            "--cases" => options.cases = Some(number(&value)?),
            "--start" => options.start = number(&value)?,
            "--repro" => options.repro = Some(number(&value)?),
            "--target-dir" => options.target_dir = PathBuf::from(value),
            "--big-stack" => options.big_stack = Some(PathBuf::from(value)),
            "--ignore" => {
                options.ignore = list(&value)
                    .map(|name| {
                        if oracle::CATEGORIES.contains(&name) {
                            Ok(name.to_string())
                        } else {
                            Err(format!(
                                "no category `{name}`; there are {}",
                                oracle::CATEGORIES.join(", ")
                            ))
                        }
                    })
                    .collect::<Result<_, _>>()?
            }
            "--family" => {
                options.families = list(&value)
                    .map(|name| Family::parse(name).ok_or_else(|| format!("no family `{name}`")))
                    .collect::<Result<_, _>>()?
            }
            _ => unreachable!("`{flag}` is in FLAGS"),
        }
    }
    if options.seconds.is_none() && options.cases.is_none() {
        options.seconds = Some(Duration::from_secs(60));
    }
    Ok(options)
}

/// The names in a comma-separated flag value, whatever the spacing.
fn list(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// A `--seconds` value: a length of time that is not negative, not NaN, and ends at an
/// instant the clock can name.
fn seconds(value: &str) -> Option<Duration> {
    let seconds = Duration::try_from_secs_f64(value.parse().ok()?).ok()?;
    Instant::now().checked_add(seconds).map(|_| seconds)
}

/// The workspace this crate is in, two levels up.
fn workspace() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the crate is in `crates/core_fuzz`")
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

    /// Run `case` and judge it, looking past the categories in `ignore`.
    fn examine(&self, case: &case::Case, ignore: &BTreeSet<String>) -> Vec<oracle::Finding> {
        let mut findings = self.judge(case, ignore);
        findings.retain(|found| !ignore.contains(found.category));
        findings
    }

    /// What `case` gets wrong, which may still include a finding `ignore` names.
    ///
    /// A memory trap, or a run whose only fault was to use the whole guest stack, is run
    /// again against the big-stack build. If the trap goes away there, the stack was its
    /// cause: that is one finding, and whatever the big-stack run then gets wrong — which
    /// the overflow hid — is another.
    fn judge(&self, case: &case::Case, ignore: &BTreeSet<String>) -> Vec<oracle::Finding> {
        let report = match self.run(case) {
            Ok(report) => report,
            Err(err) => {
                return vec![oracle::Finding {
                    category: "harness",
                    detail: format!("{}: the interpreter failed: {err}", case.label),
                }];
            }
        };
        let found = oracle::check(case, &report, ignore);
        let memory_trap = |r: &interpreter::Report| matches!(&r.outcome, interpreter::Outcome::Trapped(why) if why != "Host");
        let trapped = memory_trap(&report);
        // Asked of the run and not of `found`: an ignored category must not keep a trap
        // from the big-stack build, where what the trap hid can be seen.
        if !(trapped || found.as_ref().is_some_and(|f| f.category == "stack")) {
            return found.into_iter().collect();
        }
        let Some(big) = &self.big_stack else {
            return found.into_iter().collect();
        };
        let Ok(big_report) = self.run_module(big, case) else {
            return found.into_iter().collect();
        };
        if memory_trap(&big_report) {
            return found.into_iter().collect();
        }
        let reserved = report.guest_stack.map_or(0, |s| s.reserved);
        let (roomy, needed) = big_report
            .guest_stack
            .map_or((0, 0), |s| (s.reserved, s.used));
        // `used` is the bytes the big-stack run wrote, which is how much stack the case
        // needs only if it is more than the stock stack holds. It can be less: the run
        // may have ended early for another reason, or what overflowed was only read.
        let detail = match (trapped, needed.cmp(&reserved)) {
            (_, Ordering::Greater) | (false, Ordering::Equal) => {
                format!("needs {needed} bytes of guest stack, {reserved} reserved")
            }
            (true, _) => format!(
                "traps with {reserved} bytes of guest stack and not with {roomy}, of which \
                 it wrote {needed}"
            ),
            (false, Ordering::Less) => format!(
                "used all {reserved} bytes of guest stack, but wrote only {needed} of {roomy}"
            ),
        };
        let mut findings = vec![oracle::Finding {
            category: if trapped { "stack-overflow" } else { "stack" },
            detail: format!("{}: {detail} ({:?})", case.label, report.outcome),
        }];
        findings.extend(oracle::check(case, &big_report, ignore));
        findings
    }
}

/// Where a target dir holds `family`'s module.
fn module_path(target_dir: &Path, family: Family) -> PathBuf {
    target_dir
        .join("wasm32v1-none/release")
        .join(format!("{}.wasm", family.module()))
}

/// The sources `module` was built from: the ones cargo lists in the dep-info file it
/// leaves beside each binary. `None` if there is no such file to read, as for a module
/// copied out of its target dir.
fn sources(module: &Path) -> Option<Vec<PathBuf>> {
    let info = std::fs::read_to_string(module.with_extension("d")).ok()?;
    let (_, sources) = info.lines().next()?.split_once(": ")?;
    Some(dep_info_paths(sources))
}

/// The paths in a dep-info rule, which separates them with spaces and escapes their own.
fn dep_info_paths(rule: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut path = String::new();
    let mut chars = rule.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&' ') => {
                chars.next();
                path.push(' ');
            }
            ' ' if !path.is_empty() => paths.push(PathBuf::from(std::mem::take(&mut path))),
            ' ' => {}
            c => path.push(c),
        }
    }
    if !path.is_empty() {
        paths.push(PathBuf::from(path));
    }
    paths
}

/// Why a target dir's probes cannot be used.
enum Unusable {
    /// A module could not be read: which, and why.
    Unread(PathBuf, std::io::Error),
    /// A module is older than this source of it, so it is not what the tree builds now
    /// and its findings would be about older code.
    Stale(PathBuf, PathBuf),
}

/// The modules `families` need from `target_dir`, each checked against its sources.
fn load(target_dir: &Path, families: &[Family]) -> Result<BTreeMap<Family, Vec<u8>>, Unusable> {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut modules = BTreeMap::new();
    let mut unchecked = false;
    for &family in families {
        let path = module_path(target_dir, family);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => return Err(Unusable::Unread(path, err)),
        };
        match (modified(&path), sources(&path)) {
            (Some(built), Some(sources)) => {
                // A source that is gone says nothing: the tree may only have moved.
                let changed = |source: &PathBuf| modified(source).is_some_and(|at| at > built);
                if let Some(source) = sources.into_iter().find(changed) {
                    return Err(Unusable::Stale(path, source));
                }
            }
            _ => unchecked = true,
        }
        modules.insert(family, bytes);
    }
    if unchecked {
        eprintln!(
            "note: cargo's dep-info is not beside the probes in {}, so they cannot be checked \
             against their sources",
            target_dir.display()
        );
    }
    Ok(modules)
}

/// What to tell the user about a stale module in `target_dir`.
fn stale(target_dir: &Path, module: &Path, source: &Path) -> String {
    format!(
        "{} was built before {} last changed; build the probes in {} again (see --help)",
        module.display(),
        source.display(),
        target_dir.display()
    )
}

fn main() -> ExitCode {
    let options = match parse() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };

    let dictionary_path = workspace().join("fprime_dictionary/src/test/RefTopologyDictionary.json");
    let dictionary = fprime_dictionary::parse(&dictionary_path);

    let modules = match load(&options.target_dir, &options.families) {
        Ok(modules) => modules,
        Err(Unusable::Unread(path, err)) => {
            eprintln!("could not read {}: {err}\n\n{USAGE}", path.display());
            return ExitCode::from(2);
        }
        Err(Unusable::Stale(module, source)) => {
            eprintln!("{}", stale(&options.target_dir, &module, &source));
            return ExitCode::from(2);
        }
    };
    let big_dir = options.big_stack.clone().unwrap_or_else(|| {
        // Beside the probes, by name: `target/probes/` gives `target/probes-8k` too.
        let mut name = options
            .target_dir
            .file_name()
            .unwrap_or_default()
            .to_os_string();
        name.push("-8k");
        options.target_dir.with_file_name(name)
    });
    let big_stack = match load(&big_dir, &options.families) {
        Ok(big_stack) => Some(big_stack),
        // It is optional, so one that is not there is only worth a note.
        Err(Unusable::Unread(..)) => None,
        Err(Unusable::Stale(module, source)) => {
            eprintln!("{}", stale(&big_dir, &module, &source));
            return ExitCode::from(2);
        }
    };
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
        return repro(&fuzzer, seed, &options.ignore);
    }

    let started = Instant::now();
    let deadline = options
        .seconds
        .and_then(|seconds| started.checked_add(seconds));
    // (category, label) -> (cases, first seed, detail)
    let mut findings: BTreeMap<(&'static str, String), (u64, u64, String)> = BTreeMap::new();
    let mut ran: BTreeMap<Family, u64> = BTreeMap::new();
    let mut seed = options.start;
    let mut cases = 0u64;
    // A seed picks its family from the list it ran with, and a case is judged by what is
    // not ignored, so a repro needs both as they are here.
    let mut repro_flags = String::new();
    if options.families != Family::ALL {
        let names: Vec<&str> = options.families.iter().map(|f| f.name()).collect();
        repro_flags.push_str(&format!(" --family {}", names.join(",")));
    }
    if !options.ignore.is_empty() {
        let categories: Vec<&str> = options.ignore.iter().map(String::as_str).collect();
        repro_flags.push_str(&format!(" --ignore {}", categories.join(",")));
    }

    loop {
        if options.cases.is_some_and(|n| cases >= n)
            || deadline.is_some_and(|d| Instant::now() >= d)
        {
            break;
        }
        let case = fuzzer.case(seed);
        *ran.entry(case.family).or_default() += 1;
        for found in fuzzer.examine(&case, &options.ignore) {
            let entry = findings
                .entry((found.category, case.label.clone()))
                .or_insert_with(|| {
                    println!(
                        "FINDING [{}] seed {seed}\n  {}\n  repro: --repro {seed}{repro_flags}\n",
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

fn repro(fuzzer: &Fuzzer, seed: u64, ignore: &BTreeSet<String>) -> ExitCode {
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
    let findings = fuzzer.examine(&case, ignore);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dep_info_paths_are_split_on_unescaped_spaces() {
        assert_eq!(
            dep_info_paths("/a/b.rs /my\\ dir/c.rs  /d\\e.rs"),
            ["/a/b.rs", "/my dir/c.rs", "/d\\e.rs"].map(PathBuf::from)
        );
        assert!(dep_info_paths("").is_empty());
    }

    #[test]
    fn lists_ignore_spacing() {
        assert_eq!(
            list("abi-size, stack ,,trap").collect::<Vec<_>>(),
            ["abi-size", "stack", "trap"]
        );
        assert_eq!(list(" ").count(), 0);
    }

    #[test]
    fn seconds_must_be_a_length_of_time() {
        assert_eq!(seconds("1.5"), Some(Duration::from_millis(1500)));
        assert_eq!(seconds("0"), Some(Duration::ZERO));
        for bad in ["-1", "nan", "inf", "1e300", "soon", ""] {
            assert_eq!(seconds(bad), None, "{bad}");
        }
    }
}
