//! Commands, telemetry channels and parameters grouped by the component definition that
//! declares them.
//!
//! A dictionary flattens a topology into instances, so two instances of one component are
//! two unrelated sets of IDs. The dictionary's `componentInstances` names each instance's
//! component and base ID, and an item's instance is everything before the last `.` of its
//! name. That is enough to emit, in each of `Cmd`, `Tlm` and `Prm`, one struct per component
//! definition holding an instance's base ID, with each item an offset from it:
//!
//! ```ignore
//! pub struct WasmSequencer { pub(crate) base_id: FwIdType }
//! impl WasmSequencer {
//!     #[fprime_command(offset = 0x5)]
//!     pub fn PAUSE(&self) -> fprime_core::CmdResponse {}
//! }
//! ```
//!
//! Each instance is a value of its component's struct: `Ref.wasmSeq.PAUSE()` and
//! `Tlm::Ref.wasmSeq.SequencesFailed()` read as before. The sequencer's struct also lists its
//! instances, the very values the topology's tree holds, so `current()` can pick the one the
//! engine running the sequence is.

use crate::tree::{CodeTree, Definition, Qualifier};
use crate::types::type_name;
use crate::util::{annotate, annotate_with_args, hex_literal, split_identifier, str_to_ident};
use fprime_dictionary::naming::Namespace;
use fprime_dictionary::{ComponentInstance, Dictionary};
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;

/// The component definition whose engine is running the sequence.
const SEQUENCER: &str = "Svc.WasmSequencer";

/// An item of one kind: its full name, its ID, and the accessor stub for it on a struct.
struct Item<'a> {
    name: &'a str,
    id: u64,
    /// Given the attribute naming the offset, the annotated stub.
    stub: Box<dyn Fn(TokenStream) -> TokenStream + 'a>,
}

/// The items of one kind, `Cmd`, `Tlm` or `Prm`, in the dictionary.
fn items<'a>(dict: &'a Dictionary, kind: Namespace) -> Vec<Item<'a>> {
    match kind {
        Namespace::Cmd => dict
            .commands
            .iter()
            .map(|cmd| Item {
                name: &cmd.name,
                id: cmd.opcode,
                stub: Box::new(move |offset| {
                    let (_, method) = split_identifier(&cmd.name);
                    let args = cmd.formal_params.iter().map(|arg| {
                        let name = str_to_ident(&arg.name);
                        let ty = type_name(&arg.type_name);
                        quote! { #name: #ty, }
                    });
                    annotate_with_args(
                        quote! {
                            #[fprime_command(offset = #offset)]
                            pub fn #method(&self, #(#args)*) -> fprime_core::CmdResponse {}
                        },
                        &cmd.annotation,
                        cmd.formal_params
                            .iter()
                            .map(|arg| (arg.name.clone(), arg.annotation.clone()))
                            .collect(),
                    )
                }),
            })
            .collect(),
        Namespace::Tlm => dict
            .telemetry_channels
            .iter()
            .map(|tlm| Item {
                name: &tlm.name,
                id: tlm.id,
                stub: Box::new(move |offset| {
                    let (_, method) = split_identifier(&tlm.name);
                    let ty = type_name(&tlm.type_name);
                    annotate(
                        quote! {
                            #[fprime_telemetry(offset = #offset)]
                            pub fn #method(&self) -> (#ty, crate::Dict::Fw::TimeValue) {}
                        },
                        &tlm.annotation,
                    )
                }),
            })
            .collect(),
        Namespace::Prm => dict
            .parameters
            .iter()
            .map(|prm| Item {
                name: &prm.name,
                id: prm.id,
                stub: Box::new(move |offset| {
                    let (_, method) = split_identifier(&prm.name);
                    let ty = type_name(&prm.type_name);
                    annotate(
                        quote! {
                            #[fprime_parameter(offset = #offset)]
                            pub fn #method(&self) -> #ty {}
                        },
                        &prm.annotation,
                    )
                }),
            })
            .collect(),
    }
}

/// One component definition: its instances, and its items of one kind by offset.
struct Component<'a> {
    /// `Svc.WasmSequencer`.
    name: &'a str,
    instances: Vec<&'a ComponentInstance>,
    items: BTreeMap<u64, Item<'a>>,
}

