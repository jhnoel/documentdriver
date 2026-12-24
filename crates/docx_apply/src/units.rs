use crate::*;
use docx_read::Object;
use gostd::json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// ChangedUnits builds the edit result's changed and deleted lists
/// (docs/contract.md, section 4) by reading the document before and after
/// the plan through the read side, as pptx does: nothing comes from what
/// the operations reported. One entry per unit, in read's shape and under
/// read's key for a unit's own address, id:
///
///   - a new paragraph, or one whose read differs (its element in the
///     markup, with its list label; for one read does not show, in a
///     text box, its bytes: rulings R1, R3), as {id, html}, html its
///     markup in the document read, or as {id} alone when read does not
///     show it;
///   - a table whose structure or format changed, as read's tables entry;
///   - a section whose properties changed, or whose headers' or
///     footers' content outside their addressed paragraphs reads
///     differently (a paragraph with no stored id: ruling B38), as
///     read's sections entry;
///   - a new or changed comment thread, as read's comments entry; one whose
///     anchor only moved within its paragraph is not changed;
///   - a new, changed or renamed bookmark, as read's bookmarks entry, a
///     renamed one with was, its old address.
///
/// Deleted are the paragraphs, comments and bookmarks that are gone. Tables and
/// sections are addressed by position, so one that was removed shows as a
/// change of those after it.
///
/// With idsOnly each entry is the unit's address alone. A plan that
/// changed nothing has no output model and no units. before are the
/// input's units, read from apply's model of it (Options.Input); the
/// output's model and the paragraphs' markup are apply's too.
pub fn changed_units(
    before: &Object,
    res: &ApplyResult,
    ids_only: bool,
) -> (Vec<Value>, Vec<String>) {
    let now = res.output.as_ref().map(|d| docx_read::units(d));
    let same = |old: &Object, now: &Object| res.same_section(old, now);
    unit_changes(
        before,
        now.as_ref(),
        &res.changed,
        &res.deleted,
        &res.markup,
        Some(&res.renamed),
        ids_only,
        Some(&same),
        &mut Kept::default(),
    )
}

/// Kept counts the tables, sections, comment threads and bookmarks read shows the
/// same before and after a plan (the result's unchanged counts).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub tables: i64,
    pub sections: i64,
    pub comments: i64,
    pub bookmarks: i64,
}

/// SameSection judges two section entries read shows the same
/// (unit_changes).
pub type SameSection<'a> = &'a dyn Fn(&Object, &Object) -> bool;

/// UnitChanges is ChangedUnits over two documents' units (read.Units):
/// now is nil when a plan changed nothing, and then every unit of before
/// is unchanged. paras, gone and markup are the changed and deleted
/// paragraphs and the changed ones' markup (Compare,
/// view.AffectedMarkup). The counts of units left as they were go into
/// kept. sameSection, when not nil, also judges a section entry read shows
/// the same (its headers and footers outside their addressed paragraphs,
/// ruling B38). renamed is what a plan renamed, by the new address; None
/// takes a bookmark that kept its id and place for a renamed one: docx diff,
/// which has two documents and no plan.
#[allow(clippy::too_many_arguments)]
pub fn unit_changes(
    before: &Object,
    now: Option<&Object>,
    paras: &[String],
    gone: &[String],
    markup: &docx_view::Affected,
    renamed: Option<&BTreeMap<String, String>>,
    ids_only: bool,
    same_section: Option<SameSection>,
    kept: &mut Kept,
) -> (Vec<Value>, Vec<String>) {
    let (mut changed, mut deleted) = (Vec::new(), gone.to_vec());
    let kinds = [
        ("tables", &mut kept.tables),
        ("sections", &mut kept.sections),
        ("comments", &mut kept.comments),
        ("bookmarks", &mut kept.bookmarks),
    ];
    let Some(now) = now else {
        for (kind, n) in kinds {
            *n = entries(before, kind).len() as i64;
        }
        return (changed, deleted);
    };
    for id in paras {
        // A paragraph read does not show (one in a text box, inside a
        // placeholder) is listed as {"id"} alone (rulings B15, R3).
        if ids_only {
            changed.push(id.as_str().into());
            continue;
        }
        let mut unit = BTreeMap::from([("id".to_string(), Value::from(id.as_str()))]);
        if let Some(html) = markup.get(id) {
            unit.insert("html".to_string(), html.as_ref().into());
        }
        changed.push(unit.into());
    }
    for (kind, n) in kinds {
        let mut was = by_id(before, kind);
        let had: HashSet<String> = was.keys().cloned().collect();
        let is = by_id(now, kind);
        let mut gone = Vec::new();
        // Without a plan, the bookmarks that are gone by what a rename
        // leaves as it was.
        let mut moved = HashMap::new();
        if kind == "comments" || kind == "bookmarks" {
            for unit in entries(before, kind).iter().filter_map(object) {
                let id = address(unit).unwrap_or_default();
                if !is.contains_key(&id) {
                    if renamed.is_none()
                        && kind == "bookmarks"
                        && let Some(key) = unnamed(unit)
                    {
                        moved.insert(key, id.clone());
                    }
                    gone.push(id);
                }
            }
        }
        let mut claimed = HashSet::new();
        for unit in entries(now, kind).iter().filter_map(object) {
            let id = address(unit).unwrap_or_default();
            let old = was.get_mut(&id).and_then(VecDeque::pop_front);
            if let Some(old) = old
                && same_unit(kind, old, unit)
                && (kind != "sections" || same_section.is_none_or(|f| f(old, unit)))
            {
                *n += 1;
                continue;
            }
            let mut unit = unit.clone();
            let was = match renamed {
                Some(renamed) => renamed.get(&id).filter(|w| **w != id && had.contains(*w)),
                None if old.is_none() && !moved.is_empty() => {
                    unnamed(&unit).and_then(|key| moved.get(&key))
                }
                None => None,
            };
            if let Some(was) = was
                && claimed.insert(was.clone())
            {
                unit.insert("was".into(), was.as_str().into());
            }
            changed.push(if ids_only {
                id.into()
            } else {
                Value::Object(unit)
            });
        }
        deleted.extend(gone.into_iter().filter(|id| !claimed.contains(id)));
    }
    (changed, deleted)
}

