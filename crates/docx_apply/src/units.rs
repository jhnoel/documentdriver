use crate::*;
use docx_read::Object;
use gostd::json::{Number, Value};
use std::any::Any;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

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
///   - a new or changed comment thread, as read's comments entry.
///
/// Deleted are the paragraphs and comments that are gone. Tables and
/// sections are addressed by position, so one that was removed shows as a
/// change of those after it.
///
/// With idsOnly each entry is the unit's address alone. A plan that
/// changed nothing has no output model and no units. before are the
/// input's units, read from apply's model of it (Options.Input); the
/// output's model and the paragraphs' markup are apply's too.
pub fn changed_units(before: &Object, res: &ApplyResult, ids_only: bool) -> gostd::Result<(Vec<Value>, Vec<String>)> {
    let now = res.output.as_ref().map(|d| docx_read::units(d));
    let same = |old: &Object, now: &Object| res.same_section(old, now);
    unit_changes(before, now.as_ref(), &res.changed, &res.deleted, &res.markup, ids_only, Some(&same), &mut Kept::default())
}

/// Kept counts the tables, sections and comment threads read shows the
/// same before and after a plan (the result's unchanged counts).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub tables: i64,
    pub sections: i64,
    pub comments: i64,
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
/// ruling B38). docx diff calls it for two documents.
#[allow(clippy::too_many_arguments)]
pub fn unit_changes(before: &Object, now: Option<&Object>, paras: &[String], gone: &[String], markup: &BTreeMap<String, String>, ids_only: bool, same_section: Option<SameSection>, kept: &mut Kept) -> gostd::Result<(Vec<Value>, Vec<String>)> {
    let (mut changed, mut deleted) = (Vec::new(), gone.to_vec());
    let kinds = [("tables", &mut kept.tables), ("sections", &mut kept.sections), ("comments", &mut kept.comments)];
    let Some(now) = now else {
        for (kind, n) in kinds {
            *n = entries(before, kind).len() as i64;
        }
        return Ok((changed, deleted));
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
            unit.insert("html".to_string(), html.as_str().into());
        }
        changed.push(unit.into());
    }
    for (kind, n) in kinds {
        let was = by_id(before, kind);
        for unit in entries(now, kind).iter().filter_map(|u| object(&**u)) {
            let id = address(unit);
            if let Some(old) = was.get(id.as_deref().unwrap_or_default())
                && same(old, unit)
                && (kind != "sections" || same_section.is_none_or(|f| f(old, unit)))
            {
                *n += 1;
                continue;
            }
            changed.push(if ids_only { id.unwrap_or_default().into() } else { json_value(unit)? });
        }
        if kind == "comments" {
            let is = by_id(now, kind);
            let ids = entries(before, kind).iter().filter_map(|u| object(&**u)).map(|unit| address(unit).unwrap_or_default());
            deleted.extend(ids.filter(|id| !is.contains_key(id)));
        }
    }
    Ok((changed, deleted))
}

/// entries is the list o holds under kind, empty when it holds none.
fn entries<'a>(o: &'a Object, kind: &str) -> &'a [Rc<dyn Any>] {
    o.get(kind).and_then(|list| list.downcast_ref::<Vec<Rc<dyn Any>>>()).map_or(&[], Vec::as_slice)
}

/// object is a read value as the object it is, if it is one.
fn object(v: &dyn Any) -> Option<&Object> {
    v.downcast_ref()
}

/// text is a read value as the string it is, if it is one.
fn text(v: &dyn Any) -> Option<String> {
    if let Some(s) = v.downcast_ref::<String>() {
        return Some(s.clone());
    }
    if let Some(s) = v.downcast_ref::<&'static str>() {
        return Some(s.to_string());
    }
    v.downcast_ref::<Cow<'static, str>>().map(|s| s.to_string())
}

/// address is a read entry's address, its id.
fn address(unit: &Object) -> Option<String> {
    text(&**unit.get("id")?)
}

