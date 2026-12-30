//! _help.py: what help() of each format's class says.
use crate::py_methods::Method;
use crate::py_module::{MARKER, format_methods};
use crate::pytext::{doc, quote};
use crate::tables::Format;
use crate::*;

/// A format, its overview, the words for what the program's help says, and
/// what to use for the methods that other formats have.
pub type Help = (
    &'static str,
    String,
    Vec<(String, String)>,
    Vec<(&'static str, String)>,
);

/// Returns the overview of a format: the text of packaging/python/overview,
/// with the methods in place of its {methods} line.
pub fn overview(f: &Format) -> Result<String> {
    let path = tree::root().join(format!("packaging/python/overview/{}.txt", f.name));
    let src =
        std::fs::read_to_string(&path).map_err(|e| format!("the overview of {}: {e}", f.name))?;
    let (before, after) = src
        .split_once("{methods}\n")
        .ok_or("the overview has no {methods} line")?;
    let lines: String = format_methods(f)?
        .iter()
        .filter(|m| m.result != "bytes")
        .map(|m| {
            format!(
                "  {} - {}\n",
                call(f.name, m),
                m.summary.trim_end_matches('.')
            )
        })
        .collect();
    Ok(format!("{before}{lines}{after}").replace("{operations}\n", &operations(f)))
}

/// Returns the lines of the operations whose fields an overview lists, for
/// its {operations} line.
pub fn operations(f: &Format) -> String {
    let docs = f.app.op_docs.map_or_else(Vec::new, |docs| docs());
    f.app.guide.common_lines(&docs)
}

/// Returns how a method is called: doc.find(query, *, ignore_case, view).
/// What may be left out has a default, or stands after the star.
fn call(format: &str, m: &Method) -> String {
    let on = if m.class { format } else { "doc" };
    let arg = |p: &py_methods::Param| {
        let def = if p.def.is_empty() { "" } else { "=" };
        format!("{}{def}{}", p.name, p.def)
    };
    let mut args: Vec<String> = m.args.iter().map(arg).collect();
    if !m.keywords.is_empty() {
        args.push("*".into());
    }
    args.extend(m.keywords.iter().map(|p| p.name.clone()));
    format!("{on}.{}({})", m.name, args.join(", "))
}

/// Returns _help.py.
pub fn module(formats: &[Help]) -> String {
    let (mut overviews, mut words, mut instead) = (String::new(), String::new(), String::new());
    for (name, overview, pairs, others) in formats {
        let lines: String = overview
            .split_inclusive('\n')
            .map(|l| format!("        {}\n", quote(l)))
            .collect();
        overviews += &format!("    {}: (\n{lines}    ),\n", quote(name));
        let lines: String = pairs
            .iter()
            .map(|(from, to)| format!("        ({}, {}),\n", quote(from), quote(to)))
            .collect();
        words += &format!("    {}: (\n{lines}    ),\n", quote(name));
        let lines: String = others
            .iter()
            .map(|(name, text)| format!("        {}: {},\n", quote(name), quote(text)))
            .collect();
        instead += &format!("    {}: {{\n{lines}    }},\n", quote(name));
    }
    MARKER.to_string()
        + &doc(
            "",
            "What help() says: OVERVIEWS without a topic, and WORDS, what stands for the
command lines and flags in the program's help on a topic or an operation.",
        )
        + &format!(
            "
from typing import Dict, Tuple

__all__ = [\"INSTEAD\", \"OVERVIEWS\", \"WORDS\"]

OVERVIEWS: Dict[str, str] = {{
{overviews}}}

WORDS: Dict[str, Tuple[Tuple[str, str], ...]] = {{
{words}}}

# What to use for the methods that other formats have and this one has not.
INSTEAD: Dict[str, Dict[str, str]] = {{
{instead}}}
"
        )
}