/// Every component definition in `componentInstances`, with its items of `kind` by offset.
///
/// Panics on a dictionary that contradicts itself: an item on an unlisted instance, an item
/// below its instance's base ID, or two instances disagreeing on what an offset is.
fn components<'a>(dict: &'a Dictionary, kind: Namespace) -> Vec<Component<'a>> {
    let instances: BTreeMap<&str, &ComponentInstance> = dict
        .component_instances
        .iter()
        .map(|instance| (instance.name.as_str(), instance))
        .collect();

    let mut components: BTreeMap<&str, Component<'_>> = BTreeMap::new();
    for instance in &dict.component_instances {
        components
            .entry(&instance.component)
            .or_insert_with(|| Component {
                name: &instance.component,
                instances: vec![],
                items: BTreeMap::new(),
            })
            .instances
            .push(instance);
    }

    for item in items(dict, kind) {
        let (instance_name, short_name) = item
            .name
            .rsplit_once('.')
            .unwrap_or_else(|| panic!("`{}` names no instance", item.name));
        let instance = instances.get(instance_name).unwrap_or_else(|| {
            panic!(
                "`{}` is on instance `{instance_name}`, which `componentInstances` does not list",
                item.name
            )
        });
        let offset = item.id.checked_sub(instance.base_id).unwrap_or_else(|| {
            panic!(
                "`{}` has ID {:#x}, below its instance's base ID {:#x}",
                item.name, item.id, instance.base_id
            )
        });

        let component = components
            .get_mut(instance.component.as_str())
            .expect("every instance's component was entered above");

        match component.items.get(&offset) {
            None => {
                component.items.insert(offset, item);
            }
            Some(first) => {
                let (_, first_name) = first.name.rsplit_once('.').expect("checked above");
                assert_eq!(
                    first_name, short_name,
                    "offset {offset:#x} of `{}` is `{}` on one instance and `{}` on another",
                    instance.component, first.name, item.name
                );
            }
        }
    }

    components.into_values().collect()
}

