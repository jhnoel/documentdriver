use crate::*;
use docx_html::AtomKind;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

impl Env {
    /// keepStory gives the story root of part (held by h) paras as its
    /// content paragraph by paragraph, as paragraph.replace replaces one
    /// (rulings R2, R4, B10): the story's i-th paragraph takes the html's
    /// i-th, so each stays with its paragraph mark, ids and every property
    /// read does not show; content read shows unchanged keeps its runs
    /// (reuseContent), the rest is written from the runs it replaces, and the
    /// block element's style and CSS set what read shows
    /// (replaceParagraphProperties); a list item's membership is set as the
    /// story's list builder gives it (keepMembership). Track mode records
    /// only what differs. link names the part's hyperlink relationships for
    /// new links (nil: the part's link writer, env.storyLink). shown are
    /// the addresses read shows for the story's equations and placeholders
    /// (readStory).
    ///
    /// A table of the story is kept whole (ruling B40): the html sent it
    /// back as read shows it (splitStoryTables, which counted tbl.gaps, the
    /// html paragraphs before each table), and the story has as many
    /// paragraphs before each table as the html, else the op is refused at
    /// html (storyTables.changed).
    ///
    /// It reports false, having changed nothing, when the story is not one
    /// it can pair this way: other content than paragraphs, tables and range
    /// markers (storyParagraphs), another number of paragraphs than the html
    /// has, a paragraph paragraph.replace refuses (another author's
    /// revision, a comment, a split field), an equation or placeholder sent
    /// back in another paragraph or out of order, with other LaTeX or text,
    /// nested paragraphs, a note, or paragraph CSS that does not parse. The
    /// caller then rebuilds the story; a story holding a table, which a
    /// rebuild would lose, is refused instead (storyTables.unpaired).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn keep_story(
        self: &Rc<Self>,
        h: &Rc<ooxml_edit::Handle>,
        part: &str,
        root: impl Into<Option<Node>>,
        paras: &[docx_build::Para],
        lists: &mut docx_build::Lists,
        link: Option<docx_build::LinkFn>,
        shown: &std::collections::BTreeMap<String, String>,
        tbl: Option<&StoryTables>,
    ) -> std::result::Result<bool, gostd::Error> {
        let Some(root) = root.into() else {
            return Ok(false);
        };
        let no_tables = StoryTables::default();
        let tbl = tbl.unwrap_or(&no_tables);
        let (ps, before, ok) = story_paragraphs(root);
        let tables = !before.is_empty() || !tbl.gaps.is_empty();
        // unpaired is the outcome of a story that cannot be paired: rebuilt
        // by the caller, or refused when it holds a table.
        let unpaired = || {
            if tables {
                Err(tbl.unpaired())
            } else {
                Ok(false)
            }
        };
        if tables && (before != tbl.gaps || ps.len() != paras.len()) {
            return Err(tbl.changed());
        }
        if !ok || ps.is_empty() || ps.len() != paras.len() {
            return unpaired();
        }
        let Some((mut pieces, owner, phs)) = story_pieces(root, &ps, shown) else {
            return unpaired();
        };
        let mut sent: Vec<Vec<String>> = Vec::with_capacity(ps.len());
        for (&p, para) in ps.iter().zip(paras) {
            if replace_blocker(p, &self.author).is_some() {
                return unpaired();
            }
            let a = &para.attrs;
            if (a.css.ok || a.indent_chars.ok)
                && docx_html::paragraph_properties_with(
                    &a.css.v,
                    a.indent_chars.v,
                    Some(&|n| docx_model::side(p, n).to_string()),
                )
                .is_err()
            {
                return unpaired();
            }
            let mut refs = Vec::new();
            for at in &para.atoms {
                if at.kind == AtomKind::AtomNote {
                    return unpaired();
                }
                if !is_kept(at) {
                    continue;
                }
                let ref_ = at
                    .atom_object
                    .as_ref()
                    .map(|o| o.ref_.clone())
                    .unwrap_or_default();
                let ph = phs.get(&ref_).cloned().unwrap_or_default();
                if owner.get(&ref_) != Some(&p)
                    || !pieces.get(&ref_).is_some_and(|k| same_kept(at, k, &ph))
                {
                    return unpaired();
                }
                refs.push(ref_);
            }
            if !in_document_order(p, &refs, &pieces) {
                return unpaired();
            }
            sent.push(refs);
        }

        let track = self.mode.0 == MODE_TRACK;
        // The styles and the part's relationships are read once for the
        // story, not once per paragraph.
        let reads = self.part_reads(part);
        // A new equation takes the formatting of the story's first.
        let eq_template = ps
            .iter()
            .find_map(|p| docx_model::current_equations(*p).first().copied())
            .map(docx_math::run_properties)
            .unwrap_or_default();
        let mut in_lists = None;
        let mut listed = |p: Node| {
            let lists = in_lists.get_or_insert_with(|| {
                docx_model::load_numbering(&self.read_model())
                    .list_info(root, docx_model::View::Current)
            });
            lists.contains_key(&p)
        };
        for (i, ((&p, para), sent)) in ps.iter().zip(paras).zip(&sent).enumerate() {
            let mut ru = reuse_content(&reads, p, &para.atoms, &pieces, true, track);
            if ru.no_direction {
                return Err(refuse_direction("html", &format!("{} of the story", i + 1)));
            }
            if !ru.cuts.is_empty() {
                cut_runs(h, p, &ru.cuts)?;
                ru = reuse_content(&reads, p, &para.atoms, &pieces, true, track);
            }
            if !ru.same {
                let t = ReplaceTarget {
                    part: part.into(),
                    p: Some(p),
                    h: Some(h.clone()),
                    link: link.clone(),
                    reads: Some(reads.clone()),
                    note: Some(refuse_note(
                        "a note can be written only in a paragraph of the document's body",
                    )),
                    ..Default::default()
                };
                ReplaceParagraph::default().replace_whole(
                    self,
                    h,
                    &t,
                    &ru.atoms,
                    sent,
                    &mut pieces,
                    true,
                    &eq_template,
                    &ru,
                )?;
            }
            replace_paragraph_properties(
                self,
                h,
                p,
                &para.attrs,
                &docx_build::style_of(&para.attrs),
                &reads.styles(),
            )?;
            self.keep_membership(h, p, &para.attrs, lists, &mut listed)?;
        }
        Ok(true)
    }
}

