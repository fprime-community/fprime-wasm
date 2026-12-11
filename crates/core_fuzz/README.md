# core_fuzz

Fuzzes `fprime_core`, and the code `fprime_build` and `fprime_macros` generate, by running
real sequences against a host that feeds them random, extreme and malformed values, then
checking every run against an independent model of what the library must do.

## Running

```shell
cargo build -p fprime-wasm
cargo build --release --target wasm32v1-none -p probes --target-dir target/probes
# Optional, but it is what tells a stack overflow from any other memory trap:
cargo build --release --target wasm32v1-none -p probes --target-dir target/probes-8k \
    --config 'target.wasm32v1-none.rustflags=["-Clink-args=-zstack-size=8192"]'
cargo run --release -p core_fuzz -- --seconds 60
```

The probes get a target dir of their own because they are not sequences to fly: they need
more heap than the on-board limits `fprime-wasm verify` checks the modules in
`target/wasm32v1-none/release` against. `core_fuzz` does not build them, but it refuses to
run a module older than one of the sources cargo's dep-info lists beside it, so a fix to
the library is never judged on probes built before it: build both sets again. That is as
far as the check goes: it does not see a change of compiler flags or of the linker, and a
module copied elsewhere without its `.d` file is run as it is, with a note.

Every finding prints the seed that found it; `--repro SEED` reruns that one case and prints
its inputs, the calls the model wanted, the calls the guest made and how the run ended. A
seed chooses its probe from the families being fuzzed, so repeat any `--family` too.
`--ignore CATEGORY,...` looks past categories already understood: a case is judged by the
first thing it gets wrong that is not ignored, so an ignored difference does not hide a
later one (which may be its effect). Repeat it for a repro as well. It exits non-zero if it
found anything.

## How it works

**Probes.** `crates/probes` builds five modules from the dictionary: `probe_serial` (one
probe per primitive, a few strings, and every dictionary type), `probe_telemetry`,
`probe_parameter`, `probe_command` (one per dictionary point) and `probe_time`. A probe reads
its index from serial port 4, reads a value through one part of the library, emits its
`Debug` (and, where it has one, `Display`) text with `messagef!`, and echoes it back. The
list and its order are in `src/plan.rs`, which the probes' build script includes too.

**The host** (`src/case.rs`) is `fprime_test`'s interpreter with a script that answers every
read with a value from the model: usually well-formed and at the edges (extreme integers,
NaNs and subnormals, strings full and full of characters `Debug` escapes), sometimes
corrupted (a bad bool or enum, a string longer than its capacity or its bytes, bytes that
are not UTF-8, a message truncated, padded or random), with telemetry and parameter
statuses and command responses inside and outside the ones defined.

**The model** (`src/model.rs`) is written from the dictionary and F Prime's serialization
rules, not from `fprime_core`, so a bug the two shared would not hide itself. For each case
it says which calls the guest must make — down to the size of each buffer it offers, the
event text and the bytes it sends — and how the run must end: normally, with a particular
`PanicCode`, or with the host refusing a value too big for the buffer.

**The oracle** (`src/oracle.rs`) compares the two. None of its checks is about a particular
bug: a buffer of the wrong size, wrong event text, wrong bytes on the wire, an unexplained
`panic(0)` or a trap are findings whatever caused them. A memory trap is rerun against the
big-stack build; if it does not trap there, the finding is a `stack-overflow` with the
stack the case used there, and anything the big-stack run then gets wrong is reported too.

## Categories

| Category | Meaning |
|---|---|
| `abi-size` | The guest offered the host a buffer of a size other than the type's wire size |
| `rust-panic` | `panic(0)`: the library panicked without a named code |
| `stack-overflow` | Trapped with the stock 512-byte guest stack, and not with 8 KiB |
| `stack` | Used the whole guest stack, and did not trap for it |
| `trap` | Any other trap |
| `panic-code` | Panicked, but with a code other than the model's |
| `missed-panic` | Should have refused a value and did not |
| `event-text` | An event that is not the value's text, nor a clean cut of it |
| `echo` | Sent back bytes other than the value's encoding |
| `command-encoding` | Dispatched a command whose bytes are not its arguments' encoding |
| `non-utf8-accepted` | Accepted a string that is not UTF-8 and ran on (open question: F Prime strings are bytes) |
| `cmd-response-unchecked` | Accepted a command response outside `Fw::CmdResponse` and ran on |
| `trace`, `hang`, `harness` | Any other difference in calls; a run that never ended; the interpreter failing |

## Limits

The probes are fixed code, so they see only their own code generation: how much stack a
`messagef!` of a float needs, for one, depends on what it is inlined into. Generated
sequences and builds at other optimisation levels would reach more of that.
