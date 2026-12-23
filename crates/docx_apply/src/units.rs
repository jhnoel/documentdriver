use crate::*;
use docx_read::Object;
use gostd::json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;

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

/// Changes is what turned one document into another, as the documents tell:
/// nothing comes from what the operations reported but the names bookmarks
/// were given.
#[derive(Default)]
pub struct Changes<'a> {
    /// changed and gone are the paragraphs that are new or read differently,
    /// and those that are gone (compare), with the equations and
    /// placeholders the operations deleted.
    pub changed: &'a [String],
    pub gone: &'a [String],
    /// markup is that of the changed ones.
    pub markup: Option<&'a docx_view::Affected>,
    /// renamed are the bookmarks' new and old names, the last one first
    /// named; None finds them in the documents.
    pub renamed: Option<&'a BTreeMap<String, String>>,
    /// same_section also judges a section entry read shows the same (its
    /// headers and footers outside their addressed paragraphs, ruling B38).
    pub same_section: Option<SameSection<'a>>,
    /// ids_only makes each changed entry its address alone.
    pub ids_only: bool,
}

/// What an entry's place in the document says, not what it is: a change of
/// it alone is one of what is around the thing.
const PLACE: [&str; 6] = [
    "id",
    "index",
    "paragraph_start",
    "paragraph_end",
    "start",
    "end",
];

impl Changes<'_> {
    /// lists are the changed and deleted lists of a result (docs/contract.md,
    /// section 5.4) for what turned before into now (None: nothing changed).
    /// Both name each thing once, in document order, a container before what
    /// it holds. changed has an entry for each thing that is new or reads
    /// differently, in read's shape, under its final address:
    ///
    ///   - the document, for its properties and settings that changed;
    ///   - a style that is new, under "style:" and its id;
    ///   - a section, for its own properties, or for the content of its
    ///     headers and footers that has no address (ruling B38);
    ///   - a table, for its structure or format;
    ///   - a paragraph as {id, html}, html its markup, a list item's in a
    ///     list of its own, or {id} alone where read does not show it;
    ///   - a comment thread or a bookmark; one renamed has `was`, its old
    ///     address.
    ///
    /// A thing whose place alone changed is not an entry. deleted has what is
    /// gone, a table, row or column for all it held. The numbers of things
    /// left as they were go into kept.
    pub fn lists(
        &self,
        before: &Things,
        now: Option<&Things>,
        kept: &mut Kept,
    ) -> (Vec<Value>, Vec<String>) {
        let was = &before.read;
        let Some(now) = now else {
            let count = |kind| entries(was, kind).len() as i64;
            (kept.tables, kept.sections, kept.comments, kept.bookmarks) = (
                count("tables"),
                count("sections"),
                count("comments"),
                count("bookmarks"),
            );
            return Default::default();
        };
        let read = &now.read;
        let mut changed = Vec::new();
        if let Some(document) = document_changes(was, read) {
            changed.push((DOCUMENT.to_string(), 0, document));
        }
        for (id, unit) in new_styles(was, read) {
            changed.push((id, 0, unit));
        }
        let deleted = removals_of(self.gone);
        let tables = tables_of(before, now);
        let mut deleted = removals(before, now, &tables, &deleted);

        for (kind, n) in [
            ("sections", &mut kept.sections),
            ("comments", &mut kept.comments),
        ] {
            let old = by_id(was, kind);
            for (id, unit) in addressed(read, kind) {
                let same = old.get(&*id).is_some_and(|old| {
                    same_thing(old, unit)
                        && (kind != "sections" || self.same_section.is_none_or(|f| f(old, unit)))
                });
                if same {
                    *n += 1;
                } else {
                    changed.push((id, now.place_of(unit), unit.clone()));
                }
            }
            let is = by_id(read, kind);
            let ids = addressed(was, kind).map(|(id, _)| id);
            deleted.extend(ids.filter(|id| !is.contains_key(id)));
        }

        let old = by_id(was, "tables");
        for (id, unit) in addressed(read, "tables") {
            let had = table_number(&id)
                .and_then(|j| tables.get(&j))
                .and_then(|i| old.get(&format!("table:{}", i + 1)));
            if had.is_some_and(|old| same_thing(old, unit)) {
                kept.tables += 1;
            } else {
                changed.push((id, now.place_of(unit), unit.clone()));
            }
        }

        let found;
        let renamed = match self.renamed {
            Some(renamed) => renamed,
            None => {
                found = renamed_in(was, read);
                &found
            }
        };
        let old = by_id(was, "bookmarks");
        let is = by_id(read, "bookmarks");
        let mut names = HashSet::new();
        // Those of one name, in order.
        let mut had: HashMap<String, VecDeque<&Object>> = HashMap::new();
        for (id, unit) in addressed(was, "bookmarks") {
            had.entry(id).or_default().push_back(unit);
        }
        for (id, unit) in addressed(read, "bookmarks") {
            let had = had.get_mut(&id).and_then(VecDeque::pop_front);
            if had.is_some_and(|old| same_thing(old, unit)) {
                kept.bookmarks += 1;
                continue;
            }
            let mut unit = unit.clone();
            // A plan's rename is known, whatever has the old name now.
            let known = |name: &&String| **name != id && old.contains_key(*name);
            if let Some(name) = renamed.get(&id).filter(known)
                && names.insert(name.clone())
            {
                unit.insert("was".into(), name.as_str().into());
            }
            changed.push((id, now.place_of(&unit), unit));
        }
        let ids = addressed(was, "bookmarks").map(|(id, _)| id);
        deleted.extend(ids.filter(|id| !is.contains_key(id) && !names.contains(id)));

        let mut items = ListItems::default();
        for id in self.changed {
            // A paragraph read does not show (one in a text box, inside a
            // placeholder) is listed as {"id"} alone (rulings B15, R3).
            let mut unit = Object::from([("id".to_string(), id.as_str().into())]);
            if let Some(html) = self.markup.and_then(|m| m.get(id))
                && !self.ids_only
            {
                unit.insert("html".to_string(), items.of(html, id).into());
            }
            changed.push((id.clone(), now.place(id), unit));
        }

        changed.sort_by_key(|(_, place, _)| *place);
        let mut seen = HashSet::new();
        changed.retain(|(id, _, _)| seen.insert(id.clone()));
        deleted.sort_by_key(|id| before.place(id));
        seen.clear();
        deleted.retain(|id| seen.insert(id.clone()));
        let entry = |(id, _, unit): (String, usize, Object)| match self.ids_only {
            true => id.into(),
            false => Value::Object(unit),
        };
        (changed.into_iter().map(entry).collect(), deleted)
    }
}

