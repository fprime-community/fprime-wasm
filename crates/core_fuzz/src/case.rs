//! One fuzz case: which probe runs, what the host feeds it, and — from the model — exactly
//! which calls the guest must make in reply and how its run must end.

use crate::model::{Model, Reject, Ty, Val, code};
use crate::plan::{self, CONTROL_PORT, RESULT_PORT, VALUE_PORT};
use crate::rng::Rng;
use fprime_dictionary::Dictionary;
use fprime_test::interpreter::host::Script;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    Serial,
    Telemetry,
    Parameter,
    Command,
    Time,
}

impl Family {
    pub const ALL: [Family; 5] = [
        Family::Serial,
        Family::Telemetry,
        Family::Parameter,
        Family::Command,
        Family::Time,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Serial => "serial",
            Family::Telemetry => "telemetry",
            Family::Parameter => "parameter",
            Family::Command => "command",
            Family::Time => "time",
        }
    }

    pub fn parse(name: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.name() == name)
    }

    /// The `probes` bin this family's probes are in.
    pub fn module(self) -> String {
        format!("probe_{}", self.name())
    }
}

/// A host call the guest must make, as far as the oracle compares it.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Recv {
        port: i32,
        capacity: u32,
    },
    Telemetry {
        id: i64,
        len: u32,
    },
    Parameter {
        id: i64,
        len: u32,
    },
    Time {
        len: u32,
    },
    Event {
        text: String,
    },
    Send {
        port: i32,
        payload: Vec<u8>,
    },
    Command {
        opcode: u32,
        payload: Vec<u8>,
    },
    /// A call no probe makes, kept so the oracle can name it.
    Other(String),
}

/// How the run must end.
#[derive(Clone, Debug, PartialEq)]
pub enum End {
    /// `exit(0)` or a return from `main`.
    Nominal,
    Panic(i32),
    /// The host refuses a value longer than the buffer the guest offered.
    HostTrap,
    /// A string's bytes were not UTF-8; see [`Reject::NonUtf8`]. Wanted: `InvalidStatus`.
    NonUtf8,
    /// A command response outside `Fw::CmdResponse`. Wanted: `InvalidStatus`, as `prm` does
    /// for a status it does not know.
    BadResponse,
}

/// What the host feeds the guest. Also the [`Script`] the run consults.
#[derive(Clone, Debug, Default)]
pub struct Inputs {
    pub serial: HashMap<i32, VecDeque<Vec<u8>>>,
    /// Channel id, value bytes, status.
    pub telemetry: Option<(i64, Vec<u8>, i32)>,
    pub parameter: Option<(i64, Vec<u8>, i32)>,
    pub response: Option<i32>,
    pub times: VecDeque<Vec<u8>>,
}

impl Script for Inputs {
    fn serial_recv(&mut self, port: i32, _blocking: bool) -> Option<Vec<u8>> {
        self.serial.get_mut(&port)?.pop_front()
    }

    fn telemetry(&mut self, id: i64) -> Option<Vec<u8>> {
        self.telemetry
            .as_ref()
            .filter(|(i, ..)| *i == id)
            .map(|(_, v, _)| v.clone())
    }

    fn telemetry_status(&mut self, id: i64) -> Option<i32> {
        self.telemetry
            .as_ref()
            .filter(|(i, ..)| *i == id)
            .map(|t| t.2)
    }

    fn parameter(&mut self, id: i64) -> Option<Vec<u8>> {
        self.parameter
            .as_ref()
            .filter(|(i, ..)| *i == id)
            .map(|(_, v, _)| v.clone())
    }

    fn parameter_status(&mut self, id: i64) -> Option<i32> {
        self.parameter
            .as_ref()
            .filter(|(i, ..)| *i == id)
            .map(|p| p.2)
    }

    fn command(&mut self, _opcode: u32, _payload: &[u8]) -> Option<i32> {
        self.response
    }

    fn time_bytes(&mut self) -> Option<Vec<u8>> {
        self.times.pop_front()
    }
}

pub struct Case {
    pub family: Family,
    pub index: usize,
    /// What the probe exercises, for a report: `serial Ref.ScalarStruct`.
    pub label: String,
    pub inputs: Inputs,
    pub want: Vec<Want>,
    pub end: End,
}