/// storyParagraphs lists the paragraphs of story root as read shows them,
/// in order: its own, and those of the block content controls read shows
/// without them (a page number gallery's w:sdt, nested ones too). before
/// gives, for each table among them (a w:tbl, which read shows as one
/// block and header.set keeps whole), the number of paragraphs before
/// it. False when the story holds anything else than these and range
/// markers; before then counts the tables met until then.
pub(crate) fn story_paragraphs(root: Node) -> (Vec<Node>, Vec<i64>, bool) {
    let (mut ps, mut before) = (Vec::new(), Vec::new());
    if !walk_story(root, 0, &mut ps, &mut before) {
        return (Vec::new(), before, false);
    }
    (ps, before, true)
}

/// walk_story adds container c's paragraphs and tables to ps and before;
/// false as story_paragraphs says.
fn walk_story(c: Node, depth: i64, ps: &mut Vec<Node>, before: &mut Vec<i64>) -> bool {
    if depth > ooxml_tree::MAX_DEPTH {
        return false;
    }
    for ch in c.elements_seq() {
        if docx_model::is_w(ch, "p") {
            ps.push(ch);
        } else if docx_model::is_w(ch, "tbl") {
            before.push(ps.len() as i64);
        } else if docx_model::classify(ch) == docx_model::LeafKind::KindMarker {
        } else if docx_model::is_w(ch, "sdt") {
            if !docx_model::child_w(ch, "sdtContent")
                .is_some_and(|content| walk_story(content, depth + 1, ps, before))
            {
                return false;
            }
        } else {
            return false;
        }
    }
    true
}

/// StoryPieces are a story's pieces, equations and placeholders by address.
pub(crate) type StoryPieces = (
    std::collections::BTreeMap<String, Kept>,
    std::collections::BTreeMap<String, Node>,
    std::collections::BTreeMap<String, docx_model::Placeholder>,
);

