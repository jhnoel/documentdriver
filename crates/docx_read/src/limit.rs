use crate::*;
use gostd::json::Value;
use std::collections::BTreeSet;

/// limit cuts the result of a read of kind to n entries (0 is no limit):
/// the paragraphs of a document's markup, the entries of another kind's
/// list. What a document lists beside its markup is cut with it: tables,
/// equations, selections, images and comments of the paragraphs left out;
/// sections, styles and properties are the whole document's. A cut result
/// has truncated.after, the address of the last entry kept, and a note.
pub fn limit(res: &mut ReadResult, kind: &str, n: i64) {
    let Ok(n) = usize::try_from(n) else { return };
    if n == 0 {
        return;
    }
    let (after, what) = if kind == "document" {
        let markup = res.value.get("markup").and_then(Value::as_str);
        let Some(cut) = docx_view::cut_markup(markup.unwrap_or_default(), n) else {
            return;
        };
        keep_shown(&mut res.value, &cut.ids, &cut.sources);
        res.value.insert("markup".into(), cut.html.into());
        (cut.after, "paragraphs")
    } else {
        let Some(Value::Array(list)) = res.value.get_mut(kind) else {
            return;
        };
        if list.len() <= n {
            return;
        }
        list.truncate(n);
        let last = list.last().and_then(|e| e.get("id").or(e.get("url")));
        (last.and_then(Value::as_str).map(str::to_string), "entries")
    };
    let mut truncated = Object::new();
    if let Some(after) = &after {
        truncated.insert("after".into(), after.as_str().into());
    }
    res.value.insert("truncated".into(), truncated.into());
    res.notes.push(docx_model::Note {
        at: after.unwrap_or_else(|| "document".into()),
        reason: format!("read stopped after {n} {what} at --limit"),
    });
}

/// keep_shown drops from a document's lists what belongs to paragraphs
/// and tables not in ids, and the images not in sources.
fn keep_shown(value: &mut Object, ids: &BTreeSet<String>, sources: &BTreeSet<String>) {
    let shown = |v: Option<&Value>| v.and_then(Value::as_str).is_some_and(|id| ids.contains(id));
    retain(value.get_mut("tables"), |t| shown(t.get("id")));
    retain(value.get_mut("equations"), |e| shown(e.get("at")));
    retain(value.get_mut("assets"), |a| {
        let url = a.get("url").and_then(Value::as_str);
        url.is_some_and(|url| sources.contains(url))
    });
    if let Some(Value::Object(selections)) = value.get_mut("selections") {
        retain(selections.get_mut("paragraphs"), |s| {
            shown(s.as_array().and_then(|pair| pair.first()))
        });
    }
    retain(value.get_mut("comments"), |c| {
        let ranges = c.get("anchor").and_then(|a| a.get("ranges"));
        let ranges = ranges.and_then(Value::as_array).unwrap_or_default();
        ranges.is_empty() || ranges.iter().any(|r| shown(r.get("at")))
    });
}

/// retain keeps the items of list that keep accepts.
fn retain(list: Option<&mut Value>, keep: impl FnMut(&Value) -> bool) {
    if let Some(Value::Array(list)) = list {
        list.retain(keep);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// read_at reads a document of four paragraphs, the second a tracked
    /// insertion, the third in a table, at limit n.
    fn read_at(kind: &str, n: i64) -> Object {
        let p = |id: &str, r: &str| format!(r#"<w:p w14:paraId="0000000{id}">{r}</w:p>"#);
        let run = "<w:r><w:t>x</w:t></w:r>";
        let ins = |id| format!(r#"<w:ins w:id="{id}" w:author="A">{run}</w:ins>"#);
        let body = [
            p("1", run),
            p("2", &ins(5)),
            format!(
                "<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
                p("3", &ins(6))
            ),
            p("4", &ins(7)),
        ];
        let b = testdoc::doc_only(&body.concat());
        let mut res = read(&b, kind, "", &Options::default()).expect("reads");
        limit(&mut res, kind, n);
        res.object()
    }

    /// count is the length of list key of o.
    fn count(o: &Object, key: &str) -> usize {
        o.get(key).and_then(Value::as_array).map_or(0, <[_]>::len)
    }

    /// after is the truncated.after of o.
    fn after(o: &Object) -> Option<&str> {
        o.get("truncated")?.get("after")?.as_str()
    }

    #[test]
    fn a_document_is_cut_at_a_paragraph() {
        let two = read_at("document", 2);
        let markup = two.get("markup").and_then(Value::as_str).unwrap();
        assert_eq!(markup.matches("<p ").count(), 2, "{markup}");
        assert!(markup.ends_with("</section>"), "{markup}");
        assert_eq!((after(&two), count(&two, "tables")), (Some("00000002"), 0));
        let pairs = two.get("selections").and_then(|s| s.get("paragraphs"));
        assert_eq!(pairs.and_then(Value::as_array).map(<[_]>::len), Some(1));
        assert_eq!(count(&two, "notes"), 1);
        assert_eq!(count(&read_at("document", 3), "tables"), 1);
    }

    #[test]
    fn a_list_is_cut_at_an_entry() {
        let two = read_at("revisions", 2);
        assert_eq!(
            (count(&two, "revisions"), after(&two)),
            (2, Some("revision:6"))
        );
    }

    #[test]
    fn all_of_it_is_no_cut() {
        for (kind, n) in [("document", 0), ("document", 4), ("revisions", 3)] {
            let all = read_at(kind, n);
            assert!(!all.contains_key("truncated"), "{kind} {n}");
            assert_eq!(count(&all, "notes"), 0, "{kind} {n}");
        }
    }
}