/// `fprime_core::CmdResponse`'s variants, as `Debug` prints them, by value.
const RESPONSES: &[&str] = &[
    "Ok",
    "InvalidOpcode",
    "ValidationError",
    "FormatError",
    "ExecutionError",
    "Busy",
    "Cleared",
];

/// Every probe the `probes` modules hold, resolved against the model.
pub struct Probes {
    pub model: Model,
    serial: Vec<(String, Ty)>,
    telemetry: Vec<(String, i64, Ty)>,
    parameters: Vec<(String, i64, Ty)>,
    commands: Vec<(String, u32, Vec<Ty>)>,
    time: Ty,
}

impl Probes {
    pub fn new(dictionary: &Dictionary) -> Probes {
        let model = Model::new(dictionary);
        let label =
            |t: &fprime_dictionary::TypeName| fprime_dictionary::naming::type_label(dictionary, t);
        let serial = plan::serial_types(dictionary)
            .iter()
            .map(|t| (label(t), model.ty(dictionary, t)))
            .collect();
        let telemetry = dictionary
            .telemetry_channels
            .iter()
            .map(|c| {
                (
                    c.name.clone(),
                    c.id as i64,
                    model.ty(dictionary, &c.type_name),
                )
            })
            .collect();
        let parameters = dictionary
            .parameters
            .iter()
            .map(|p| {
                (
                    p.name.clone(),
                    p.id as i64,
                    model.ty(dictionary, &p.type_name),
                )
            })
            .collect();
        let commands = dictionary
            .commands
            .iter()
            .map(|c| {
                let args = c
                    .formal_params
                    .iter()
                    .map(|p| model.ty(dictionary, &p.type_name))
                    .collect();
                (c.name.clone(), c.opcode as u32, args)
            })
            .collect();
        let time = model.ty(
            dictionary,
            &fprime_dictionary::TypeName::QualifiedIdentifier {
                name: "Fw.TimeValue".into(),
            },
        );
        Probes {
            model,
            serial,
            telemetry,
            parameters,
            commands,
            time,
        }
    }

    pub fn count(&self, family: Family) -> usize {
        match family {
            Family::Serial => self.serial.len(),
            Family::Telemetry => self.telemetry.len(),
            Family::Parameter => self.parameters.len(),
            Family::Command => self.commands.len(),
            Family::Time => 1,
        }
    }

    pub fn case(&self, family: Family, index: usize, rng: &mut Rng) -> Case {
        let mut c = Case {
            family,
            index,
            label: String::new(),
            inputs: Inputs::default(),
            want: Vec::new(),
            end: End::Nominal,
        };
        if family != Family::Time {
            // Every probe but the clock's starts by reading which probe it is.
            c.queue(CONTROL_PORT, (index as u32).to_be_bytes().to_vec());
            c.want.push(Want::Recv {
                port: CONTROL_PORT,
                capacity: 4,
            });
        }
        let end = match family {
            Family::Serial => self.serial_case(&mut c, rng),
            Family::Telemetry => self.telemetry_case(&mut c, rng),
            Family::Parameter => self.parameter_case(&mut c, rng),
            Family::Command => self.command_case(&mut c, rng),
            Family::Time => self.time_case(&mut c, rng),
        };
        c.end = match end {
            Ok(()) => End::Nominal,
            Err(end) => end,
        };
        c
    }

    fn serial_case(&self, c: &mut Case, rng: &mut Rng) -> Result<(), End> {
        let (label, ty) = &self.serial[c.index];
        c.label = format!("serial {label}");
        let message = self.message(ty, rng, 0.6);
        c.queue(VALUE_PORT, message.clone());
        let value = self.receive(c, ty, &message)?;
        self.report(c, ty, &value);
        Ok(())
    }

    fn telemetry_case(&self, c: &mut Case, rng: &mut Rng) -> Result<(), End> {
        let (name, id, ty) = &self.telemetry[c.index];
        c.label = format!("telemetry {name}");
        let value = self.message(ty, rng, 0.7);
        let wild = rng.next() as i32;
        let status = if rng.chance(0.85) {
            0
        } else {
            *rng.pick(&[1, 2, -1, i32::MIN, wild])
        };
        c.inputs.telemetry = Some((*id, value.clone(), status));
        let value = self.read(
            c,
            ty,
            &value,
            Want::Telemetry {
                id: *id,
                len: self.model.size(ty) as u32,
            },
        )?;
        if status != 0 {
            return Err(End::Panic(code::TLM_INVALID));
        }
        let value = self.decode(ty, &value)?;
        self.report(c, ty, &value);
        Ok(())
    }

