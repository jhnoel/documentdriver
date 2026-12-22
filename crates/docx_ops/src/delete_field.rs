use crate::*;
use gostd::fmt::q;
use std::collections::HashSet;

/// is_ordinal reports whether s is a number from 1 without a leading zero.
fn is_ordinal(s: &str) -> bool {
    !s.starts_with('0') && !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

/// is_paragraph_part reports whether s is a content address's paragraph:
/// eight hex digits, with ~n when the id repeats.
fn is_paragraph_part(s: &str) -> bool {
    let (id, n) = s.split_once('~').map_or((s, None), |(id, n)| (id, Some(n)));
    id.len() == 8 && id.bytes().all(|c| c.is_ascii_hexdigit()) && n.is_none_or(is_ordinal)
}

/// is_content_part reports whether s is equation:N or opaque:N, N of at
/// most nine digits.
fn is_content_part(s: &str) -> bool {
    s.strip_prefix("equation:")
        .or_else(|| s.strip_prefix("opaque:"))
        .is_some_and(|n| n.len() <= 9 && is_ordinal(n))
}

/// paragraphContentRef matches the address of an equation or placeholder
/// in a paragraph: 0A1B2C3D/equation:N, 0A1B2C3D/opaque:N (~n allowed).
pub(crate) fn paragraph_content_ref(a: &str) -> bool {
    a.split_once('/')
        .is_some_and(|(p, c)| is_paragraph_part(p) && is_content_part(c))
}

/// storyContentRef matches the address of an equation or placeholder in a
/// header or footer as read shows it (ruling B42): in a paragraph read
/// addresses, 0A1B2C3D/equation:N or 0A1B2C3D/opaque:N (~n allowed), as
/// paragraphContentRef; elsewhere equation:N or opaque:N, counted across
/// the story. Which form a placeholder has is the document's to say
/// (setStory).
pub(crate) fn story_content_ref(a: &str) -> bool {
    if a.contains('/') {
        paragraph_content_ref(a)
    } else {
        is_content_part(a)
    }
}

/// deleteRule checks delete's entries without the document: each an
/// address of the right form (in a paragraph, or across a story), none
/// twice.
pub(crate) fn delete_rule<T: Clone + 'static>(
    paragraph: bool,
    get: impl Fn(&T) -> Vec<String> + 'static,
    example: &str,
) -> Rule {
    let (form, matches): (&str, fn(&str) -> bool) = if paragraph {
        (
            "0A1B2C3D/equation:N or 0A1B2C3D/opaque:N",
            paragraph_content_ref,
        )
    } else {
        (
            "as read shows them: 0A1B2C3D/equation:N or 0A1B2C3D/opaque:N, or equation:N or opaque:N where read counts across the story",
            story_content_ref,
        )
    };
    rule_x(
        format!("delete lists addresses of equations and placeholders ({form}), each once"),
        move |t: &T| {
            let mut seen = HashSet::new();
            for (i, a) in get(t).iter().enumerate() {
                let path = format!("delete[{i}]");
                if !matches(a) {
                    return Some((
                        format!(
                            "{path} {} is not an address of an equation or placeholder: write {form}",
                            q(a)
                        ),
                        path,
                    ));
                }
                if !seen.insert(canonical_content_ref(a)) {
                    return Some((format!("delete lists {a} twice"), path));
                }
            }
            None
        },
        example,
    )
}

/// canonicalContentRef upper-cases the paragraph part of a content
/// address, as read writes it.
pub(crate) fn canonical_content_ref(a: &str) -> String {
    match a.rfind('/') {
        Some(i) => gostd::strings::to_upper(&a[..i]) + &a[i..],
        None => a.to_string(),
    }
}

