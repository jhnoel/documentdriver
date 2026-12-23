use crate::{CODE_NOT_FOUND, Kind, as_errors, parse_json};

/// How many addresses a hint lists.
const EXIST_MOST: usize = 20;

/// The hint of an address that is not in a file: the addresses of that kind
/// (`kind` is a plural, "pages") that are, the first `EXIST_MOST` of them
/// and how many there are.
pub fn exist<S: AsRef<str>>(kind: &str, ids: &[S]) -> String {
    exist_in("the file", kind, ids)
}

/// [`exist`] for what is in one part of a file ("slide3").
pub fn exist_in<S: AsRef<str>>(whole: &str, kind: &str, ids: &[S]) -> String {
    let shown: Vec<&str> = ids.iter().take(EXIST_MOST).map(AsRef::as_ref).collect();
    match ids.len() {
        0 => format!("{whole} has no {kind}"),
        n if n > EXIST_MOST => {
            let shown = shown.join(", ");
            format!("{kind} of {whole}: {shown}, ... ({n} in all)")
        }
        _ => format!("{kind} of {whole}: {}", shown.join(", ")),
    }
}

/// Gives each error of err that names something there is not (not_found) a
/// hint that says what there is: `there` answers for the error's path and
/// the value there, None for one it does not know. value returns that value.
pub fn with_existing(
    err: gostd::Error,
    value: impl Fn(&str) -> Option<String>,
    there: impl Fn(&str, &str) -> Option<String>,
) -> gostd::Error {
    let mut es = as_errors(&err);
    let mut found = false;
    for e in es.iter_mut().filter(|e| e.code == CODE_NOT_FOUND) {
        if let Some(hint) = value(&e.path).and_then(|v| there(&e.path, &v)) {
            e.hint = hint;
            found = true;
        }
    }
    if found { es.into() } else { err }
}

/// The text at path in a plan (`ops[2].at`), or that of the at of the
/// operation path names. None for a value that is no text and for an
/// alias, which names nothing of a file.
pub fn plan_text(plan: &[u8], path: &str) -> Option<String> {
    let mut v = parse_json(plan).ok()?;
    for step in path.split(['.', '[']) {
        v = match step.strip_suffix(']') {
            Some(i) => v.items.get(i.parse::<usize>().ok()?)?.clone(),
            None => v.get(step)?.clone(),
        };
    }
    if v.kind == Kind::Object {
        v = v.get("at")?.clone();
    }
    (v.kind == Kind::String && !v.str.starts_with('$')).then(|| v.str.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_texts() {
        let plan = br#"{"ops":[{"at":"$a"},{"at":"b","from":{"at":["c"]}}]}"#;
        for (path, want) in [
            ("ops[0].at", None),
            ("ops[1].at", Some("b")),
            ("ops[1]", Some("b")),
            ("ops[1].from.at[0]", Some("c")),
            ("ops[1].from.at", None),
            ("ops[2].at", None),
            ("ops[x]", None),
            ("", None),
        ] {
            assert_eq!(plan_text(plan, path).as_deref(), want, "{path}");
        }
    }

    /// The hint for none, some and more than a hint lists.
    #[test]
    fn exist_lists() {
        let ids: Vec<String> = (0..25).map(|i| format!("p{i}")).collect();
        for (n, want) in [
            (0, "the file has no pages"),
            (2, "pages of the file: p0, p1"),
            (
                25,
                "pages of the file: p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11, p12, p13, p14, p15, p16, p17, p18, p19, ... (25 in all)",
            ),
        ] {
            assert_eq!(exist("pages", &ids[..n]), want);
        }
    }
}