/// `crate::Cmd::Svc::WasmSequencer`: a component's struct in the tree of `kind`.
fn struct_path(kind: Namespace, component: &str) -> TokenStream {
    let (qualifier, name) = split_identifier(component);
    let tree = str_to_ident(kind.module());
    let modules = qualifier.iter().map(|segment| str_to_ident(segment));
    quote! { crate::#tree::#(#modules::)*#name }
}

/// `crate::Cmd::Ref.wasmSeq`: an instance's value in the tree of `kind`.
fn instance_path(kind: Namespace, instance: &str) -> TokenStream {
    let tree = str_to_ident(kind.module());
    let segments = instance.split('.').map(str_to_ident);
    quote! { crate::#tree::#(#segments).* }
}

/// One component's struct and accessors and, for the sequencer, `INSTANCES` and `current()`.
fn component(kind: Namespace, component: &Component<'_>) -> (Qualifier, TokenStream) {
    let (qualifier, name) = split_identifier(component.name);
    let accessors = component.items.iter().map(|(offset, item)| {
        let offset = hex_literal(*offset);
        (item.stub)(quote! { #offset })
    });

    let current = (component.name == SEQUENCER).then(|| current(kind, component));
    let tokens = quote! {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct #name {
            pub(crate) base_id: crate::Dict::FwIdType,
        }

        impl #name {
            #(#accessors)*
        }

        #current
    };

    (qualifier, tokens)
}

/// `INSTANCES`, the topology's own values for each instance, and `current()` over them.
fn current(kind: Namespace, component: &Component<'_>) -> TokenStream {
    let count = proc_macro2::Literal::usize_unsuffixed(component.instances.len());
    let instances = component
        .instances
        .iter()
        .map(|instance| instance_path(kind, &instance.name));

    quote! {
        impl WasmSequencer {
            /// Every instance in the topology, as the topology's own constants.
            pub const INSTANCES: [Self; #count] = [#(#instances),*];

            /// The engine running this sequence, or `None` when it is not one of
            /// [`Self::INSTANCES`] — a module built against a different topology.
            pub fn try_current() -> Option<Self> {
                let base_id = fprime_core::engine_base_id();
                Self::INSTANCES
                    .into_iter()
                    .find(|instance| instance.base_id as u64 == base_id)
            }

            /// The engine running this sequence.
            ///
            /// Fails the sequence with `PanicCode::UnknownEngine` if it is not one of
            /// [`Self::INSTANCES`].
            pub fn current() -> Self {
                match Self::try_current() {
                    Some(engine) => engine,
                    None => fprime_core::panic(fprime_core::PanicCode::UnknownEngine),
                }
            }
        }
    }
}

/// `u64::from(Ref.wasmSeq)`: a sequencer instance's base ID, in each of `Cmd`, `Tlm` and
/// `Prm`, for the descriptors and so for tests alone.
///
/// `None` without the sequencer's struct, which [`tree`] emits only for a dictionary listing
/// an instance of it in `componentInstances`.
pub fn engine_ids(dict: &Dictionary) -> Option<TokenStream> {
    if !dict
        .component_instances
        .iter()
        .any(|instance| instance.component == SEQUENCER)
    {
        return None;
    }

    let impls = [Namespace::Cmd, Namespace::Tlm, Namespace::Prm].map(|kind| {
        let sequencer = struct_path(kind, SEQUENCER);
        quote! {
            impl From<#sequencer> for u64 {
                fn from(instance: #sequencer) -> u64 {
                    instance.base_id as u64
                }
            }
        }
    });

    Some(quote! { #(#impls)* })
}

/// The instances under one topology qualifier, e.g. `Ref`, and the qualifiers nested in it.
#[derive(Default)]
struct Scope<'a> {
    scopes: BTreeMap<String, Scope<'a>>,
    instances: BTreeMap<String, &'a ComponentInstance>,
}

impl<'a> Scope<'a> {
    fn insert(&mut self, instance: &'a ComponentInstance) {
        let mut segments: Vec<&str> = instance.name.split('.').collect();
        let leaf = segments.pop().expect("an instance has a name");

        let mut scope = self;
        for segment in segments {
            scope = scope.scopes.entry(segment.to_string()).or_default();
        }
        scope.instances.insert(leaf.to_string(), instance);
    }

    /// The struct holding a scope's members, and the expression building its value.
    ///
    /// Named `Ref_Instances` rather than `Ref`: a component declared in module `Ref` puts a
    /// module `Ref` beside it, which a struct of that name would collide with. The `const`
    /// keeps the plain name, being in the value namespace, so `Ref.wasmSeq` still reads.
    fn emit(
        &self,
        kind: Namespace,
        path: &[String],
        out: &mut Vec<TokenStream>,
    ) -> (proc_macro2::Ident, TokenStream) {
        let ty = str_to_ident(&format!("{}_Instances", path.join("_")));

        let mut fields = vec![];
        let mut values = vec![];
        for (name, scope) in &self.scopes {
            let mut nested = path.to_vec();
            nested.push(name.clone());
            let (scope_ty, value) = scope.emit(kind, &nested, out);
            let name = str_to_ident(name);
            fields.push(quote! { pub #name: #scope_ty, });
            values.push(quote! { #name: #value, });
        }
        for (name, instance) in &self.instances {
            let component = struct_path(kind, &instance.component);
            let base = hex_literal(instance.base_id);
            let name = str_to_ident(name);
            fields.push(quote! { pub #name: #component, });
            values.push(quote! { #name: #component { base_id: #base }, });
        }

        out.push(quote! {
            pub struct #ty {
                #(#fields)*
            }
        });

        (ty.clone(), quote! { #ty { #(#values)* } })
    }
}

/// One of the `Cmd`, `Tlm` and `Prm` trees: each component's struct in the module it is
/// declared in, and each topology qualifier a `const` whose fields are its instances.
///
/// `None` for a dictionary without `componentInstances`, which keeps one struct per instance.
pub fn tree(dict: &Dictionary, kind: Namespace) -> Option<TokenStream> {
    if dict.component_instances.is_empty() {
        return None;
    }

    let structs: Vec<Definition> = components(dict, kind)
        .iter()
        .map(|c| {
            let (qualifier, tokens) = component(kind, c);
            Definition { qualifier, tokens }
        })
        .collect();

    // What the accessor attributes expect beside them, re-imported level by level so a
    // component in any module finds it through `super::`.
    let prelude = quote! {
        #[allow(unused_imports)]
        use fprime_core::*;
        #[allow(unused_imports)]
        use super::{FwOpcodeType, __SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};
    };
    let modules = CodeTree::from(structs).modules_with(&prelude);

    let mut root = Scope::default();
    for instance in &dict.component_instances {
        root.insert(instance);
    }

    let mut scope_structs = vec![];
    let mut consts = vec![];
    for (name, scope) in &root.scopes {
        let (ty, value) = scope.emit(kind, std::slice::from_ref(name), &mut scope_structs);
        let name = str_to_ident(name);
        consts.push(quote! { pub const #name: #ty = #value; });
    }
    for (name, instance) in &root.instances {
        let component = struct_path(kind, &instance.component);
        let base = hex_literal(instance.base_id);
        let name = str_to_ident(name);
        consts.push(quote! { pub const #name: #component = #component { base_id: #base }; });
    }

    let tree = str_to_ident(kind.module());
    Some(quote! {
        pub mod #tree {
            #[allow(unused_imports)]
            use fprime_core::*;
            #[allow(unused_imports)]
            use super::Dict::FwOpcodeType;
            #[allow(unused_imports)]
            use super::{__SCRATCH, __SCRATCH_SIZE, __TIME, __TIME_SIZE};

            #modules
            #(#scope_structs)*
            #(#consts)*
        }
    })
}