    fn parameter_case(&self, c: &mut Case, rng: &mut Rng) -> Result<(), End> {
        let (name, id, ty) = &self.parameters[c.index];
        c.label = format!("parameter {name}");
        let value = self.message(ty, rng, 0.7);
        let wild = rng.next() as i32;
        let status = match rng.below(12) {
            0..=6 => 1, // VALID
            7 | 8 => 3, // DEFAULT
            9 => 0,     // UNINIT
            10 => 2,    // INVALID
            _ => *rng.pick(&[-1, 4, i32::MAX, wild]),
        };
        c.inputs.parameter = Some((*id, value.clone(), status));
        let value = self.read(
            c,
            ty,
            &value,
            Want::Parameter {
                id: *id,
                len: self.model.size(ty) as u32,
            },
        )?;
        match status {
            1 | 3 => {}
            0 => return Err(End::Panic(code::PRM_UNINIT)),
            2 => return Err(End::Panic(code::PRM_INVALID)),
            _ => return Err(End::Panic(code::INVALID_STATUS)),
        }
        let value = self.decode(ty, &value)?;
        self.report(c, ty, &value);
        Ok(())
    }

    fn command_case(&self, c: &mut Case, rng: &mut Rng) -> Result<(), End> {
        let (name, opcode, args) = &self.commands[c.index];
        c.label = format!("command {name}");
        // Each argument arrives as its own message; mostly well-formed, so the probe reaches
        // the command.
        let messages: Vec<Vec<u8>> = args.iter().map(|ty| self.message(ty, rng, 0.9)).collect();
        for message in &messages {
            c.queue(VALUE_PORT, message.clone());
        }
        let mut payload = Vec::new();
        for (ty, message) in args.iter().zip(&messages) {
            let value = self.receive(c, ty, message)?;
            self.model.encode(ty, &value, &mut payload);
        }

        let wild = rng.next() as i32;
        let response = match rng.below(10) {
            0..=5 => 0,
            6..=8 => 1 + rng.below(6) as i32,
            _ => *rng.pick(&[-1, 7, 255, 256, i32::MIN, i32::MAX, wild]),
        };
        c.inputs.response = Some(response);
        c.want.push(Want::Command {
            opcode: *opcode,
            payload,
        });
        let Some(name) = usize::try_from(response)
            .ok()
            .and_then(|r| RESPONSES.get(r))
        else {
            return Err(End::BadResponse);
        };
        c.want.push(Want::Event {
            text: name.to_string(),
        });
        c.want.push(Want::Send {
            port: RESULT_PORT,
            payload: response.to_be_bytes().to_vec(),
        });
        Ok(())
    }

    fn time_case(&self, c: &mut Case, rng: &mut Rng) -> Result<(), End> {
        c.label = "time Fw.TimeValue".to_string();
        let ty = &self.time;
        let size = self.model.size(ty);
        let a = self.model.generate(ty, rng);
        let mut b = self.model.generate(ty, rng);
        if let (Val::Struct(a), Val::Struct(b)) = (&a, &mut b) {
            // Usually the same base and context, so the comparison is reached.
            if rng.chance(0.8) {
                b[0] = a[0].clone();
                b[1] = a[1].clone();
            }
            // And sometimes the same seconds, so the microseconds decide it.
            if rng.chance(0.3) {
                b[2] = a[2].clone();
            }
        }
        let mut readings = Vec::new();
        for value in [&a, &b] {
            let mut bytes = Vec::new();
            self.model.encode_fuzzed(
                ty,
                value,
                if rng.chance(0.2) { 0.2 } else { 0.0 },
                rng,
                &mut bytes,
            );
            if rng.chance(0.05) {
                bytes.truncate(rng.below(bytes.len() + 1));
            }
            if rng.chance(0.03) {
                bytes.push(rng.byte());
            }
            c.inputs.times.push_back(bytes.clone());
            readings.push(bytes);
        }

        let mut decoded = Vec::new();
        for bytes in &readings {
            // `time` is recorded before the host writes, so even a refused value shows it.
            c.want.push(Want::Time { len: size as u32 });
            if bytes.len() > size {
                return Err(End::HostTrap);
            }
            decoded.push(self.decode(ty, &pad(bytes, size))?);
        }
        self.report_event(c, ty, &decoded[0]);

        let (Val::Struct(a), Val::Struct(b)) = (&decoded[0], &decoded[1]) else {
            unreachable!("Fw.TimeValue is a struct");
        };
        if a[0] != b[0] {
            return Err(End::Panic(code::TIME_BASE_INCOMPARABLE));
        }
        if a[1] != b[1] {
            return Err(End::Panic(code::TIME_CONTEXT_INCOMPARABLE));
        }
        let le = (int(&a[2]), int(&a[3])) <= (int(&b[2]), int(&b[3]));
        c.want.push(Want::Send {
            port: RESULT_PORT,
            payload: vec![if le {
                self.model.true_byte
            } else {
                self.model.false_byte
            }],
        });
        Ok(())
    }

