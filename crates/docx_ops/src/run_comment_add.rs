use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// CommentAdd is comment.add (docxdriver's comment_add).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentAdd {
    #[tag(
        json = "at",
        default_ = "null",
        doc = "The paragraph: its id as find shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name. Left out: the one place in the document where select is; needed without select."
    )]
    pub at: Option<ParagraphAddress>,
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
        json = "to",
        default_ = "null",
        doc = "The paragraph the comment ends in, a later one than at, for a comment across paragraphs. Left out: the comment stays in the paragraph at names."
    )]
    pub to: Option<ParagraphAddress>,
    #[tag(
        json = "to_select",
        default_ = "null",
        doc = "The text in to the comment ends with, as read shows it. Left out: to the end of that paragraph."
    )]
    pub to_select: Option<String>,
    #[tag(
        json = "to_occurrence",
        default_ = "null",
        doc = "Which match of to_select, counting from 1; needed when to_select is there more than once."
    )]
    pub to_occurrence: Option<Whole>,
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

/// End is the paragraph a comment begins or ends in and the text it covers
/// there, with the plan fields that name them.
struct End<'a> {
    p: Node,
    id: String,
    select: Option<&'a String>,
    occurrence: Option<Whole>,
    /// The names of the fields at, select and occurrence stand in.
    fields: [&'static str; 3],
}

impl End<'_> {
    /// anchor returns the span the comment covers (typed.rs comment_add_typed):
    /// one match of select in the paragraph's final view (with occurrence),
    /// or the whole paragraph, deleted text included, when there is none.
    fn anchor(&self) -> std::result::Result<docx_span::Span, gostd::Error> {
        let (p, id, [_, select, occurrence_]) = (self.p, &self.id, self.fields);
        let para = docx_span::read(p);
        let Some(sel) = self.select else {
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
                select,
                format!(
                    "blocked in paragraph {id}: {select} matched nothing (current visible text: {current}){clause}"
                ),
            ));
        }
        if let Some(Whole(occurrence)) = self.occurrence {
            // The rules require an occurrence of at least 1.
            return match matches.get(usize::try_from(occurrence).unwrap_or(0).wrapping_sub(1)) {
                Some(m) => Ok(m.span),
                None => Err(reject(
                    "not_found",
                    occurrence_,
                    format!(
                        "blocked in paragraph {id}: occurrence {occurrence} is out of range: {select} matched {n} times in this paragraph"
                    ),
                )),
            };
        }
        if n > 1 {
            let err = reject(
                "ambiguous",
                select,
                format!(
                    "blocked in paragraph {id}: {select} matched {n} times in this paragraph — pass {occurrence_} (1-based) or extend {select} with more context (current visible text: {current})"
                ),
            );
            return Err(with_matches(err, n as i64));
        }
        Ok(matches[0].span)
    }

    /// span is the anchor, refused when it takes part of a ruby.
    fn span(&self) -> std::result::Result<docx_span::Span, gostd::Error> {
        let s = self.anchor()?;
        if self.select.is_some() {
            ruby_guard(&docx_span::read(self.p), &self.id, s, self.fields[1])?;
        }
        Ok(s)
    }

    /// isolate splits the paragraph's runs at the edges of span s and
    /// returns its elements, with the paragraph as the split left it when
    /// the plan had not changed it before. A selection that crosses a
    /// comment, field, drawing, note or content control is refused.
    fn isolate(
        &self,
        env: &Env,
        main: &str,
        s: docx_span::Span,
    ) -> std::result::Result<(Vec<Node>, Option<docx_edit::CommentSplit>), gostd::Error> {
        let (p, id, [at, select, _]) = (self.p, &self.id, self.fields);
        let h = env
            .work()
            .core()
            .range(main, &format!("paragraph {id}"), p, p)?;
        let pristine = env.input_unchanged(main, p)?;
        // Isolation refusals come before any change. A blocker is found on
        // the isolated span; the refusal then fails the plan, so the run
        // splits it made are never saved.
        let iso = docx_span::isolate(&h, s, Some(&*env.revision_ids(main))).map_err(|err| {
            if err.is(&docx_span::err_range()) {
                return err;
            }
            refuse_at(
                "operation_failed",
                if self.select.is_some() { select } else { at },
                format!("blocked in paragraph {id}: the anchor cannot be isolated"),
                isolation_fault(&err),
            )
        })?;
        if self.select.is_some()
            && let Some((label, _)) = iso.blocker()
        {
            return Err(reject(
                "operation_failed",
                select,
                format!(
                    "blocked in paragraph {id}: {}",
                    crossing(label, "commenting on this content")
                ),
            ));
        }
        let split = (pristine && p.modified()).then(|| docx_edit::CommentSplit {
            para: p,
            split: gostd::unicode::utf8::lossy(&p.bytes()),
        });
        Ok((iso.units, split))
    }
}