/// DOCUMENT is the address of the document itself.
const DOCUMENT: &str = "document";

impl Things {
    /// place is where the thing at address id is in document order; one in a
    /// thing is where that is.
    fn place(&self, id: &str) -> usize {
        let around = std::iter::successors(Some(id), |id| Some(id.rsplit_once('/')?.0));
        let place = around.filter_map(|id| self.places.get(id)).next();
        // The document's own entry is before the first.
        place.map_or(usize::MAX, |at| at + 1)
    }

    /// place_of is where the thing with the read entry unit is: its own
    /// place, or that of the paragraph a comment or a bookmark starts in.
    fn place_of(&self, unit: &Object) -> usize {
        let text = |v: Option<&Value>| match v {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        };
        let anchor = unit.get("anchor").and_then(object);
        let ranges = anchor.map_or(&[][..], |a| entries(a, "ranges"));
        let range = ranges.first().and_then(object);
        text(unit.get("start"))
            .or_else(|| text(range?.get("at")))
            .or_else(|| address(unit))
            .map_or(usize::MAX, |id| self.place(&id))
    }
}

/// removals_of are the addresses of gone but those in another of them.
fn removals_of(gone: &[String]) -> Vec<String> {
    let whole: HashSet<&String> = gone.iter().collect();
    let inside = |id: &str| {
        id.split_once('/')
            .is_some_and(|(p, _)| whole.contains(&p.to_string()))
    };
    let sections = |id: &str| id.starts_with("section:"); // read's entries tell
    let ids = gone.iter().filter(|id| !inside(id) && !sections(id));
    ids.cloned().collect()
}

/// table_number is the index of the table at address id.
fn table_number(id: &str) -> Option<usize> {
    let n: usize = id.strip_prefix("table:")?.parse().ok()?;
    n.checked_sub(1)
}

/// document_changes is the entry of the document itself when a setting of
/// its own changed: the keys that changed, each as read shows it after the
/// plan, the properties without modified. A property that was cleared is not
/// among the properties.
fn document_changes(was: &Object, now: &Object) -> Option<Object> {
    let mut out = Object::new();
    let mut changed = false;
    // The time of the save, which every plan that changes the document
    // sets, is no change of its own.
    let own = |o: &Object, key: &str| {
        let mut value = o.get(key).cloned();
        if let Some(Value::Object(properties)) = &mut value {
            properties.remove("modified");
        }
        value
    };
    for key in ["properties", "even_and_odd"] {
        let value = own(now, key);
        if own(was, key) == value {
            continue;
        }
        changed = true;
        if let Some(value) = value {
            out.insert(key.into(), value);
        }
    }
    out.insert("id".into(), DOCUMENT.into());
    changed.then_some(out)
}