    // --- Pieces ---------------------------------------------------------------------------

    /// A serialized value of `ty` for the host to deliver: `clean` of the time well-formed,
    /// otherwise corrupted in one of several ways the guest must cope with.
    fn message(&self, ty: &Ty, rng: &mut Rng, clean: f64) -> Vec<u8> {
        let size = self.model.size(ty);
        let value = self.model.generate(ty, rng);
        let mut bytes = Vec::new();
        if rng.chance(clean) {
            self.model.encode(ty, &value, &mut bytes);
            return bytes;
        }
        match rng.below(5) {
            0 | 1 => self.model.encode_fuzzed(ty, &value, 0.2, rng, &mut bytes),
            2 => {
                self.model.encode(ty, &value, &mut bytes);
                bytes.truncate(rng.below(bytes.len() + 1));
            }
            3 => {
                self.model.encode(ty, &value, &mut bytes);
                let extra = 1 + rng.below(size.max(1) + 8);
                bytes.extend(rng.bytes(extra));
            }
            _ => {
                let len = rng.below(2 * size + 9);
                bytes = rng.bytes(len);
            }
        }
        bytes
    }

    /// The guest receives `message` as a `ty` on the value port.
    fn receive(&self, c: &mut Case, ty: &Ty, message: &[u8]) -> Result<Val, End> {
        let size = self.model.size(ty);
        // Recorded even when the host refuses the message.
        c.want.push(Want::Recv {
            port: VALUE_PORT,
            capacity: size as u32,
        });
        if message.len() > size {
            return Err(End::HostTrap);
        }
        self.decode(ty, message)
    }

    /// The guest reads a telemetry or parameter value into a buffer of `ty`'s size: a value
    /// longer than that traps before the call is recorded, a shorter one is zero-padded.
    fn read(&self, c: &mut Case, ty: &Ty, value: &[u8], call: Want) -> Result<Vec<u8>, End> {
        let size = self.model.size(ty);
        if value.len() > size {
            return Err(End::HostTrap);
        }
        c.want.push(call);
        Ok(pad(value, size))
    }

    fn decode(&self, ty: &Ty, bytes: &[u8]) -> Result<Val, End> {
        self.model
            .decode(ty, bytes, &mut 0)
            .map_err(|reject| match reject {
                Reject::Panic(code) => End::Panic(code),
                Reject::NonUtf8 => End::NonUtf8,
            })
    }

    /// What every value probe does with a value it accepted: an event with its `Debug` text,
    /// then the value echoed back on the value port.
    fn report(&self, c: &mut Case, ty: &Ty, value: &Val) {
        self.report_event(c, ty, value);
        let mut payload = Vec::new();
        self.model.encode(ty, value, &mut payload);
        c.want.push(Want::Send {
            port: VALUE_PORT,
            payload,
        });
    }

    /// The probe's events for a value: its `Debug` text, then its `Display` text if it has one.
    fn report_event(&self, c: &mut Case, ty: &Ty, value: &Val) {
        c.want.push(Want::Event {
            text: self.model.debug(ty, value),
        });
        if let Some(text) = self.model.display(ty, value) {
            c.want.push(Want::Event { text });
        }
    }
}

impl Case {
    fn queue(&mut self, port: i32, message: Vec<u8>) {
        self.inputs
            .serial
            .entry(port)
            .or_default()
            .push_back(message);
    }
}

fn int(value: &Val) -> i128 {
    match value {
        Val::Int(v) => *v,
        other => panic!("expected an integer, found {other:?}"),
    }
}

fn pad(bytes: &[u8], size: usize) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out.resize(size.max(bytes.len()), 0);
    out
}