/// storyPieces are the equations and placeholders of story root by the
/// address read gives them (storyContentRefs), each with the paragraph of
/// ps (the story's, storyParagraphs) that holds it (owner). False when
/// a piece read shows is in a nested paragraph (a text box's), or a
/// paragraph of ps holds a field that is not one placeholder: a
/// paragraph's pieces are then not its own. phs are the placeholders by
/// address. shown are the addresses read shows (storyContentRefs): a
/// piece read does not show (in a text box's paragraph) is no piece of
/// its own but part of the drawing that holds it, so a field split there
/// blocks nothing.
pub(crate) fn story_pieces(
    root: Node,
    ps: &[Node],
    shown: &std::collections::BTreeMap<String, String>,
) -> Option<StoryPieces> {
    let (eqs, phs, _) = story_content_refs(root, shown);
    if ps
        .iter()
        .any(|p| !docx_model::placeholders(*p).1.is_empty())
    {
        return None;
    }
    let own: HashSet<Node> = ps.iter().copied().collect();
    let (mut pieces, mut owner) = (BTreeMap::new(), BTreeMap::new());
    let equations = eqs.into_iter().map(|(ref_, e)| Kept {
        ref_,
        nodes: vec![e],
        in_run: false,
    });
    let placeholders = phs.iter().map(|(ref_, ph)| Kept {
        ref_: ref_.clone(),
        nodes: ph.nodes.clone(),
        in_run: ph.in_run,
    });
    for k in equations.chain(placeholders) {
        let first = *k.nodes.first()?;
        if in_table(first) {
            continue; // kept with its table, which is kept whole
        }
        let p = enclosing_paragraph(first).filter(|p| own.contains(p))?;
        owner.insert(k.ref_.clone(), p);
        pieces.insert(k.ref_.clone(), k);
    }
    Some((pieces, owner, phs))
}

/// enclosingParagraph is the nearest w:p holding n, nil for none.
pub(crate) fn enclosing_paragraph(n: Node) -> Option<Node> {
    std::iter::successors(n.parent(), |c| c.parent()).find(|c| docx_model::is_w(*c, "p"))
}

/// sameKept reports whether atom a sends piece k (placeholder ph when it
/// is one) back as the document has it: an equation with its LaTeX, a
/// placeholder with its text unless its kind's text is not editable
/// anyway, as paragraph.replace requires.
pub(crate) fn same_kept(a: &docx_html::Atom, k: &Kept, ph: &docx_model::Placeholder) -> bool {
    match a.kind {
        AtomKind::AtomEquation => {
            let (latex, ..) = docx_math::omml_to_la_te_x(k.nodes[0]);
            docx_build::same_la_te_x(
                &latex,
                &a.text,
                a.atom_object.as_ref().is_some_and(|o| o.display),
            )
        }
        AtomKind::AtomOpaque => {
            a.text == docx_model::placeholder_text(ph) || docx_build::textless(&ph.kind)
        }
        _ => false,
    }
}

impl Env {
    /// keepMembership gives story paragraph p the list membership of
    /// its html (a): a list item joins as the story's list builder says (no
    /// change when p already has it, nothing direct when its style gives it);
    /// a paragraph read shows in a list whose html is not a list item leaves
    /// it, its direct w:numPr removed (listed: whether read shows p in a
    /// list). Track mode records the change in a
    /// w:pPrChange. A paragraph that only its style puts in a list stays
    /// there: html cannot take it out without a w:numId 0, which read never
    /// shows.
    pub(crate) fn keep_membership(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        p: Node,
        a: &docx_html::ParaAttrs,
        lists: &mut docx_build::Lists,
        listed: &mut dyn FnMut(Node) -> bool,
    ) -> std::result::Result<(), gostd::Error> {
        let ppr = docx_model::child_w(p, "pPr");
        if !a.list.ok {
            let Some(ppr) = ppr else {
                return Ok(());
            };
            let Some(np) = docx_model::child_w(ppr, "numPr") else {
                return Ok(());
            };
            if listed(p) {
                self.reviser().property(h, ppr, &mut || h.remove_node(np))?;
            }
            return Ok(());
        }
        let made = ppr.is_none();
        let ppr = match ppr {
            Some(ppr) => ppr,
            None => h.ensure_in(p, &docx_edit::w("pPr"))?,
        };
        self.reviser()
            .property(h, ppr, &mut || lists.apply(h, p, a))
            .map_err(|err| build_rejection(&err, "html"))?;
        if made && !ppr.has_elements() {
            return h.remove_node(ppr);
        }
        Ok(())
    }
}

/// storyTables is what header.set and footer.set keep of a story's
/// tables (ruling B40; splitStoryTables).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StoryTables {
    /// op is the operation's name ("header.set", "footer.set"), for its
    /// refusals.
    pub(crate) op: String,
    /// gaps are, for each table read shows of the story, in order, the
    /// number of paragraphs the html has before it; nil when read shows
    /// no table.
    pub(crate) gaps: Vec<i64>,
}