/// renamed_in are the new names, each with the old one, of the bookmarks of
/// was that now has under another name: with the same number in the file, in
/// the same part, on the same text of the same paragraphs.
fn renamed_in(was: &Object, now: &Object) -> BTreeMap<String, String> {
    let key = |o: &Object| {
        ["ooxml_id", "part", "start", "end", "text"]
            .map(|k| docx_read::encode(o.get(k).unwrap_or(&Value::Null), false).unwrap_or_default())
    };
    let (old, new) = (by_id(was, "bookmarks"), by_id(now, "bookmarks"));
    let gone: HashMap<_, _> = addressed(was, "bookmarks")
        .filter(|(id, _)| !new.contains_key(id))
        .map(|(id, o)| (key(o), id))
        .collect();
    addressed(now, "bookmarks")
        .filter(|(id, _)| !old.contains_key(id))
        .filter_map(|(id, o)| Some((id, gone.get(&key(o))?.clone())))
        .collect()
}

/// ListItems cuts a list's markup to one item.
#[derive(Default)]
struct ListItems {
    /// By the markup of the lists cut, each paragraph's own.
    lists: HashMap<*const u8, HashMap<String, String>>,
}

impl ListItems {
    /// of is what html, the markup of the block with paragraph id, shows of
    /// that paragraph: in a list, the list with its item alone.
    fn of(&mut self, html: &Rc<str>, id: &str) -> String {
        if !html.starts_with("<ol") && !html.starts_with("<ul") {
            return html.to_string();
        }
        let items = self
            .lists
            .entry(html.as_ptr())
            .or_insert_with(|| list_items(html));
        items
            .get(id)
            .map_or_else(|| html.to_string(), String::clone)
    }
}

/// list_items are the items of the list html starts with, each paragraph's
/// in the list it is an item of, with what follows the outer list (notes).
fn list_items(html: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let html = &htmlx::normalize_newlines(html);
    let options = htmlx::Options {
        aside: true,
        skip_text: true,
        ..Default::default()
    };
    let Ok(root) = htmlx::parse_html(html, &options) else {
        return out;
    };
    let part = |from: i64, to: i64| html.get(from as usize..to as usize).unwrap_or_default();
    let Some(outer) = first_element(&root).filter(|n| n.end >= 0) else {
        return out;
    };
    let rest = part(outer.end, html.len() as i64);
    // Each list item on the way, with its list.
    let mut stack = vec![(outer, None::<(Rc<htmlx::Node>, Rc<htmlx::Node>)>)];
    while let Some((n, item)) = stack.pop() {
        if let (Some(id), Some((list, li))) = (n.attr("id"), &item)
            && is_paragraph_tag(&n.tag)
        {
            let own = [
                part(list.start, list.off),
                part(li.start, li.off),
                part(n.start, n.end),
                &format!("</li></{}>", list.tag),
                rest,
            ];
            out.entry(id.to_string()).or_insert_with(|| own.concat());
            continue;
        }
        for kid in n.kids.iter().filter(|k| !k.tag.is_empty()) {
            let item = match &*kid.tag {
                "li" => Some((n.clone(), kid.clone())),
                _ => item.clone(),
            };
            stack.push((kid.clone(), item));
        }
    }
    out
}

/// entries is the list o holds under kind, empty when it holds none.
pub(crate) fn entries<'a>(o: &'a Object, kind: &str) -> &'a [Value] {
    match o.get(kind) {
        Some(Value::Array(list)) => list,
        _ => &[],
    }
}

