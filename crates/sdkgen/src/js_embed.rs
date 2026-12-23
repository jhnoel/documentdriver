//! embed.js: the package as one script, from its modules and tables.
use crate::*;

/// The hand-written modules embed.js is made of, each after those it uses.
const MODULES: [&str; 7] = [
    "errors",
    "abort",
    "sha256",
    "handles",
    "host-embed",
    "core",
    "embedded",
];

/// Renders embed.js: one script whose value is a function of the host.
pub fn embed(formats: &[(&str, Vec<js::Method>)]) -> Result<String> {
    let mut b = String::from(
        "// The package as one script, whose value is a function of its host: see embed.d.ts.\n(given) => {\n\"use strict\";\n",
    );
    for name in MODULES {
        let path = tree::root().join(js::DIR).join(format!("lib/{name}.js"));
        let named = |e: &dyn std::fmt::Display| format!("lib/{name}.js: {e}");
        let src = std::fs::read_to_string(path).map_err(|e| named(&e))?;
        if name == "core" {
            b += "const host = embeddedHost(given);\n";
        }
        inline(&mut b, &src).map_err(|e| named(&e))?;
    }
    for (name, ms) in formats {
        b += &format!(
            "const {name} = Object.freeze({});\n",
            js::definition(name, ms)?
        );
    }
    let names: Vec<&str> = formats.iter().map(|f| f.0).collect();
    let classes: Vec<String> = names.iter().map(|n| format!("{n}: {n}.Document")).collect();
    Ok(b + &format!(
        "return Object.freeze({{ {},
open: (source, options) => openAny({{ {} }}, source, options),
recognise: shortcut(\"recognise\"), version: shortcut(\"version\"), help: shortcut(\"help\"),
toBytes, save, release, Engine, EngineError, EngineFailure, EngineTimeout }});
}}
",
        names.join(", "),
        classes.join(", ")
    ))
}

/// Appends a module without its imports, the word export, and its comments.
/// It knows the forms the package's modules use: an import on one line, and
/// comments that fill their lines or stand between slash-stars on one.
fn inline(b: &mut String, src: &str) -> Result<()> {
    let mut in_comment = false;
    for line in src.split_inclusive('\n') {
        let text = line.trim();
        if in_comment {
            in_comment = !text.ends_with("*/");
        } else if text.starts_with("/*") && !text.contains("*/") {
            in_comment = true;
        } else if text.is_empty() || text.starts_with("//") {
        } else if line.starts_with("import ") {
            if !text.ends_with(';') {
                return Err(format!("an import over several lines: {text}"));
            }
        } else if ["export {", "export *", "export default"]
            .iter()
            .any(|e| line.starts_with(e))
        {
            return Err(format!(
                "a form of export this generator does not know: {text}"
            ));
        } else {
            let line = without_comments(line.strip_prefix("export ").unwrap_or(line));
            if !line.trim().is_empty() {
                b.push_str(&line);
            }
        }
    }
    Ok(())
}

/// Returns a line without the comments that end on it, each with the space
/// after it.
fn without_comments(line: &str) -> String {
    let (mut b, mut rest) = (String::new(), line);
    while let Some(at) = rest.find("/*") {
        let inside = &rest[at + 2..];
        let body = inside
            .strip_prefix("* ")
            .or_else(|| inside.strip_prefix(' '));
        match body.and_then(|body| body.split_once("*/")) {
            Some((_, after)) => {
                b += &rest[..at];
                rest = after.strip_prefix(' ').unwrap_or(after);
            }
            None => {
                b += &rest[..at + 2];
                rest = inside;
            }
        }
    }
    b + rest
}