impl StoryTables {
    /// name is the operation t serves, "header.set" for a nil t.
    pub(crate) fn name(&self) -> &str {
        if self.op.is_empty() {
            "header.set"
        } else {
            &self.op
        }
    }

    /// changed is the refusal of html that changes, adds, moves or leaves
    /// out a table of the story, or has other paragraphs before one than
    /// the story has.
    pub(crate) fn changed(&self) -> gostd::Error {
        reject(
            "operation_failed",
            "html",
            format!(
                "{} does not change a table: send the table back as read shows it, with the same paragraphs before it",
                self.name()
            ),
        )
    }

    /// unpaired is the refusal of html for a story holding a table whose
    /// paragraphs cannot be edited one by one (keepStory): rebuilding the
    /// story would lose the table.
    pub(crate) fn unpaired(&self) -> gostd::Error {
        reject(
            "operation_failed",
            "html",
            format!(
                "{} keeps a story's table only while it edits each paragraph around it on its own, which this story does not allow (another author's revision, a comment, a field split across paragraphs, a note, or an equation or placeholder moved)",
                self.name()
            ),
        )
    }
}

/// inTable reports whether n is inside a table (a w:tbl ancestor).
pub(crate) fn in_table(n: Node) -> bool {
    std::iter::successors(n.parent(), |c| c.parent()).any(|c| docx_model::is_w(c, "tbl"))
}

/// keptTableRefs are the addresses of order (a story's equations eqs and
/// placeholders phs by the address read shows, storyContentRefs) that
/// are inside a table, in order: a table sent back as read shows it
/// sends them back with it.
pub(crate) fn kept_table_refs(
    eqs: &std::collections::BTreeMap<String, Node>,
    phs: &std::collections::BTreeMap<String, docx_model::Placeholder>,
    order: &[String],
) -> Vec<String> {
    let node = |ref_: &String| {
        eqs.get(ref_)
            .or_else(|| phs.get(ref_)?.nodes.first())
            .copied()
    };
    order
        .iter()
        .filter(|ref_| node(ref_).is_some_and(in_table))
        .cloned()
        .collect()
}

/// splitStoryTables parses html src of header.set or footer.set (op)
/// into the story's paragraphs. readHTML is read's markup of the
/// existing story (view.ReadStory; "" for none). When it shows no table,
/// src holding one is refused as a table added (storyTables.changed),
/// else parsed whole, as any story html. Otherwise each table read
/// shows must be in src as read renders it, byte for byte, in the same
/// order, and src may hold no other table: the tables are cut out, the
/// html between them parsed as paragraphs, and gaps counts the
/// paragraphs before each table, for keepStory to pair the story block
/// by block. As read renders it is with or without its addresses and its
/// layout (read_forms). A table changed, added or left out is refused
/// (storyTables.changed).
pub(crate) fn split_story_tables(
    op: &str,
    read_html: &str,
    src: &str,
) -> std::result::Result<(Vec<docx_build::Para>, StoryTables), gostd::Error> {
    let mut t = StoryTables {
        op: op.into(),
        gaps: Vec::new(),
    };
    let tables = read_tables(read_html);
    if tables.is_empty() {
        if has_table(src) {
            return Err(t.changed());
        }
        return Ok((story_paras(src)?, t));
    }
    let mut paras = Vec::new();
    let mut rest = src;
    for table in &tables {
        let forms = read_forms(table);
        let found = forms.iter().find_map(|form| rest.split_once(form.as_str()));
        let Some((before, after)) = found else {
            return Err(t.changed());
        };
        if has_table(before) {
            return Err(t.changed());
        }
        paras.extend(story_paras(before)?);
        t.gaps.push(paras.len() as i64);
        rest = after;
    }
    if has_table(rest) {
        return Err(t.changed());
    }
    paras.extend(story_paras(rest)?);
    Ok((paras, t))
}

/// read_forms is html, read's markup with all it can show, as each read
/// shows it: with or without addresses (--ids) and layout (--layout).
pub(crate) fn read_forms(html: &str) -> Vec<String> {
    let mut forms = vec![html.to_string(), docx_view::without_ids(html)];
    for i in 0..forms.len() {
        forms.extend(docx_view::without_layout(&forms[i]));
    }
    forms
}

