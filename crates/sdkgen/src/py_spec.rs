//! _spec.py, _formats.py and errors.py.
use crate::pytext::{class, doc, ident, quote, tuple};
use crate::tables::Format;
use crate::*;
use py_module::MARKER;
use std::collections::HashMap;

/// Returns values as a Python tuple of string literals.
fn str_tuple(values: &[String]) -> String {
    tuple(&values.iter().map(|v| quote(v)).collect::<Vec<_>>()).join(", ")
}

/// Returns v as a Python literal.
fn py_bool(v: bool) -> &'static str {
    if v { "True" } else { "False" }
}

/// Returns _spec.py: the program's surface as data.
pub fn spec_module(formats: &[Format], codes: &[&str]) -> String {
    let (mut commands, mut topics, mut ops) = (String::new(), String::new(), String::new());
    for f in formats {
        let key = format!("    {}: ", quote(f.name));
        commands += &format!("{key}{{\n");
        for c in f.app.commands.iter().filter(|c| !c.hidden) {
            commands += &command_spec(c);
        }
        commands += "    },\n";
        topics += &format!(
            "{key}{},\n",
            str_tuple(&f.app.topics.keys().cloned().collect::<Vec<_>>())
        );
        ops += &format!("{key}(\n");
        for op in &f.ops {
            ops += &format!("        {},\n", quote(&op.name));
        }
        ops += "    ),\n";
    }
    let names = str_tuple(
        &formats
            .iter()
            .map(|f| f.name.to_string())
            .collect::<Vec<_>>(),
    );
    let lines: String = codes
        .iter()
        .map(|c| format!("    {},\n", quote(c)))
        .collect();
    MARKER.to_string()
        + &doc(
            "",
            r#"The program's surface as data: what the generated modules were made from.

COMMANDS maps a format and a command to its positional arguments (args,
then optional), whether its result is JSON (json), whether it takes no
document (no_document), and its flags by name without the dashes: value
is what help calls the flag's value ("" for a flag that takes none), enum
its allowed values (empty when they are not enumerated). Hidden flags are
outside the contract. --pretty, which every JSON command takes, and
--help are not listed."#,
        )
        + &format!(
            r#"
from typing import Any, Dict, Tuple

__all__ = ["CONTRACT", "FORMATS", "ERROR_CODES", "COMMANDS", "TOPICS", "OPS"]

CONTRACT: int = {}

FORMATS: Tuple[str, ...] = {names}

ERROR_CODES: Tuple[str, ...] = (
{lines})

COMMANDS: Dict[str, Dict[str, Dict[str, Any]]] = {{
{commands}}}

TOPICS: Dict[str, Tuple[str, ...]] = {{
{topics}}}

OPS: Dict[str, Tuple[str, ...]] = {{
{ops}}}
"#,
            cli::CONTRACT
        )
}

/// Returns the entry of command c in _spec.COMMANDS.
fn command_spec(c: &cli::Command) -> String {
    let mut b = format!("        {}: {{\n", quote(&c.name));
    b += &format!("            \"args\": {},\n", str_tuple(&c.args));
    b += &format!("            \"optional\": {},\n", str_tuple(&c.optional));
    b += &format!("            \"json\": {},\n", py_bool(c.json));
    b += &format!("            \"no_document\": {},\n", py_bool(c.no_document));
    if c.flags.is_empty() {
        b += "            \"flags\": {},\n";
    } else {
        b += "            \"flags\": {\n";
        for f in &c.flags {
            b += &format!(
                "                {}: {{\"value\": {}, \"enum\": {}, \"hidden\": {}, \"required\": {}}},\n",
                quote(&f.name),
                quote(&f.value),
                str_tuple(&f.enum_),
                py_bool(f.hidden),
                py_bool(f.required)
            );
        }
        b += "            },\n";
    }
    b + "        },\n"
}

/// Returns _formats.py: each format's Document class.
pub fn formats_module(formats: &[Format]) -> String {
    let names = formats
        .iter()
        .map(|f| f.name)
        .collect::<Vec<_>>()
        .join(", ");
    let entries: String = formats
        .iter()
        .map(|f| format!("    {}: {}.Document,\n", quote(f.name), f.name))
        .collect();
    MARKER.to_string()
        + &doc(
            "",
            "Each format's Document class. It imports every format package, so it is imported on first use.",
        )
        + &format!(
            r#"
from typing import Dict, Type

from . import {names}
from ._document import Document

__all__ = ["DOCUMENTS"]

DOCUMENTS: Dict[str, Type[Document]] = {{
{entries}}}
"#
        )
}

/// Returns errors.py: one EngineError subclass per code, and BY_CODE.
pub fn errors_module(codes: &[&str]) -> Result<String> {
    let (mut all, mut classes, mut by_code) = (String::new(), String::new(), String::new());
    let mut seen = HashMap::new();
    for code in codes {
        let name = class(&[code]) + "Error";
        if ident(&name)? != name {
            return Err(format!("error code {code:?} gives no class name"));
        }
        if let Some(other) = seen.insert(name.clone(), code) {
            return Err(format!(
                "error codes {other:?} and {code:?} both give the class {name}"
            ));
        }
        all += &format!("    {},\n", quote(&name));
        classes += &format!(
            "\n\nclass {name}(EngineError):\n{}",
            doc("    ", &format!("The program's error code {code}."))
        );
        by_code += &format!("    {}: {name},\n", quote(code));
    }
    Ok(MARKER.to_string()
        + &doc(
            "",
            "The exceptions by error code: one EngineError subclass per code of the contract.

A call raises the class of its first error. A code this module does not
know raises plain EngineError.",
        )
        + &format!(
            r#"
from typing import Dict, Type

from ._run import EngineError

__all__ = [
    "BY_CODE",
{all}]
{classes}

# The class of each error code, in the program's order.
BY_CODE: Dict[str, Type[EngineError]] = {{
{by_code}}}
"#
        ))
}
