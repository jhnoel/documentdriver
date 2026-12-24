use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// CommentAdd is comment.add (docxdriver's comment_add).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentAdd {
    #[tag(
        json = "at",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: ParagraphAddress,
    #[tag(
        json = "select",
        default_ = "null",
        doc = "The exact text, as read shows it. Left out: the whole paragraph."
    )]
    pub select: Option<String>,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of select, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "text",
        chars = "xml",
        doc = "The comment, plain text; \\n starts a new paragraph."
    )]
    pub text: String,
}

impl Spec for CommentAdd {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opCommentAdd is comment.add's entry in the operation table.
pub(crate) fn op_comment_add() -> OpDef {
    OpDef {
        name: "comment.add".into(),
        new: Some(Rc::new(|| Box::new(CommentAdd::default()))),
        rules: comment_add_rules(),
        track: Track::Untracked,
        direct: Direct::Same,
        ..Default::default()
    }
}

/// initials are a comment author's initials (comments.rs
/// initials_from_author): the first ASCII letter of each of the first four
/// words that have one, upper-cased.
pub(crate) fn initials(author: &str) -> String {
    gostd::strings::fields_func(author, gostd::unicode::is_space)
        .into_iter()
        .filter_map(|word| word.chars().find(char::is_ascii_alphabetic))
        .take(4)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

impl Env {
    /// commentParts returns the comment parts after checking, before any
    /// change, that the operation can write them: every existing one parses,
    /// and a missing one can be registered (unreadable_target otherwise).
    pub(crate) fn comment_parts(&self) -> std::result::Result<(), gostd::Error> {
        let ws = self.work();
        let cp = ws.comment_parts()?;
        let mut missing = false;
        for name in [&cp.comments, &cp.extended, &cp.ids, &cp.extensible] {
            if name.is_empty() {
                missing = true;
                continue;
            }
            let fault = match ws.tree(name) {
                Ok(doc) if doc.root().is_some() => continue,
                Ok(_) => root_fault(name, None, "root element"),
                Err(err) => root_fault(name, Some(&err), "root element"),
            };
            return Err(unreadable(
                "",
                "no comment can be added: the document's comments cannot be read",
                &fault,
            ));
        }
        if missing {
            ws.package().registers_types().map_err(|err| {
                unreadable(
                    "",
                    "a comments part must be added, but the package's content types cannot register it",
                    fault_text(&err),
                )
            })?;
        }
        Ok(())
    }
}

impl CommentAdd {
    /// anchor returns the span the comment covers (typed.rs comment_add_typed):
    /// one match of select in the paragraph's final view (with occurrence),
    /// or the whole paragraph, deleted text included, when there is none.
    pub(crate) fn anchor(
        &self,
        p: Node,
        id: &str,
    ) -> std::result::Result<docx_span::Span, gostd::Error> {
        let para = docx_span::read(p);
        let Some(sel) = &self.select else {
            return Ok(docx_span::Span {
                para: p,
                start: 0,
                end: para.len(),
            });
        };
        let matches = para.find(docx_model::View::Current, sel);
        let current = gostd::fmt::q(&para.text(docx_model::View::Current));
        let n = matches.len();
        if n == 0 {
            let clause = hidden_clause(&para, sel, true);
            return Err(reject(
                "not_found",
                "select",
                format!(
                    "blocked in paragraph {id}: select matched nothing (current visible text: {current}){clause}"
                ),
            ));
        }
        if let Some(Whole(occurrence)) = self.occurrence {
            // The rules require an occurrence of at least 1.
            return match matches.get(usize::try_from(occurrence).unwrap_or(0).wrapping_sub(1)) {
                Some(m) => Ok(m.span),
                None => Err(reject(
                    "not_found",
                    "occurrence",
                    format!(
                        "blocked in paragraph {id}: occurrence {occurrence} is out of range: select matched {n} times in this paragraph"
                    ),
                )),
            };
        }
        if n > 1 {
            let err = reject(
                "ambiguous",
                "select",
                format!(
                    "blocked in paragraph {id}: select matched {n} times in this paragraph — pass occurrence (1-based) or extend select with more context (current visible text: {current})"
                ),
            );
            return Err(with_matches(err, n as i64));
        }
        Ok(matches[0].span)
    }

    /// Run anchors a new comment (typed.rs comment_add_typed, comments.rs
    /// anchor_comment_at): w:commentRangeStart before the span's first
    /// element, w:commentRangeEnd after its last, and the reference run
    /// after the range end, outside any wrapper the end sits in; the
    /// comment's records go to all four comment parts (docx edit's
    /// AddCommentRecords), with ids from the workspace's allocator. The span
    /// comes from the span engine (span.Isolate); a selection that crosses a
    /// comment, field, drawing, note or content control is refused. Comments
    /// are not tracked, so both change modes write the same. When the span
    /// splits runs of a paragraph the plan has not changed, the split is
    /// recorded, so that deleting the comment again restores the input's
    /// runs (comment_unsplit.go).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let ws = env.work();
        let (main, _) = env.main()?;
        let (p, id) = env.body_paragraph(&self.at, "comment.add")?;
        let s = self.anchor(p, &id)?;
        if self.select.is_some() {
            ruby_guard(&docx_span::read(p), &id, s, "select")?;
        }
        env.comment_parts()?;
        let h = ws.core().range(&main, &format!("paragraph {id}"), p, p)?;
        let pristine = env.input_unchanged(&main, p)?;
        // Isolation refusals come before any change. A blocker is found on
        // the isolated span; the refusal then fails the plan, so the run
        // splits it made are never saved.
        let iso = docx_span::isolate(&h, s, Some(&*env.revision_ids(&main))).map_err(|err| {
            if err.is(&docx_span::err_range()) {
                return err;
            }
            refuse_at(
                "operation_failed",
                &anchor_field(self.select.as_ref()),
                format!("blocked in paragraph {id}: the anchor cannot be isolated"),
                isolation_fault(&err),
            )
        })?;
        if self.select.is_some()
            && let Some((label, _)) = iso.blocker()
        {
            return Err(reject(
                "operation_failed",
                "select",
                format!(
                    "blocked in paragraph {id}: {}",
                    crossing(label, "commenting on this content")
                ),
            ));
        }
        let cid = ws.comment_id()?;
        if pristine && p.modified() {
            let split = gostd::unicode::utf8::lossy(&p.bytes());
            ws.note_comment_split(&cid, docx_edit::CommentSplit { para: p, split });
        }
        place_anchor(&h, p, &iso.units, &cid)?;
        let para_id = ws.comment_para_id()?;
        let durable = ws.durable_id(&para_id, &env.author, &self.text)?;
        ws.add_comment_records(&docx_edit::NewComment {
            id: cid,
            para_id,
            parent_para_id: String::new(),
            author: env.author.clone(),
            initials: initials(&env.author),
            date: env.now.utc().format(docx_revise::DATE_LAYOUT),
            text: self.text.clone(),
            durable_id: durable,
        })
        .map_err(|err| {
            if err.is(&opc::err_content_types()) {
                return unreadable(
                    "",
                    "a comments part must be added, but the package's content types cannot register it",
                    fault_text(&err),
                );
            }
            err
        })
    }
}

/// placeAnchor puts comment cid's range markers at the edges of units
/// (an isolated span of paragraph p; none for an empty paragraph, whose
/// markers go at its end), beside the first and last unit wherever they
/// stand, inside hyperlinks and revision wrappers too (a span at the edges
/// of a complex field's result: outside the field, rangeEdges), and its reference
/// run after the range end at the paragraph's level: a reference inside a
/// hyperlink or a revision wrapper would be linked or revised with it.
pub(crate) fn place_anchor(
    h: &ooxml_edit::Handle,
    p: Node,
    units: &[Node],
    cid: &str,
) -> std::result::Result<(), gostd::Error> {
    let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
    let frag = |at: Node, s: &str| -> std::result::Result<Node, gostd::Error> {
        match h.workspace().parse(at, s.as_bytes(), &ns)?[..] {
            [n] => Ok(n),
            _ => Err(gostd::errors::new(
                "comment.add: a marker did not parse as one element",
            )),
        }
    };
    // place puts the marker s beside n (before it, or after it), or at
    // the end of p when n is None.
    let place =
        |s: &str, n: Option<Node>, after: bool| -> std::result::Result<Node, gostd::Error> {
            let (parent, at) = match n {
                Some(n) => (
                    n.parent().unwrap_or(p),
                    if after {
                        docx_model::next_element(n)
                    } else {
                        Some(n)
                    },
                ),
                None => (p, None),
            };
            let m = frag(parent, s)?;
            h.place_at(parent, m, at)?;
            Ok(m)
        };
    let id = format!(r#"w:id="{cid}""#);
    let edges = match units {
        [first, .., last] => Some(range_edges(p, *first, *last)),
        [only] => Some(range_edges(p, *only, *only)),
        [] => None,
    };
    place(
        &format!("<w:commentRangeStart {id}/>"),
        edges.map(|e| e.0),
        false,
    )?;
    let end = place(
        &format!("<w:commentRangeEnd {id}/>"),
        edges.map(|e| e.1),
        true,
    )?;
    // The reference run goes after the range end's paragraph child.
    let mut top = end;
    while let Some(parent) = top.parent().filter(|&parent| parent != p) {
        top = parent;
    }
    let reference = frag(
        p,
        &format!(
            r#"<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference {id}/></w:r>"#
        ),
    )?;
    h.place_at(p, reference, docx_model::next_element(top))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks comments.rs initials_from_author: the first ASCII letter of
    /// each word, upper-cased, at most four.
    #[test]
    fn test_initials() {
        for (author, want) in [
            ("Ann Lee", "AL"),
            ("  ann   b. lee ", "ABL"),
            ("Émile Zola", "MZ"),
            ("1st 2nd", "SN"),
            ("a b c d e", "ABCD"),
            ("", ""),
            ("李 雷", ""),
        ] {
            assert_eq!(initials(author), want, "{author}");
        }
    }
}
