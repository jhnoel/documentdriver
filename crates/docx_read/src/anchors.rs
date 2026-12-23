use crate::*;
use docx_model::{RevWrap, Shown};
use gostd::json::Value;
use ooxml_tree::Node;
use std::collections::HashMap;

/// commentSpan is a comment range in one paragraph's all-view offsets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CommentSpan {
    pub(crate) id: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// maxAnchorRanges and maxAnchorText bound what read lists of comment
/// ranges in one document: their number, and the characters they mark
/// together. Ranges that overlap over many paragraphs repeat the text.
const MAX_ANCHOR_RANGES: i64 = 100_000;
const MAX_ANCHOR_TEXT: i64 = 16 << 20;

/// documentCommentAnchors maps each comment id to its ranges, paragraph by
/// paragraph, in the final-view selection space (commands/reading.rs
/// comment_anchors): the paragraph address, start and end, the selected
/// text and its occurrence, the all-view locator, and the marked text when
/// it differs from the selection. A range open at a paragraph's end
/// continues at the start of the next. Past maxAnchorRanges or
/// maxAnchorText it lists no more, with a note.
pub(crate) fn document_comment_anchors(st: &docx_model::Document) -> HashMap<String, Vec<Object>> {
    let ids = st.para_ids();
    let mut out: HashMap<String, Vec<Object>> = HashMap::new();
    let Some(body) = st.xml.body() else {
        return out;
    };
    // Open ranges: id and start, in opening order.
    let mut active: Vec<CommentSpan> = Vec::new();
    // What may still be listed.
    let (mut ranges, mut text) = (MAX_ANCHOR_RANGES, MAX_ANCHOR_TEXT);
    let mut full = false;
    let mut paragraph = |node: Node, active: &mut Vec<CommentSpan>| {
        if full {
            return;
        }
        for a in active.iter_mut() {
            a.start = 0;
        }
        let mut w = AnchorWalk::Within {
            off: 0,
            spans: Vec::new(),
        };
        walk_anchors(node, false, active, &mut w);
        let AnchorWalk::Within { off, mut spans } = w else {
            return;
        };
        spans.extend(active.iter().map(|a| CommentSpan {
            end: off,
            ..a.clone()
        }));
        let Some(id) = ids.ids.get(&node) else { return };
        if spans.is_empty() {
            return;
        }
        let segs = docx_model::build_segments(node);
        let current = current_text(&segs);
        let all = docx_model::all_text(&segs);
        let to_current = |b: i64| -> i64 {
            segs.iter()
                .filter(|s| s.wrap != RevWrap::WrapDel)
                .map(|s| (b.min(s.end) - s.start).max(0))
                .sum()
        };
        for sp in spans {
            ranges -= 1;
            text -= sp.end - sp.start;
            if ranges < 0 || text < 0 {
                full = true;
                st.pkg.note(
                    &st.pkg.document_part_name(),
                    &format!("the comments mark more than {MAX_ANCHOR_RANGES} ranges or {MAX_ANCHOR_TEXT} characters: the anchors of the comments list the first ones only"),
                );
                return;
            }
            let (start, end) = (to_current(sp.start), to_current(sp.end));
            let sel = docx_model::char_slice(&current, start, end);
            let occurrence = if sel.is_empty() {
                None
            } else {
                occurrence_at(&current, &sel, start)
            };
            let marked = docx_model::char_slice(&all, sp.start, sp.end);
            let differs = marked != sel;
            let mut r = object! {
                "at" => id.id.as_str(), "start" => start, "end" => end, "select" => sel, "occurrence" => opt_value(occurrence),
            };
            if differs {
                r.insert("marked_text".into(), marked.into());
            }
            out.entry(sp.id).or_default().push(r);
        }
    };
    walk_anchors(
        body,
        false,
        &mut active,
        &mut AnchorWalk::Between {
            paragraph: &mut paragraph,
            held: &docx_model::find_text_boxes(body).by_host(),
        },
    );
    out
}

/// occurrenceAt is the 1-based index of the non-overlapping match of sel in
/// s that starts at character start, or nil when none does.
pub(crate) fn occurrence_at(s: &str, sel: &str, start: i64) -> Option<i64> {
    // chars counts the characters before byte from.
    let (mut n, mut from, mut chars) = (0, 0, 0);
    loop {
        let at = from + s[from..].find(sel)?;
        n += 1;
        chars += s[from..at].chars().count();
        if chars as i64 == start {
            return Some(n);
        }
        from = at + sel.len();
        chars += sel.chars().count();
    }
}

/// AnchorWalk is where walk_anchors is: between paragraphs, each whole one
/// given to the function with the open ranges, then the text boxes it
/// holds (held) walked as stories of their own, or within one, with the
/// all-view offset and the ranges that ended.
pub(crate) enum AnchorWalk<'a> {
    Between {
        paragraph: &'a mut dyn FnMut(Node, &mut Vec<CommentSpan>),
        held: &'a HashMap<Node, Vec<Node>>,
    },
    Within {
        off: i64,
        spans: Vec<CommentSpan>,
    },
}