/// text_box returns the innermost text box paragraph p is in.
fn text_box(p: Node) -> Option<Node> {
    std::iter::successors(p.parent(), |n| n.parent()).find(|&n| docx_model::is_w(n, "txbxContent"))
}

/// precedes reports whether a is before b in their document, neither
/// holding the other. It walks forward from both at once, so it costs no
/// more than the distance between them.
fn precedes(a: Node, b: Node) -> bool {
    let path = |n: Node| -> Vec<Node> {
        let mut path: Vec<_> = std::iter::successors(Some(n), |n| n.parent()).collect();
        path.reverse();
        path
    };
    let (a, b) = (path(a), path(b));
    let Some((&a, &b)) = a.iter().zip(&b).find(|(a, b)| a != b) else {
        return false;
    };
    let (mut after_a, mut after_b) = (Some(a), Some(b));
    while let (Some(x), Some(y)) = (after_a, after_b) {
        if x == b || y == a {
            return x == b;
        }
        after_a = docx_model::next_element(x);
        after_b = docx_model::next_element(y);
    }
    after_b.is_none()
}

impl CommentAdd {
    /// last resolves the paragraph to names, which must come after p, where
    /// the comment begins, and be in the same text box or in none.
    fn last(
        &self,
        env: &Env,
        to: &ParagraphAddress,
        p: Node,
        id: &str,
    ) -> std::result::Result<End<'_>, gostd::Error> {
        let (q, to_id) = env.body_paragraph(to, "comment.add").map_err(|err| {
            amend_rejection(err, |r| {
                if r.field == "at" {
                    r.field = "to".into();
                }
            })
        })?;
        let fault = if q == p {
            "to is the paragraph at names; leave to out, and give the text as select"
        } else if text_box(q) != text_box(p) {
            "a comment cannot begin or end inside a text box and reach out of it"
        } else if !precedes(p, q) {
            "to comes before at; give the paragraph that comes first as at"
        } else {
            return Ok(End {
                p: q,
                id: to_id,
                select: self.to_select.as_ref(),
                occurrence: self.to_occurrence,
                fields: ["to", "to_select", "to_occurrence"],
            });
        };
        Err(reject(
            "operation_failed",
            "to",
            format!("no comment from paragraph {id} to paragraph {to_id}: {fault}"),
        ))
    }

    /// Run anchors a new comment (typed.rs comment_add_typed, comments.rs
    /// anchor_comment_at): w:commentRangeStart before the span's first
    /// element, w:commentRangeEnd after its last, and the reference run
    /// after the range end, outside any wrapper the end sits in; the
    /// comment's records go to all four comment parts (docx edit's
    /// AddCommentRecords), with ids from the workspace's allocator. With to,
    /// the range ends in that later paragraph: only its two ends are
    /// selections, and what lies between them is left as it is. Comments
    /// are not tracked, so both change modes write the same. When the span
    /// splits runs of a paragraph the plan has not changed, the split is
    /// recorded, so that deleting the comment again restores the input's
    /// runs (comment_unsplit.go).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let ws = env.work();
        let (main, _) = env.main()?;
        let (at, occurrence) = env.text_place(
            self.at.as_ref(),
            self.select.as_deref(),
            self.occurrence.as_ref(),
        )?;
        let (p, id) = env.body_paragraph(&at, "comment.add")?;
        let last = match &self.to {
            Some(to) => Some(self.last(env, to, p, &id)?),
            None => None,
        };
        let first = End {
            p,
            id,
            select: self.select.as_ref(),
            occurrence,
            fields: ["at", "select", "occurrence"],
        };
        let span = first.span()?;
        let last = match last {
            Some(last) => Some((last.span()?, last)),
            None => None,
        };
        env.comment_parts()?;
        let (units, split) = first.isolate(env, &main, span)?;
        let (start, mut end) = edges(p, &units);
        let mut splits = vec![split];
        let mut end_in = &first;
        if let Some((span, last)) = &last {
            let (units, split) = last.isolate(env, &main, *span)?;
            end = edges(last.p, &units).1;
            splits.push(split);
            end_in = last;
        }
        let cid = ws.comment_id()?;
        for split in splits.into_iter().flatten() {
            ws.note_comment_split(&cid, split);
        }
        let handle = |e: &End| {
            ws.core()
                .range(&main, &format!("paragraph {}", e.id), e.p, e.p)
        };
        let (first_h, end_h) = (handle(&first)?, handle(end_in)?);
        place_start(&first_h, p, start, &cid)?;
        place_end(&end_h, end_in.p, end, &cid)?;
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