/// json_value is read value v for the JSON result: the types
/// docx_read::encode writes.
fn json_value(v: &dyn Any) -> gostd::Result<Value> {
    if let Some(s) = text(v) {
        return Ok(s.into());
    }
    if let Some(o) = object(v) {
        let members: gostd::Result<BTreeMap<_, _>> = o.iter().map(|(k, v)| Ok((k.clone(), json_value(&**v)?))).collect();
        return Ok(members?.into());
    }
    if let Some(list) = v.downcast_ref::<Vec<Rc<dyn Any>>>() {
        return Ok(Value::Array(list.iter().map(|x| json_value(&**x)).collect::<gostd::Result<_>>()?));
    }
    if let Some(list) = v.downcast_ref::<Vec<Object>>() {
        return Ok(Value::Array(list.iter().map(|x| json_value(x)).collect::<gostd::Result<_>>()?));
    }
    if let Some(list) = v.downcast_ref::<Vec<String>>() {
        return Ok(list.clone().into());
    }
    if let Some(b) = v.downcast_ref::<bool>() {
        return Ok((*b).into());
    }
    if let Some(n) = v.downcast_ref::<i64>() {
        return Ok((*n).into());
    }
    if let Some(n) = v.downcast_ref::<u32>() {
        return Ok((*n).into());
    }
    if let Some(n) = v.downcast_ref::<u64>() {
        return Ok(Number::from(n.to_string()).into());
    }
    if let Some(n) = v.downcast_ref::<Number>() {
        return Ok(n.clone().into()); // a section's length in points
    }
    if v.is::<()>() {
        return Ok(Value::Null);
    }
    gostd::bail!("read: cannot encode a value of the result as JSON")
}

/// byID indexes the entries of the list o holds under kind by their
/// address.
pub(crate) fn by_id<'a>(o: &'a Object, kind: &str) -> HashMap<String, &'a Object> {
    entries(o, kind).iter().filter_map(|u| object(&**u)).filter_map(|unit| Some((address(unit)?, unit))).collect()
}

/// same reports whether two read entries are equal as read prints them.
pub(crate) fn same(a: &Object, b: &Object) -> bool {
    match (docx_read::encode(a, false), docx_read::encode(b, false)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// sameStories reports whether what read shows of the headers and
/// footers of section entry old before the plan, outside their addressed
/// paragraphs, is what it shows of those of entry now after it
/// (Result's stories, by each entry's index).
pub(crate) fn same_stories(res: &ApplyResult, old: &Object, now: &Object) -> bool {
    let index = |o: &Object| o.get("index").and_then(|v| v.downcast_ref::<i64>().copied());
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
        Object::from([("id".to_string(), Rc::new(id.to_string()) as Rc<dyn Any>), ("index".to_string(), Rc::new(index) as Rc<dyn Any>)])
    }

    /// units is a document's units with one kind of entries.
    fn units(kind: &str, list: Vec<Object>) -> Object {
        let list: Vec<Rc<dyn Any>> = list.into_iter().map(|o| Rc::new(o) as Rc<dyn Any>).collect();
        Object::from([(kind.to_string(), Rc::new(list) as Rc<dyn Any>)])
    }

    #[test]
    fn a_plan_that_changes_nothing_keeps_every_unit() {
        let mut kept = Kept::default();
        let before = units("tables", vec![unit("table:1", 1), unit("table:2", 2)]);
        let (changed, deleted) = unit_changes(&before, None, &[], &["X".into()], &BTreeMap::new(), false, None, &mut kept).unwrap();
        assert!(changed.is_empty());
        assert_eq!((deleted, kept), (vec!["X".to_string()], Kept { tables: 2, ..Default::default() }));
    }

    #[test]
    fn paragraphs_show_their_markup_and_gone_comments_are_deleted() {
        let before = units("comments", vec![unit("comment:1", 1)]);
        let markup = BTreeMap::from([("A".to_string(), "<p>a</p>".to_string())]);
        let paras = ["A".to_string(), "B".to_string()];
        for (ids_only, want) in [(false, r#"[{"html":"<p>a</p>","id":"A"},{"id":"B"}]"#), (true, r#"["A","B"]"#)] {
            let (changed, deleted) = unit_changes(&before, Some(&Object::new()), &paras, &[], &markup, ids_only, None, &mut Kept::default()).unwrap();
            assert_eq!(String::from_utf8(cli::marshal(&changed).unwrap()).unwrap(), want);
            assert_eq!(deleted, ["comment:1"]);
        }
    }

    #[test]
    fn stories_judge_a_section_by_index() {
        let mut res = ApplyResult { stories_before: [(1, [1; 32])].into(), stories_after: [(1, [1; 32]), (2, [2; 32])].into(), ..Default::default() };
        assert!(res.same_section(&unit("s", 1), &unit("s", 1)));
        assert!(!res.same_section(&unit("s", 1), &unit("s", 2)));
        assert!(res.same_section(&Object::new(), &unit("s", 2)));
        res.stories_after.clear();
        assert!(!res.same_section(&unit("s", 1), &unit("s", 1)));
        assert!(res.same_section(&unit("s", 3), &unit("s", 3)));
    }
}
