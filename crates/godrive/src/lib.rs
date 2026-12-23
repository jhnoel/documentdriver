//! `#[derive(Plan)]` and `#[derive(ToJson)]`: what Go's reflection over
//! struct tags did for `internal/cli` and `encoding/json`. README.md is the
//! guide. Written on the bare `proc_macro` API.
#![forbid(unsafe_code)]

mod emit;
mod parse;

use proc_macro::TokenStream;

/// Makes a struct a set of plan fields (`cli::PlanStruct`) and a plan value
/// (`cli::PlanValue`); a newtype a plan value of its inner type; an enum of
/// unit variants a string of an enumeration.
#[proc_macro_derive(Plan, attributes(tag, plan))]
pub fn derive_plan(input: TokenStream) -> TokenStream {
    run(input, emit::plan)
}

/// Implements `gostd::json::ToJson` as `encoding/json` marshals the Go type.
#[proc_macro_derive(ToJson, attributes(tag, plan))]
pub fn derive_to_json(input: TokenStream) -> TokenStream {
    run(input, emit::to_json)
}

/// Parses the item, runs `f` over it and parses the code it returns.
fn run(input: TokenStream, f: fn(&parse::Item) -> Result<String, String>) -> TokenStream {
    let code = match parse::item(input).and_then(|it| f(&it)) {
        Ok(code) => code,
        Err(msg) => format!("::core::compile_error!({msg:?});"),
    };
    code.parse()
        .expect("godrive: generated code does not parse")
}