/// entries is the list o holds under kind, empty when it holds none.
fn entries<'a>(o: &'a Object, kind: &str) -> &'a [Value] {
    match o.get(kind) {
        Some(Value::Array(list)) => list,
        _ => &[],
    }
}

/// object is a read value as the object it is, if it is one.
fn object(v: &Value) -> Option<&Object> {
    match v {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

/// address is a read entry's address, its id.
fn address(unit: &Object) -> Option<String> {
    match unit.get("id") {
        Some(Value::String(id)) => Some(id.clone()),
        _ => None,
    }
}

/// by_id is the entries of the list o holds under kind by their address,
/// those of one address (bookmarks of one name) in order.
fn by_id<'a>(o: &'a Object, kind: &str) -> HashMap<String, VecDeque<&'a Object>> {
    let mut out: HashMap<_, VecDeque<_>> = HashMap::new();
    for unit in entries(o, kind).iter().filter_map(object) {
        if let Some(id) = address(unit) {
            out.entry(id).or_default().push_back(unit);
        }
    }
    out
}

/// unnamed is what a rename leaves of a bookmark's entry: where it is and
/// the id the file gives it.
fn unnamed(bookmark: &Object) -> Option<String> {
    let keys = ["ooxml_id", "part", "start", "end"];
    let values = keys.map(|k| bookmark.get(k).cloned().unwrap_or(Value::Null));
    docx_read::encode(&Value::Array(values.into()), false).ok()
}

/// same_unit reports whether two read entries of a kind say the same: for a
/// comment, whatever the offsets of its anchor, which text before it moves.
fn same_unit(kind: &str, a: &Object, b: &Object) -> bool {
    same(a, b) || kind == "comments" && same(&without_offsets(a), &without_offsets(b))
}

/// without_offsets is a comment's entry without start and end of its
/// anchor's ranges.
fn without_offsets(comment: &Object) -> Object {
    let mut comment = comment.clone();
    if let Some(Value::Object(anchor)) = comment.get_mut("anchor")
        && let Some(Value::Array(ranges)) = anchor.get_mut("ranges")
    {
        for range in ranges {
            if let Value::Object(range) = range {
                range.remove("start");
                range.remove("end");
            }
        }
    }
    comment
}

/// same reports whether two read entries are equal as read prints them.
pub(crate) fn same(a: &Object, b: &Object) -> bool {
    let as_printed = |x: &Value, y: &Value| matches!((docx_read::encode(x, false), docx_read::encode(y, false)), (Ok(x), Ok(y)) if x == y);
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((k, x), (l, y))| k == l && as_printed(x, y))
}

/// sameStories reports whether what read shows of the headers and
/// footers of section entry old before the plan, outside their addressed
/// paragraphs, is what it shows of those of entry now after it
/// (Result's stories, by each entry's index).
pub(crate) fn same_stories(res: &ApplyResult, old: &Object, now: &Object) -> bool {
    let index = |o: &Object| match o.get("index") {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    };
    let (Some(i), Some(j)) = (index(old), index(now)) else {
        return true; // no index: nothing to compare, as before B38
    };
    res.stories_before.get(&i) == res.stories_after.get(&j)
}