/// storyParas parses story html src (no table) into paragraphs, as
/// header.set and footer.set take them, refused at html.
pub(crate) fn story_paras(src: &str) -> std::result::Result<Vec<docx_build::Para>, gostd::Error> {
    let items = docx_html::parse_fragment(src, Some(&docx_math::la_te_x_to_omml))
        .map_err(|err| parse_rejection(&err, "html"))?;
    docx_build::paragraphs(&items).map_err(|err| build_rejection(&err, "html"))
}

/// tableOpen and tableClose are the tags of a table in html.
pub(crate) const TABLE_OPEN: &str = "<table";

pub(crate) const TABLE_CLOSE: &str = "</table>";

/// isTableOpen reports whether s, at a "<table", starts a table tag
/// (not "<tablex").
pub(crate) fn is_table_open(s: &str) -> bool {
    matches!(
        s.as_bytes().get(TABLE_OPEN.len()),
        None | Some(b' ' | b'>' | b'/' | b'\t' | b'\n' | b'\r' | b'\x0c')
    )
}

/// hasTable reports whether html s holds a table start tag, in any case.
pub(crate) fn has_table(s: &str) -> bool {
    let low = ascii::lower(s);
    low.match_indices(TABLE_OPEN)
        .any(|(i, _)| is_table_open(&low[i..]))
}

/// readTables are the outermost tables of read's markup s, each as read
/// wrote it, from its start tag to its end tag, in order. read escapes
/// "<" in text and attribute values, so every "<table" and "</table>"
/// in its markup is a tag, and its tables nest properly.
pub(crate) fn read_tables(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (i, _) in s.match_indices('<') {
        let tag = &s[i..];
        if tag.starts_with(TABLE_CLOSE) {
            if depth > 0 {
                depth -= 1;
                if depth == 0 {
                    out.push(s[start..i + TABLE_CLOSE.len()].to_string());
                }
            }
        } else if tag.starts_with(TABLE_OPEN) && is_table_open(tag) {
            if depth == 0 {
                start = i;
            }
            depth += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The outermost tables of read's markup, a nested table inside its
    /// outer one, and no "<tablex" or "<tbody>".
    #[test]
    fn test_read_tables() {
        let outer = r#"<table><tbody><tr><td><table style="x"><tr><td><p>in</p></td></tr></table></td></tr></tbody></table>"#;
        let second = "<table\nstyle=\"y\"><tr><td><p>b</p></td></tr></table>";
        let s = format!("<p>a</p>{outer}<p>b</p><tablex></tablex>{second}<p>c</p>");
        assert_eq!(read_tables(&s), [outer, second]);
        assert!(read_tables("<p>no table</p>").is_empty());
    }

    /// Read's tables sent back byte for byte are cut out and the
    /// paragraphs before each counted; a table changed, left out or added
    /// is refused at html with the op's name (ruling B40).
    #[test]
    fn test_split_story_tables() {
        let refused = |op: &str, read: &str, src: &str| {
            let r = split_story_tables(op, read, src)
                .err()
                .and_then(|err| rejection(&err))
                .expect(src);
            let want = format!(
                "{op} does not change a table: send the table back as read shows it, with the same paragraphs before it"
            );
            assert_eq!(
                (r.code.as_str(), r.field.as_str(), r.msg),
                ("operation_failed", "html", want),
                "{src}"
            );
        };
        let table =
            r#"<table style="width:100%;"><tbody><tr><td><p>cell</p></td></tr></tbody></table>"#;
        let read = format!("<p>a</p>\n{table}\n<p>b</p>\n<p>c</p>");
        let (paras, tables) = split_story_tables("footer.set", &read, &read).unwrap();
        assert_eq!((paras.len(), tables.gaps), (3, vec![1]));
        refused(
            "footer.set",
            &read,
            r#"<p>a</p><table style="width:50%;"><tbody><tr><td><p>cell</p></td></tr></tbody></table>"#,
        );
        refused("footer.set", &read, "<p>a</p><p>b</p>");
        refused("footer.set", &read, &format!("{read}{table}"));
        refused(
            "footer.set",
            &read,
            &format!("{read}<TABLE><tr><td><p>x</p></td></tr></TABLE>"),
        );
        let (paras, tables) =
            split_story_tables("header.set", "<p>a</p>", "<p>x</p><p>y</p>").unwrap();
        assert_eq!((paras.len(), tables.gaps.len()), (2, 0));
        // A table in html for a story read shows no table in (or no
        // story) is a table added, refused with the same message.
        for read in ["<p>a</p>", ""] {
            refused("header.set", read, &format!("<p>x</p>{table}"));
        }
    }
}
