//! What help() of a format's module says.
use crate::js::Method;
use crate::*;

/// Returns the overview of a format: the text of packaging/js/overview,
/// with the methods in place of its {methods} line.
pub fn overview(format: &str, ms: &[Method]) -> Result<String> {
    let path = tree::root().join(format!("packaging/js/overview/{format}.txt"));
    let src =
        std::fs::read_to_string(&path).map_err(|e| format!("the overview of {format}: {e}"))?;
    let (before, after) = src
        .split_once("{methods}\n")
        .ok_or("the overview has no {methods} line")?;
    let lines: String = ms
        .iter()
        .filter(|m| m.shape != "bytes")
        .map(|m| format!("  {} - {}\n", call(format, m), m.summary))
        .collect();
    Ok(format!("{before}{lines}{after}"))
}

/// Returns what help() says of a method: its call, what it does and its
/// options, or for a variant where they are.
pub fn method_help(format: &str, m: &Method) -> String {
    let mut b = format!(
        "{}\n\n{}\n",
        call(format, m),
        js_types::method_doc(m, false)
    );
    if !m.see.is_empty() {
        return b;
    }
    let files = m.function() || m.shape.starts_with("apply");
    let options = (m.flags.iter())
        .map(|f| (f.name.as_str(), f.typ.clone(), f.doc.as_str()))
        .chain(files.then(|| ("files", "{ [name]: source }".into(), js_types::FILES_DOC)));
    let options = speech::options(options);
    if !options.is_empty() {
        b += &format!("\noptions:\n{options}");
    }
    b
}

/// Returns how a method is called, with ? after what may be left out:
/// doc.find(query, { ignoreCase?, view? }).
fn call(format: &str, m: &Method) -> String {
    let on = if m.function() { format } else { "doc" };
    let mut args: Vec<String> = m
        .args
        .iter()
        .map(|a| a.name.clone() + if a.optional { "?" } else { "" })
        .collect();
    // An argument that is short for an option is shown once.
    let flags: Vec<String> = (m.flags.iter())
        .filter(|f| m.args.iter().all(|a| a.name != f.name))
        .map(|f| f.name.clone() + "?")
        .collect();
    if !flags.is_empty() {
        args.push(format!("{{ {} }}", flags.join(", ")));
    }
    format!("{on}.{}({})", m.name, args.join(", "))
}

/// Returns text as a JavaScript template literal.
pub fn template(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('`', "\\`")
        .replace("${", "\\${");
    format!("`{escaped}`")
}