/// object is a read value as the object it is, if it is one.
pub(crate) fn object(v: &Value) -> Option<&Object> {
    match v {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

/// address is a read entry's address, its id.
pub(crate) fn address(unit: &Object) -> Option<String> {
    match unit.get("id") {
        Some(Value::String(id)) => Some(id.clone()),
        _ => None,
    }
}

/// new_styles are the styles of now that was does not define, each under
/// "style:" and its id.
fn new_styles(was: &Object, now: &Object) -> Vec<(String, Object)> {
    let old = by_id(was, "styles");
    addressed(now, "styles")
        .filter(|(id, _)| !old.contains_key(id))
        .map(|(id, unit)| {
            let id = format!("style:{id}");
            let mut unit = unit.clone();
            unit.insert("id".into(), id.as_str().into());
            (id, unit)
        })
        .collect()
}

/// addressed are the entries of the list o holds under kind that have an
/// address, with it.
fn addressed<'a>(o: &'a Object, kind: &str) -> impl Iterator<Item = (String, &'a Object)> {
    let units = entries(o, kind).iter().filter_map(object);
    units.filter_map(|unit| Some((address(unit)?, unit)))
}

/// int is the number o holds under key.
pub(crate) fn int(o: &Object, key: &str) -> Option<i64> {
    match o.get(key) {
        Some(Value::Int(i)) => Some(*i),
        _ => None,
    }
}

/// byID indexes the entries of the list o holds under kind by their
/// address.
pub(crate) fn by_id<'a>(o: &'a Object, kind: &str) -> HashMap<String, &'a Object> {
    entries(o, kind)
        .iter()
        .filter_map(|u| object(u))
        .filter_map(|unit| Some((address(unit)?, unit)))
        .collect()
}

/// same_thing reports whether two read entries are of a thing that did not
/// change: equal as read prints them, but for its place (PLACE), a comment's
/// also in its ranges.
pub(crate) fn same_thing(a: &Object, b: &Object) -> bool {
    let shown = |o: &Object| {
        let mut o = o.clone();
        let place = |k: &str, v: &Value| PLACE.contains(&k) && !matches!(v, Value::String(_));
        o.retain(|k, v| k != "id" && !place(k, v));
        if let Some(Value::Object(anchor)) = o.get_mut("anchor")
            && let Some(Value::Array(ranges)) = anchor.get_mut("ranges")
        {
            for range in ranges {
                if let Value::Object(range) = range {
                    range.retain(|k, v| !place(k, v));
                }
            }
        }
        docx_read::encode(&Value::Object(o), false).ok()
    };
    matches!((shown(a), shown(b)), (Some(a), Some(b)) if a == b)
}

/// sameStories reports whether what read shows of the headers and
/// footers of section entry old before the plan, outside their addressed
/// paragraphs, is what it shows of those of entry now after it
/// (Result's stories, by each entry's index).
pub(crate) fn same_stories(
    [before, after]: [&BTreeMap<i64, Sum>; 2],
    old: &Object,
    now: &Object,
) -> bool {
    let (Some(i), Some(j)) = (int(old, "index"), int(now, "index")) else {
        return true; // no index: nothing to compare, as before B38
    };
    before.get(&i) == after.get(&j)
}

impl ApplyResult {
    /// SameSection reports whether section entry old of the input and now of
    /// the output show their headers and footers alike outside their
    /// addressed paragraphs (sameStories; ruling B38), for UnitChanges.
    pub fn same_section(&self, old: &Object, now: &Object) -> bool {
        same_stories([&self.stories_before, &self.stories_after], old, now)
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

    /// parsed is a list of units as read prints them.
    fn parsed(kind: &str, list: &str) -> Things {
        Things {
            read: Object::from([(
                kind.to_string(),
                gostd::json::parse(list.as_bytes()).unwrap(),
            )]),
            ..Default::default()
        }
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
            // Renamed.
            (
                "bookmarks",
                list(std::slice::from_ref(&a)),
                list(&[mark("B", 1, "P1", "x")]),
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
            let (units, gone) =
                Changes::default().lists(&parsed(kind, &before), Some(&parsed(kind, &now)), &mut n);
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

    /// The document's entry has the keys that changed as they are after the
    /// plan; what was cleared is absent, never null.
    #[test]
    fn document_entry() {
        let read = |title: &str, on: Option<bool>| {
            let mut properties = Object::new();
            properties.insert("creator".into(), "C".into());
            if !title.is_empty() {
                properties.insert("title".into(), title.into());
            }
            let mut o = Object::new();
            o.insert("properties".into(), properties.into());
            if let Some(on) = on {
                o.insert("even_and_odd".into(), on.into());
            }
            o
        };
        let shown = |was: &Object, now: &Object| {
            document_changes(was, now).map(|o| docx_read::encode(&o.into(), false).unwrap())
        };
        let full = read("T", Some(true));
        assert_eq!(shown(&full, &full), None);
        assert_eq!(
            shown(&full, &read("", Some(true))).unwrap().trim(),
            r#"{"id":"document","properties":{"creator":"C"}}"#
        );
        assert_eq!(
            shown(&read("", None), &full).unwrap().trim(),
            r#"{"even_and_odd":true,"id":"document","properties":{"creator":"C","title":"T"}}"#
        );
        assert_eq!(
            shown(&full, &read("T", None)).unwrap().trim(),
            r#"{"id":"document"}"#
        );
    }
}