/// edges returns the elements the range markers of a span of paragraph p,
/// isolated as units, go before and after: its first and last unit wherever
/// they stand, inside hyperlinks and revision wrappers too (a span at the
/// edges of a complex field's result: outside the field, range_edges); none
/// for an empty paragraph, whose markers go at its end.
fn edges(p: Node, units: &[Node]) -> (Option<Node>, Option<Node>) {
    match (units.first(), units.last()) {
        (Some(&first), Some(&last)) => {
            let (first, last) = range_edges(p, first, last);
            (Some(first), Some(last))
        }
        _ => (None, None),
    }
}

/// marker is the element s of a comment's anchor, parsed to go into at.
fn marker(h: &ooxml_edit::Handle, at: Node, s: &str) -> std::result::Result<Node, gostd::Error> {
    let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
    match h.workspace().parse(at, s.as_bytes(), &ns)?[..] {
        [n] => Ok(n),
        _ => Err(gostd::errors::new(
            "comment.add: a marker did not parse as one element",
        )),
    }
}

/// place_start puts the start of comment cid's range before n, or at the
/// end of paragraph p when n is None.
fn place_start(
    h: &ooxml_edit::Handle,
    p: Node,
    n: Option<Node>,
    cid: &str,
) -> std::result::Result<(), gostd::Error> {
    let parent = n.and_then(|n| n.parent()).unwrap_or(p);
    let m = marker(
        h,
        parent,
        &format!(r#"<w:commentRangeStart w:id="{cid}"/>"#),
    )?;
    h.place_at(parent, m, n)
}

/// place_end puts the end of comment cid's range after n, or at the end of
/// paragraph p when n is None, and the comment's reference run after it at
/// the paragraph's level: a reference inside a hyperlink or a revision
/// wrapper would be linked or revised with it.
fn place_end(
    h: &ooxml_edit::Handle,
    p: Node,
    n: Option<Node>,
    cid: &str,
) -> std::result::Result<(), gostd::Error> {
    let parent = n.and_then(|n| n.parent()).unwrap_or(p);
    let end = marker(h, parent, &format!(r#"<w:commentRangeEnd w:id="{cid}"/>"#))?;
    h.place_at(parent, end, n.and_then(docx_model::next_element))?;
    // The reference run goes after the range end's paragraph child.
    let mut top = end;
    while let Some(parent) = top.parent().filter(|&parent| parent != p) {
        top = parent;
    }
    let reference = marker(
        h,
        p,
        &format!(
            r#"<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference w:id="{cid}"/></w:r>"#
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
