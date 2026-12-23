//! The bookmark operations' laws: bookmark.rename's value laws, and the
//! change-mode law of every bookmark operation.
use crate::laws_test::*;
use gostd::Result;
use gostd::json::Value;
use laws::{Report, Suite, Target};
use ooxml_tree::{Kind, Node};
use std::collections::HashMap;

/// Bookmark is one entry of read --kind bookmarks: its address as a law
/// target (part#w:id) and its name.
type Bookmark = (Target, String);

/// bookmarks are the bookmarks the document at path lists.
fn bookmarks(path: &str) -> Result<Vec<Bookmark>> {
    let text = |b: &Value, key: &str| {
        b.get(key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{path}: a bookmark without {key}"))
            .to_string()
    };
    let entry = |b: &Value| {
        let part = text(b, "part");
        (
            Target {
                addr: format!("{part}#{}", text(b, "ooxml_id")),
                part,
            },
            text(b, "name"),
        )
    };
    Ok(listing(path, "bookmarks", "bookmarks")?
        .iter()
        .map(entry)
        .collect())
}

/// renamable are the bookmarks a rename can name: the visible ones whose
/// name no other uses, ignoring case (a hidden one cannot be given its own
/// name back).
fn renamable(path: &str) -> Result<Vec<Bookmark>> {
    let all = bookmarks(path)?;
    let mut count = HashMap::new();
    for (_, name) in &all {
        *count.entry(name.to_lowercase()).or_insert(0) += 1;
    }
    Ok(all
        .into_iter()
        .filter(|(_, name)| !name.starts_with('_') && count[&name.to_lowercase()] == 1)
        .collect())
}

/// owns_bookmark reports whether unit e's own content (nested units left
/// out) holds the start of the bookmark t names.
fn owns_bookmark(t: &Target, e: Node) -> bool {
    /// holds looks for the start with w:id id below n.
    fn holds(n: Node, id: &str, units: &dyn plan::Units) -> bool {
        let own = |c: &Node| c.kind() == Kind::ElementNode && !units.is_unit(*c);
        n.children_seq().filter(own).any(|c| {
            c.local() == "bookmarkStart" && docx_model::attr_or(c, "id") == id
                || holds(c, id, units)
        })
    }
    t.addr
        .split_once('#')
        .is_some_and(|(_, id)| holds(e, id, &*docx_edit::units()))
}

/// Rename gives the bookmark at a target address a name; None fails.
type Rename = Option<(String, String)>;

/// apply_renames applies renames as one plan, each naming its bookmark as
/// the renames before it left it.
fn apply_renames(src: &str, dst: &str, renames: &[Rename]) -> Result<()> {
    let mut names: HashMap<String, String> = renamable(src)?
        .into_iter()
        .map(|(t, name)| (t.addr, name))
        .collect();
    let mut ops = Vec::new();
    for r in renames {
        let (at, name) = match r {
            None => ("NoSuchBookmark".to_string(), "X"),
            Some((addr, name)) => (
                names.insert(addr.clone(), name.clone()).unwrap_or_default(),
                name.as_str(),
            ),
        };
        ops.push(format!(
            r#"{{"op":"bookmark.rename","at":{},"name":{}}}"#,
            gostd::json::to_string(&format!("bookmark:{at}"))?,
            gostd::json::to_string(name)?
        ));
    }
    run_plan(src, dst, laws::DIRECT, &format!("[{}]", ops.join(",")))
}

/// rename_suite is bookmark.rename's value suite: a bookmark's name, by
/// part and w:id.
fn rename_suite<'a>() -> Suite<'a, String, Rename> {
    Suite {
        name: "bookmark.rename".into(),
        read: Box::new(renamable),
        show: Box::new(String::clone),
        set: Box::new(|t, name| Some((t.addr.clone(), name.clone()))),
        vary: Box::new(|rng, _, cur| {
            format!(
                "Renamed{}{}",
                (b'A' + rng.int_n(26) as u8) as char,
                cur.trim_start_matches('_')
            )
        }),
        apply: Box::new(apply_renames),
        refused: Box::new(|e| refusal(e).is_some()),
        units: docx_edit::units(),
        owns: Box::new(owns_bookmark),
        fail: Box::new(|| None),
        undo: None,
        sticky: None,
        budget: 6,
    }
}

/// bookmark.rename's value laws, and the change-mode law (bookmarks are not
/// tracked: both modes write the same) for adding a bookmark around a
/// paragraph and a word, renaming, moving and deleting the document's first
/// bookmark.
#[test]
fn bookmark_laws() {
    let mut reports: Vec<Report> = Vec::new();
    for (i, input) in law_inputs().iter().enumerate() {
        let doc = stored_ids(input);
        let input = doc.path.as_str();
        reports.push(rename_suite().check(input, i as u64));
        let mut plans = Vec::new();
        if let Some(last) = body_paragraph_ids(input).last() {
            plans.push((
                "add paragraph",
                format!(r#"{{"op":"bookmark.add","at":"{last}","name":"LawWhole"}}"#),
            ));
        }
        if let Some((id, word)) = unique_word(input) {
            plans.push((
                "add word",
                format!(
                    r#"{{"op":"bookmark.add","at":"{id}","name":"LawWord","select":"{word}"}}"#
                ),
            ));
            if let Some((_, name)) = bookmarks(input).unwrap().first() {
                let at = format!(r#""at":"bookmark:{name}""#);
                plans.push((
                    "rename",
                    format!(r#"{{"op":"bookmark.rename",{at},"name":"LawRenamed"}}"#),
                ));
                plans.push(("delete", format!(r#"{{"op":"bookmark.delete",{at}}}"#)));
                plans.push((
                    "move",
                    format!(r#"{{"op":"bookmark.move",{at},"to":"{id}","select":"{word}"}}"#),
                ));
            }
        }
        for (name, op) in plans {
            let mut suite = same_modes(format!("bookmark {name}"), format!("[{op}]"));
            // A selection overlapping a tracked change or a comment range is
            // refused in direct mode only.
            suite.guarded = Some(Box::new(|mode, e| {
                mode == laws::DIRECT
                    && refusal(e)
                        .is_some_and(|d| d.message.contains("untracked replacement requires"))
            }));
            suite.check(input);
        }
    }
    let sum = |count: fn(&Report) -> usize| reports.iter().map(count).sum::<usize>();
    assert!(
        sum(|r| r.unreadable) == 0
            && sum(|r| r.inverse_ok) > 0
            && sum(|r| r.atomic_stages) > 0
            && sum(|r| r.sequence_pairs) > 0,
        "{reports:?}"
    );
}
