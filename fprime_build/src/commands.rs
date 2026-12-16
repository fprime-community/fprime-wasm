use crate::tree::Qualifier;
use crate::types::type_name;
use crate::util::{annotate_with_args, hex_literal, split_identifier, str_to_ident};
use fprime_dictionary::{Dictionary, EnumConstant, TypeDefinition};
use proc_macro2::{Literal, TokenStream};
use quote::quote;

/// An `Fw.CmdResponse` constant as the `i32` the `cmd` host function returns. Checked, not
/// truncated.
pub(crate) fn response_code(constant: &EnumConstant) -> i32 {
    i32::try_from(constant.value).unwrap_or_else(|_| {
        panic!(
            "Fw.CmdResponse::{} is {}, which does not fit the i32 the `cmd` host \
             function returns",
            constant.name, constant.value
        )
    })
}

/// A compile-time check that `fprime_core::CmdResponse` has every response the dictionary's
/// `Fw.CmdResponse` defines.
///
/// `fprime_core::command` hands a permissive sequence the host's status as a `CmdResponse`
/// without checking it, to keep every command small, and trusts the host to answer with a
/// status `CmdResponse` has a variant for. This is the part of that a build can check: that
/// every value of this `Fw.CmdResponse` is one. That the host keeps to its dictionary, and
/// that this is the host's dictionary, are not checked anywhere.
pub fn response_check(dict: &Dictionary) -> TokenStream {
    let Some(TypeDefinition::Enum(response)) = dict.type_definitions.get("Fw.CmdResponse") else {
        panic!("Fw.CmdResponse enum not found in dictionary");
    };

    let checks = response.enumerated_constants.iter().map(|constant| {
        let code = response_code(constant);
        let message = format!(
            "fprime_core::CmdResponse has no variant for the dictionary's \
             Fw.CmdResponse::{} ({code})",
            constant.name
        );
        let code = Literal::i32_unsuffixed(code);
        quote! {
            assert!(fprime_core::CmdResponse::from_status(#code).is_some(), #message);
        }
    });

    quote! {
        /// `fprime_core::command` returns the host's `Fw.CmdResponse` unchecked, so
        /// `fprime_core::CmdResponse` must have every response this dictionary defines.
        const _: () = {
            #(#checks)*
        };
    }
}

pub fn command(cmd: &fprime_dictionary::Command) -> (Qualifier, TokenStream) {
    let (q, name) = split_identifier(&cmd.name);
    let args = cmd.formal_params.iter().map(|arg| {
        let name = str_to_ident(&arg.name);
        let ty = type_name(&arg.type_name);
        quote! { #name: #ty, }
    });

    let opcode = hex_literal(cmd.opcode);

    let def = quote! {
        #[fprime_command(opcode = #opcode)]
        pub fn #name(&self, #(#args)*) -> fprime_core::CmdResponse {}
    };

    (
        q,
        annotate_with_args(
            def,
            &cmd.annotation,
            cmd.formal_params
                .iter()
                .map(|arg| (arg.name.clone(), arg.annotation.clone()))
                .collect(),
        ),
    )
}
