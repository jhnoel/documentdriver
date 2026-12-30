use crate::*;
use gostd::json::Value;
use std::collections::BTreeSet;

/// page cuts the result of a read of kind to the entries window shows: the
/// paragraphs of a document's markup, the entries of another kind's list.
/// What a document lists beside its markup is cut with it: tables,
/// equations, selections, images and comments of the paragraphs left out;
/// sections and properties are the whole document's. A cut result has
/// page, which entries of how many it shows, and, when some come after
/// them, truncated.after, the address of the last one kept, and a note.
pub fn page(res: &mut ReadResult, kind: &str, window: docx_view::Window) {
    let (after, shown, total, what) = if kind == "document" {
        let markup = res.value.get("markup").and_then(Value::as_str);
        let Some(cut) = docx_view::cut_markup(markup.unwrap_or_default(), window) else {
            return;
        };
        keep_shown(&mut res.value, &cut.ids, &cut.sources);
        res.value.insert("markup".into(), cut.html.into());
        (cut.after, cut.shown, cut.total, "paragraphs")
    } else {
        let Some(Value::Array(list)) = res.value.get_mut(kind) else {
            return;
        };
        let total = list.len();
        let Some(shown) = window.range(total) else {
            return;
        };
        list.truncate(shown.end);
        list.drain(..shown.start);
        let last = list.last().and_then(|e| e.get("id").or(e.get("url")));
        let after = last.and_then(Value::as_str).map(str::to_string);
        (after, shown, total, "entries")
    };
    let page = object! {
        "offset" => shown.start as i64, "count" => shown.len() as i64, "total" => total as i64
    };
    res.value.insert("page".into(), page.into());
    if shown.end == total {
        return;
    }
    let mut truncated = Object::new();
    if let Some(after) = &after {
        truncated.insert("after".into(), after.as_str().into());
    }
    res.value.insert("truncated".into(), truncated.into());
    res.notes.push(docx_model::Note {
        at: after.unwrap_or_else(|| "document".into()),
        reason: format!(
            "read stopped after {} {what} at --limit: --offset {} reads on",
            shown.len(),
            shown.end
        ),
    });
}

/// around is the window of n paragraphs of a read document with the element
/// whose address is at in the middle, None when the markup has none.
pub fn around(res: &ReadResult, at: &str, n: usize) -> Option<docx_view::Window> {
    let markup = res.value.get("markup").and_then(Value::as_str)?;
    let place = docx_view::paragraph_place(markup, at)?;
    Some(docx_view::Window {
        offset: place.saturating_sub(n.saturating_sub(1) / 2),
        count: n,
    })
}

/// hide_ids takes the addresses of paragraphs, tables, rows and cells out
/// of a read document's markup.
pub fn hide_ids(res: &mut ReadResult) {
    let markup = res.value.get("markup").and_then(Value::as_str);
    if let Some(markup) = markup.map(docx_view::without_ids) {
        res.value.insert("markup".into(), markup.into());
    }
}

/// hide_layout takes the layout out of a read document's markup and says so
/// in left_out, when it had any.
pub fn hide_layout(res: &mut ReadResult) {
    let markup = res.value.get("markup").and_then(Value::as_str);
    if let Some(markup) = markup.and_then(docx_view::without_layout) {
        res.value.insert("markup".into(), markup.into());
        let layout = Value::Array(vec!["layout".into()]);
        res.value.insert("left_out".into(), layout);
    }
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
    /// insertion, the third in a table, count of them from offset.
    fn read_page(kind: &str, offset: usize, count: usize) -> Object {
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
        page(&mut res, kind, docx_view::Window { offset, count });
        res.object()
    }

    /// read_at is read_page from the start.
    fn read_at(kind: &str, n: usize) -> Object {
        read_page(kind, 0, n)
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
    fn a_page_says_where_it_is() {
        let numbers = |o: &Object| {
            let page = o.get("page").unwrap();
            ["offset", "count", "total"].map(|k| page.get(k).and_then(Value::as_int).unwrap())
        };
        let middle = read_page("document", 1, 2);
        assert_eq!(numbers(&middle), [1, 2, 4]);
        assert_eq!(
            (after(&middle), count(&middle, "tables")),
            (Some("00000003"), 1)
        );
        // The last page is not cut.
        for (kind, offset, want) in [("document", 3, [3, 1, 4]), ("revisions", 1, [1, 2, 3])] {
            let last = read_page(kind, offset, 5);
            assert_eq!(numbers(&last), want);
            assert_eq!((after(&last), count(&last, "notes")), (None, 0));
        }
        assert_eq!(count(&read_page("revisions", 9, 5), "revisions"), 0);
    }

    #[test]
    fn a_paragraph_in_its_context() {
        let b = testdoc::doc_only(
            &(1..=9)
                .map(|i| format!(r#"<w:p w14:paraId="0000000{i}"><w:r><w:t>{i}</w:t></w:r></w:p>"#))
                .collect::<String>(),
        );
        let res = read(&b, "document", "", &Options::default()).unwrap();
        let at = |id, n| around(&res, id, n).map(|w| (w.offset, w.count));
        assert_eq!(at("00000005", 3), Some((3, 3)));
        assert_eq!(at("00000001", 5), Some((0, 5)));
        assert_eq!(at("0000000A", 5), None);
    }

    #[test]
    fn all_of_it_is_no_cut() {
        for (kind, n) in [("document", 9), ("document", 4), ("revisions", 3)] {
            let all = read_at(kind, n);
            assert!(!all.contains_key("truncated") && !all.contains_key("page"));
            assert_eq!(count(&all, "notes"), 0, "{kind} {n}");
        }
    }
}