/// accountFor checks that html accounts for the content it replaces:
/// have are the addresses of the replaced content's equations and
/// placeholders, sent those the html carries, del the op's delete field.
/// A delete entry naming nothing there is not_found at its index; one
/// the html also sends back is invalid_operation; content neither sent
/// nor listed is operation_failed at the html field, listing what is
/// left out.
pub(crate) fn account_for(
    have: &[String],
    sent: &[String],
    del: &[String],
    html_field: &str,
) -> gostd::Result<()> {
    let present: HashSet<&String> = have.iter().collect();
    let back: HashSet<&String> = sent.iter().collect();
    let mut listed = HashSet::new();
    for (i, d) in del.iter().enumerate() {
        let d = canonical_content_ref(d);
        let field = format!("delete[{i}]");
        if !present.contains(&d) {
            return Err(reject(
                "not_found",
                &field,
                format!(
                    "delete lists {d}, which names no equation or placeholder of the content being replaced"
                ),
            ));
        }
        if back.contains(&d) {
            return Err(reject(
                "invalid_operation",
                &field,
                format!("{d} is both sent back in html and listed in delete: keep it or delete it"),
            ));
        }
        listed.insert(d);
    }
    let mut missing: Vec<String> = have
        .iter()
        .filter(|h| !back.contains(h) && !listed.contains(*h))
        .cloned()
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    missing.sort();
    let msg = format!(
        "html leaves out {}: send each back as read shows it (its data-ref), or list it in delete to delete it",
        missing.join(", ")
    );
    Err(Rejection {
        code: "operation_failed".into(),
        field: html_field.into(),
        msg,
        missing,
        ..Default::default()
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// strs are items as Strings.
    fn strs(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    /// html accounts for every equation and placeholder of the content it
    /// replaces, by sending it back or listing it in delete.
    #[test]
    fn accounts_for() {
        let have = strs(&[
            "0000000A/equation:1",
            "0000000A/opaque:1",
            "0000000A/opaque:2",
        ]);
        for (name, sent, del, want) in [
            ("all sent", &have[..], vec![], None),
            ("one deleted", &have[..2], vec!["0000000a/opaque:2"], None),
            (
                "one left out",
                &have[1..],
                vec![],
                Some(("operation_failed", "html")),
            ),
            (
                "delete names nothing",
                &have[..],
                vec!["0000000A/opaque:3"],
                Some(("not_found", "delete[0]")),
            ),
            (
                "sent and deleted",
                &have[..],
                vec!["0000000A/opaque:1"],
                Some(("invalid_operation", "delete[0]")),
            ),
        ] {
            let got = account_for(&have, sent, &strs(&del), "html")
                .err()
                .map(|e| rejection(&e).unwrap());
            assert_eq!(
                got.as_ref().map(|r| (r.code.as_str(), r.field.as_str())),
                want,
                "{name}"
            );
        }
        let left = account_for(&have, &[], &[], "html").unwrap_err();
        assert_eq!(rejection(&left).unwrap().missing, have);
    }

    /// delete's entries are content addresses of the op's form, each once.
    #[test]
    fn delete_rules() {
        let bad = |paragraph, del: &[&str]| {
            let del = strs(del);
            let r = delete_rule(paragraph, move |_: &ReplaceParagraph| del.clone(), "");
            (r.bad)(&ReplaceParagraph::default())
        };
        assert!(!bad(true, &["0000000A/equation:1", "0000000A/opaque:2"]));
        for del in [
            &["opaque:1"][..],
            &["0000000A/opaque:1", "0000000a/opaque:1"],
            &["0000000A"],
        ] {
            assert!(bad(true, del), "{del:?}");
        }
        assert!(!bad(false, &["opaque:1", "equation:2"]));
        assert!(!bad(false, &["0000000A/opaque:1", "0000000a~2/equation:1"]));
        for d in [
            "0000000A",
            "opaque:0",
            "opaque:1234567890",
            "0000000A~0/opaque:1",
            "0000000A/opaque:x",
            "0000000A/opaque:1 ",
            "0000000A/opaque:1\n",
        ] {
            assert!(bad(false, &[d]), "{d:?}");
        }
    }
}