impl ApplyResult {
    /// SameSection reports whether section entry old of the input and now of
    /// the output show their headers and footers alike outside their
    /// addressed paragraphs (sameStories; ruling B38), for UnitChanges.
    pub fn same_section(&self, old: &Object, now: &Object) -> bool {
        same_stories(self, old, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// unit is a read entry with an address and an index.
    fn unit(id: &str, index: i64) -> Object {
        Object::from([
            ("id".to_string(), id.into()),
            ("index".to_string(), index.into()),
        ])
    }

    /// units is a document's units with one kind of entries.
    fn units(kind: &str, list: Vec<Object>) -> Object {
        Object::from([(
            kind.to_string(),
            Value::Array(list.into_iter().map(Value::Object).collect()),
        )])
    }

    #[test]
    fn a_plan_that_changes_nothing_keeps_every_unit() {
        let mut kept = Kept::default();
        let before = units("tables", vec![unit("table:1", 1), unit("table:2", 2)]);
        let (changed, deleted) = unit_changes(
            &before,
            None,
            &[],
            &["X".into()],
            &BTreeMap::new(),
            None,
            false,
            None,
            &mut kept,
        );
        assert!(changed.is_empty());
        assert_eq!(
            (deleted, kept),
            (
                vec!["X".to_string()],
                Kept {
                    tables: 2,
                    ..Default::default()
                }
            )
        );
    }

    #[test]
    fn paragraphs_show_their_markup_and_gone_comments_are_deleted() {
        let before = units("comments", vec![unit("comment:1", 1)]);
        let markup = BTreeMap::from([("A".to_string(), "<p>a</p>".into())]);
        let paras = ["A".to_string(), "B".to_string()];
        for (ids_only, want) in [
            (false, r#"[{"html":"<p>a</p>","id":"A"},{"id":"B"}]"#),
            (true, r#"["A","B"]"#),
        ] {
            let (changed, deleted) = unit_changes(
                &before,
                Some(&Object::new()),
                &paras,
                &[],
                &markup,
                None,
                ids_only,
                None,
                &mut Kept::default(),
            );
            assert_eq!(
                String::from_utf8(cli::marshal(&changed).unwrap()).unwrap(),
                want
            );
            assert_eq!(deleted, ["comment:1"]);
        }
    }

    /// parsed is a list of units as read prints them.
    fn parsed(kind: &str, list: &str) -> Object {
        Object::from([(
            kind.to_string(),
            gostd::json::parse(list.as_bytes()).unwrap(),
        )])
    }

    #[test]
    fn bookmarks_and_comments_change_with_what_they_say() {
        let mark = |name: &str, id: i64, start: &str, text: &str| {
            format!(
                r#"{{"id":"bookmark:{name}","name":"{name}","ooxml_id":"{id}","start":"{start}","end":"P2","part":"/d","text":"{text}"}}"#
            )
        };
        let note = |start: i64, select: &str| {
            format!(
                r#"[{{"id":"comment:1","anchor":{{"ranges":[{{"at":"P1","start":{start},"end":9,"select":"{select}"}}]}}}}]"#
            )
        };
        let list = |marks: &[String]| format!("[{}]", marks.join(","));
        let a = mark("A", 1, "P1", "x");
        for (kind, before, now, changed, deleted, kept) in [
            // Renamed, with other text in it.
            (
                "bookmarks",
                list(std::slice::from_ref(&a)),
                list(&[mark("B", 1, "P1", "y")]),
                "bookmark:B was bookmark:A",
                "",
                0,
            ),
            // Another bookmark in its place.
            (
                "bookmarks",
                list(std::slice::from_ref(&a)),
                list(&[mark("B", 2, "P1", "x")]),
                "bookmark:B",
                "bookmark:A",
                0,
            ),
            (
                "bookmarks",
                list(std::slice::from_ref(&a)),
                list(&[mark("A", 1, "P2", "x")]),
                "bookmark:A",
                "",
                0,
            ),
            // Two of one name, unchanged.
            (
                "bookmarks",
                list(&[a.clone(), mark("A", 3, "P2", "z")]),
                list(&[a.clone(), mark("A", 3, "P2", "z")]),
                "",
                "",
                2,
            ),
            ("comments", note(2, "s"), note(5, "s"), "", "", 1),
            ("comments", note(2, "s"), note(2, "t"), "comment:1", "", 0),
        ] {
            let mut n = Kept::default();
            let (units, gone) = unit_changes(
                &parsed(kind, &before),
                Some(&parsed(kind, &now)),
                &[],
                &[],
                &BTreeMap::new(),
                None,
                false,
                None,
                &mut n,
            );
            let said = |u: &Value| {
                let f = |k| u.get(k).and_then(Value::as_str);
                let was = f("was").map(|w| format!(" was {w}")).unwrap_or_default();
                f("id").unwrap().to_string() + &was
            };
            let units: Vec<String> = units.iter().map(said).collect();
            assert_eq!(
                (&*units.join(","), &*gone.join(",")),
                (changed, deleted),
                "{now}"
            );
            assert_eq!(n.bookmarks + n.comments, kept, "{now}");
        }
    }

    #[test]
    fn stories_judge_a_section_by_index() {
        let mut res = ApplyResult {
            stories_before: [(1, [1; 2])].into(),
            stories_after: [(1, [1; 2]), (2, [2; 2])].into(),
            ..Default::default()
        };
        assert!(res.same_section(&unit("s", 1), &unit("s", 1)));
        assert!(!res.same_section(&unit("s", 1), &unit("s", 2)));
        assert!(res.same_section(&Object::new(), &unit("s", 2)));
        res.stories_after.clear();
        assert!(!res.same_section(&unit("s", 1), &unit("s", 1)));
        assert!(res.same_section(&unit("s", 3), &unit("s", 3)));
    }
}