/// walkAnchors records comment ranges and counts all-view text offsets
/// below n. Between paragraphs it updates open ranges and dispatches whole
/// paragraphs. Within one paragraph it counts each
/// element as the paragraph text does (model.ShownAs, model.BuildSegments),
/// inRun saying whether n is a run, and skips nested stories. Recursion is
/// bounded by the tokenizer's depth limit.
pub(crate) fn walk_anchors(
    n: Node,
    in_run: bool,
    active: &mut Vec<CommentSpan>,
    w: &mut AnchorWalk,
) {
    for c in n.children_seq() {
        if docx_model::is_w(c, "p") {
            if let AnchorWalk::Between { paragraph, held } = w {
                paragraph(c, active);
                let held = *held;
                for &content in held.get(&c).into_iter().flatten() {
                    walk_anchors(content, false, &mut Vec::new(), w);
                }
            }
        } else if docx_model::is_w(c, "pPr") {
        } else if docx_model::is_w(c, "commentRangeStart") {
            let start = match w {
                AnchorWalk::Within { off, .. } => *off,
                AnchorWalk::Between { .. } => 0,
            };
            if let Some(id) = docx_model::attr(c, "id") {
                let mut found = false;
                for a in active.iter_mut().filter(|a| a.id == id) {
                    a.start = start;
                    found = true;
                }
                if !found {
                    active.push(CommentSpan {
                        id: id.into_owned(),
                        start,
                        end: 0,
                    });
                }
            }
        } else if docx_model::is_w(c, "commentRangeEnd") {
            if let Some(id) = docx_model::attr(c, "id")
                && let Some(i) = active.iter().position(|a| a.id == id)
            {
                let a = active.remove(i);
                if let AnchorWalk::Within { off, spans } = w {
                    spans.push(CommentSpan { end: *off, ..a });
                }
            }
        } else if let AnchorWalk::Within { off, .. } = w {
            match docx_model::shown_as(c, in_run) {
                s @ (Shown::ShownText
                | Shown::ShownDeleted
                | Shown::ShownChar
                | Shown::ShownObject) => {
                    *off += s.text(c).chars().count() as i64;
                }
                Shown::ShownRun => walk_anchors(c, true, active, w),
                Shown::ShownContent => walk_anchors(c, false, active, w),
                Shown::ShownBranch => {
                    if let Some(b) = docx_model::alternate_content_branch(c) {
                        walk_anchors(b, false, active, w);
                    }
                }
                Shown::ShownNot | Shown::ShownStray => {}
            }
        } else if docx_model::is_local(c, "AlternateContent") {
            if let Some(b) = docx_model::alternate_content_branch(c) {
                walk_anchors(b, false, active, w);
            }
        } else {
            walk_anchors(c, false, active, w);
        }
    }
}

/// An optional value as JSON: null when there is none.
pub(crate) fn opt_value<T: Into<Value>>(v: Option<T>) -> Value {
    v.map_or(Value::Null, Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occurrences() {
        assert_eq!(occurrence_at("é-aa-aa", "aa", 2), Some(1));
        assert_eq!(occurrence_at("é-aa-aa", "aa", 5), Some(2));
        // Matches do not overlap.
        assert_eq!(occurrence_at("aaa", "aa", 1), None);
        assert_eq!(occurrence_at("abc", "x", 0), None);
    }

    /// Overlapping ranges are listed up to a number and an amount of text,
    /// with one note.
    #[test]
    fn anchor_limits() {
        for (comments, paragraphs, text, want) in [
            (400, 250, "x".to_string(), 100_000),
            (400, 260, "x".to_string(), 100_000),
            (16, 3, "y".repeat(1 << 20), 16),
        ] {
            let marks: String = (0..comments)
                .map(|i| format!(r#"<w:commentRangeStart w:id="{i}"/>"#))
                .collect();
            let body = format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>").repeat(paragraphs);
            let b = testdoc::doc_only(&(marks + &body));
            let st = docx_model::open_document(&b).unwrap();
            let before = st.pkg.notes().len();
            let got = document_comment_anchors(&st);
            assert_eq!(got.values().map(Vec::len).sum::<usize>(), want);
            let more = usize::from(comments * paragraphs > want);
            assert_eq!(st.pkg.notes().len() - before, more);
        }
    }

    /// Independent ranges beginning or ending outside paragraphs, at body
    /// and table-cell boundaries.
    #[test]
    fn boundary_anchors() {
        let b = testdoc::doc_only(
            r#"<w:commentRangeStart w:id="1"/><w:p><w:r><w:t>A</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:commentRangeStart w:id="2"/><w:r><w:t>B</w:t></w:r></w:p><w:commentRangeEnd w:id="1"/></w:tc></w:tr></w:tbl><w:p><w:r><w:t>C</w:t></w:r></w:p><w:commentRangeEnd w:id="2"/><w:p><w:r><w:t>D</w:t></w:r></w:p>"#,
        );
        let got = document_comment_anchors(&docx_model::open_document(&b).unwrap());
        for (id, want) in [("1", "AB"), ("2", "BC")] {
            let text: String = got[id]
                .iter()
                .filter_map(|r| r["select"].as_str())
                .collect();
            assert_eq!((text.as_str(), got[id].len()), (want, 2));
        }
    }
}
