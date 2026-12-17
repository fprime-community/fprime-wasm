//! The dictionary index a scan resolves names against.

use fprime_dictionary::naming::Namespace;
use fprime_dictionary::{Command, Dictionary};
use std::collections::HashMap;

/// Which kind of item a dotted name is.
pub(super) enum Item<'a> {
    Command(&'a Command),
    Channel,
    Parameter,
}

impl Item<'_> {
    /// The `Desc` namespace this item's descriptor is in.
    pub(super) fn namespace(&self) -> Namespace {
        match self {
            Item::Command(_) => Namespace::Cmd,
            Item::Channel => Namespace::Tlm,
            Item::Parameter => Namespace::Prm,
        }
    }
}

/// What [`Symbols`] stores per name: an [`Item`] with its command as an index, since the
/// command lives in the same struct.
#[derive(Clone, Copy)]
enum Indexed {
    Command(usize),
    Channel,
    Parameter,
}

impl Indexed {
    fn namespace(self) -> Namespace {
        match self {
            Indexed::Command(_) => Namespace::Cmd,
            Indexed::Channel => Namespace::Tlm,
            Indexed::Parameter => Namespace::Prm,
        }
    }
}

/// The parsed dictionary, plus a name lookup over its items — which [`Dictionary`]'s `Vec`s
/// don't offer.
pub(super) struct Symbols {
    pub(super) dictionary: Dictionary,
    /// Every item of each name, a command first: a command, channel and parameter may share
    /// one, being in separate namespaces.
    items: HashMap<String, Vec<Indexed>>,
}

impl Symbols {
    pub(super) fn new(dictionary: Dictionary) -> Self {
        let commands = dictionary
            .commands
            .iter()
            .enumerate()
            .map(|(index, command)| (&command.name, Indexed::Command(index)));
        let channels = dictionary
            .telemetry_channels
            .iter()
            .map(|channel| (&channel.name, Indexed::Channel));
        let parameters = dictionary
            .parameters
            .iter()
            .map(|parameter| (&parameter.name, Indexed::Parameter));

        let mut items: HashMap<String, Vec<Indexed>> = HashMap::new();
        for (name, item) in commands.chain(channels).chain(parameters) {
            items.entry(name.clone()).or_default().push(item);
        }

        Self { dictionary, items }
    }

    /// The item `name` refers to in `namespace`, if any. With no namespace written, a
    /// command wins a name it shares, as an unqualified name is a command in the flight API.
    ///
    /// A name with no `.` is never one: an F Prime item is at least `Component.NAME`, and
    /// matching a single segment would rewrite the author's own locals.
    pub(super) fn item(&self, namespace: Option<Namespace>, name: &str) -> Option<Item<'_>> {
        if !name.contains('.') {
            return None;
        }

        let found = self
            .items
            .get(name)?
            .iter()
            .find(|item| namespace.is_none_or(|namespace| item.namespace() == namespace))?;

        Some(match *found {
            Indexed::Command(index) => Item::Command(&self.dictionary.commands[index]),
            Indexed::Channel => Item::Channel,
            Indexed::Parameter => Item::Parameter,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fprime_dictionary::{TelemetryChannel, TypeName};

    /// The reference dictionary plus a channel named after `CdhCore.cmdDisp.CMD_NO_OP`.
    fn shared_name() -> Symbols {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fprime_dictionary/src/test/RefTopologyDictionary.json");
        let mut dictionary = fprime_dictionary::parse(&path);
        dictionary.telemetry_channels.push(TelemetryChannel {
            name: "CdhCore.cmdDisp.CMD_NO_OP".to_string(),
            type_name: TypeName::Bool,
            id: 0,
            annotation: None,
        });

        Symbols::new(dictionary)
    }

    #[test]
    fn a_shared_name_is_one_item_per_namespace() {
        let symbols = shared_name();
        let name = "CdhCore.cmdDisp.CMD_NO_OP";

        let namespace = |written| symbols.item(written, name).map(|item| item.namespace());
        assert_eq!(namespace(None), Some(Namespace::Cmd));
        assert_eq!(namespace(Some(Namespace::Cmd)), Some(Namespace::Cmd));
        assert_eq!(namespace(Some(Namespace::Tlm)), Some(Namespace::Tlm));
        assert_eq!(namespace(Some(Namespace::Prm)), None);
    }
}
