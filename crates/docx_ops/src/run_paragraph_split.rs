use crate::*;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// SplitParagraph is paragraph.split.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SplitParagraph {
    #[tag(
        json = "at",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: ParagraphAddress,
    #[tag(
        json = "select",
        doc = "Split just before or after this text; omitted, at the start (`before`) or end (`after`) of the paragraph, which leaves an empty paragraph there.",
        default_ = "null"
    )]
    pub select: Option<String>,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of select, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "position",
        doc = "Before or after select, or the paragraph's start or end."
    )]
    pub position: InsertPosition,
    #[tag(
        json = "as",
        default_ = "null",
        doc = "A name for the second paragraph, the one after the new break; later operations write $name for it."
    )]
    pub alias: Option<String>,
}

impl Spec for SplitParagraph {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// op_paragraph_split is paragraph.split's entry in the operation table.
pub(crate) fn op_paragraph_split() -> OpDef {
    OpDef {
        name: "paragraph.split".into(),
        new: Some(Rc::new(|| Box::new(SplitParagraph::default()))),
        rules: split_paragraph_rules(),
        ..Default::default()
    }
}

/// Cut is where a paragraph's content is divided.
enum Cut {
    /// Before all of it.
    Start,
    /// After all of it.
    End,
    /// Before this child of the paragraph.
    Before(Node),
}

impl SplitParagraph {
    /// run splits the paragraph at a point of its final view. The content
    /// after the point, with the paragraph mark, its revisions and the section
    /// break, is the second paragraph; the first gets a copy of the paragraph
    /// properties, a pending change of them included, and a mark of its own,
    /// recorded as the author's inserted mark. No text is rewritten. The first
    /// paragraph keeps the id unless rejecting every insertion would leave
    /// nothing of it and something of the paragraph
    /// (docx_edit::identity_moves decides the same way), so rejecting gives
    /// the paragraph its id back. Splitting in track mode where the author joined two paragraphs
    /// takes that deleted mark back instead.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (part, x, id) = env.break_paragraph(&self.at, "paragraph.split")?;
        if ["moveFrom", "moveTo"].iter().any(|l| marked(x, l)) {
            return Err(reject_pending(
                "at",
                format!("blocked in paragraph {id}: the paragraph is part of a tracked move"),
            ));
        }
        let after = self.position.0 == "after";
        let len = docx_span::read(x)
            .text(docx_model::View::Current)
            .chars()
            .count() as i64;
        let point = match &self.select {
            Some(select) => {
                let (cs, ce, _) = select_one(x, &id, select, self.occurrence.as_ref())?;
                if after { ce } else { cs }
            }
            None if after => len,
            None => 0,
        };
        let (at_start, at_end) = (point == 0, point == len);
        if env.mode.0 == MODE_TRACK
            && let Some(second) = env.unjoin(&part, x, (at_start, at_end), after)?
        {
            env.created.borrow_mut().push(second);
            return Ok(());
        }
        let cut = if at_start && !(at_end && after) {
            Cut::Start
        } else if at_end {
            Cut::End
        } else {
            env.cut_at(&part, x, &id, point, after)?
        };
        let content: Vec<Node> = x
            .elements_seq()
            .filter(|c| !docx_model::is_w(*c, "pPr"))
            .collect();
        let mid = match cut {
            Cut::Start => 0,
            Cut::End => content.len(),
            Cut::Before(first) => content.iter().position(|c| *c == first).unwrap_or(0),
        };
        let mid = beside_field(&content, mid, after);
        let (first, second) = content.split_at(mid);
        if open_fields(first) > 0 {
            return Err(split_refusal(&self.field(), &id, "a field"));
        }
        // A comment's reference goes with the text it comments on.
        let marks = references_of(first, second);
        let first = &[first, &marks].concat();
        let second: Vec<Node> = second
            .iter()
            .copied()
            .filter(|n| !marks.contains(n))
            .collect();
        // The half the paragraph's own element, and so its id, stays with.
        let original = |half: &[Node]| half.iter().any(|&c| docx_edit::holds_original(c));
        let content = |&c: &Node| !named(c, docx_model::BODY_MILESTONES);
        let pending = docx_model::paragraph_mark_ins(x).is_some();
        let first_has_content = first.iter().any(content);
        let stays_first = original(first) || pending && !original(&second) && first_has_content;

        let Some(c) = x.parent().filter(|c| docx_edit::type_(*c).is_some()) else {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "paragraph {id} cannot be split: its container is not a story paragraphs are placed in"
                ),
            ));
        };
        let ws = env.work();
        let label = format!("paragraph.split at {id}");
        let h = ws.core().range(&part, &label, x, x)?;
        // The new paragraph has the attributes of the one it is a part of.
        let mut tag = x.start_tag().into_owned();
        if tag.ends_with(b"/>") {
            tag.truncate(tag.len() - 2);
            tag.push(b'>');
        }
        tag.extend_from_slice(format!("</{}>", x.name()).as_bytes());
        let made = h.workspace().parse(c, &tag, &BTreeMap::new())?;
        let &[n] = made.as_slice() else {
            return Err(gostd::errors::new(
                "ops: a new paragraph did not parse as one element",
            ));
        };
        let next = if stays_first {
            docx_model::next_element(x)
        } else {
            Some(x)
        };
        h.place_at(c, n, next)
            .map_err(|err| misplaced(err, &id, c))?;
        let (left, right) = if stays_first { (x, n) } else { (n, x) };
        let region = ws.core().range(&part, &label, left, right)?;
        let w14 = docx_edit::w14();
        ws.core()
            .ensure_root_namespace(&part, w14.prefix, w14.uris[0], true)?;
        let new_id = ws.para_ids(&part, env.index, 0, 1)?.remove(0);
        let id_name = n
            .attr_names_seq()
            .find(|a| a.ends_with(":paraId"))
            .map_or_else(|| format!("{}:paraId", w14.prefix), str::to_string);
        region.set_node_attr(n, &id_name, &new_id)?;
        if let Some(ppr) = docx_model::child_w(x, "pPr") {
            let copy = region.workspace().copy(ppr)?;
            region.workspace().record_copy(copy, ppr);
            region.place_new(n, copy)?;
        }
        for &node in if stays_first { &second } else { first } {
            region.append(n, node)?;
        }
        env.divide_properties(&region, &part, left, n)?;

        let rev = env.reviser();
        rev.mark_paragraph(&region, left, "ins")?;
        if part == ws.document_part() {
            // A header or footer paragraph is found by its stored id.
            ws.registry().bind_paragraph(&new_id, n);
        }
        if !stays_first && first_has_content {
            // An earlier name of the paragraph stands for its first half.
            ws.registry().rename_paragraph(&id, &new_id);
        }
        env.created
            .borrow_mut()
            .push(if stays_first { new_id } else { id });
        Ok(())
    }

    /// field is the plan field that says where to split.
    fn field(&self) -> String {
        anchor_field(self.select.as_ref())
    }
}

/// marked reports whether the mark of paragraph p has the revision w:kind.
fn marked(p: Node, kind: &str) -> bool {
    docx_model::child_w(p, "pPr")
        .and_then(|ppr| docx_model::child_w(ppr, "rPr"))
        .is_some_and(|rpr| docx_model::child_w(rpr, kind).is_some())
}

/// split_refusal is the refusal of a point inside what, which a paragraph
/// break cannot divide.
fn split_refusal(field: &str, id: &str, what: &str) -> gostd::Error {
    reject(
        "operation_failed",
        field,
        format!(
            "blocked in paragraph {id}: the point is inside {what}, which a paragraph break cannot divide; split before or after it"
        ),
    )
}

/// open_fields is how many complex fields begin in nodes and do not end there.
fn open_fields(nodes: &[Node]) -> i64 {
    let mut open: i64 = 0;
    for n in nodes {
        n.walk(&mut |c| {
            if docx_model::is_w(c, "fldChar") {
                match &*docx_model::attr_or(c, "fldCharType") {
                    "begin" => open += 1,
                    // The end of a field begun in an earlier paragraph.
                    "end" => open = (open - 1).max(0),
                    _ => {}
                }
            }
            true
        });
    }
    open
}

/// The comment references at the front of second whose range ends in first,
/// where only pending insertions stand before them: a reference comes after
/// the whole insertion its range ends in. One after other text stays, so that
/// rejecting the split gives the paragraph back.
fn references_of(first: &[Node], second: &[Node]) -> Vec<Node> {
    let front = second
        .iter()
        .take_while(|&&n| !docx_edit::holds_original(n));
    let mut marks: Vec<Node> = front
        .copied()
        .filter(|&n| docx_edit::comment_mark(n))
        .collect();
    if marks.is_empty() {
        return marks;
    }
    let mut ended = HashSet::new();
    for n in first {
        n.walk(&mut |c| {
            if docx_model::is_w(c, "commentRangeEnd") {
                ended.insert(docx_model::attr_or(c, "id").to_string());
            }
            true
        });
    }
    marks.retain(|n| {
        n.elements_seq()
            .filter(|&c| docx_model::is_w(c, "commentReference"))
            .all(|c| ended.contains(&*docx_model::attr_or(c, "id")))
    });
    marks
}

/// beside_field is the place in a paragraph's content for a break at mid: past
/// the field code or the end of a field whose result the point is just before
/// or after, so that the field stays whole. Any other place stays.
fn beside_field(content: &[Node], mid: usize, after: bool) -> usize {
    let code = |n: Node| {
        docx_model::is_w(n, "r")
            && n.elements_seq()
                .all(|c| named(c, &["rPr", "fldChar", "instrText", "delInstrText"]))
    };
    // One pass: open is how many fields are open at the place reached.
    let mut open = open_fields(&content[..mid]);
    let mut at = mid;
    while open > 0 {
        let step = if after {
            content.get(at)
        } else {
            at.checked_sub(1).and_then(|i| content.get(i))
        };
        let Some(&n) = step.filter(|&&n| code(n)) else {
            return mid;
        };
        for c in n.elements_seq().filter(|&c| docx_model::is_w(c, "fldChar")) {
            match (&*docx_model::attr_or(c, "fldCharType"), after) {
                ("begin", true) | ("end", false) => open += 1,
                ("end", true) | ("begin", false) => open -= 1,
                _ => {}
            }
        }
        at = if after { at + 1 } else { at - 1 };
    }
    at
}

/// DIVIDED are the wrappers a paragraph break divides: each half keeps one.
const DIVIDED: &[&str] = &[
    "ins",
    "del",
    "hyperlink",
    "smartTag",
    "customXml",
    "dir",
    "bdo",
];

/// WRAPPER_PROPS are the children of a wrapper that are its properties.
const WRAPPER_PROPS: &[&str] = &["smartTagPr", "customXmlPr", "sdtPr", "sdtEndPr"];

/// STARTS and ENDS are the range markers that go with what follows them and
/// with what comes before them.
const STARTS: &[&str] = &["bookmarkStart", "commentRangeStart", "permStart"];
const ENDS: &[&str] = &["bookmarkEnd", "commentRangeEnd", "permEnd"];

/// named reports whether n is one of the WordprocessingML elements names.
fn named(n: Node, names: &[&str]) -> bool {
    names.iter().any(|l| docx_model::is_w(n, l))
}

impl Env {
    /// cut_at divides the content of paragraph x at final-view character
    /// point, which has text on both sides, and returns the first child of x
    /// after it. The run there is split, and every wrapper around it that a
    /// break can divide. after says which character the point goes with:
    /// deleted text at the point is on its other side.
    fn cut_at(
        &self,
        part: &str,
        x: Node,
        id: &str,
        point: i64,
        after: bool,
    ) -> std::result::Result<Cut, gostd::Error> {
        let field = "select";
        let t = self.text_target(part.to_string(), x, id.to_string())?;
        let para = docx_span::read(x);
        let view = docx_model::View::Current;
        let at = if after {
            para.offset(view, point - 1).map(|o| o + 1)
        } else {
            para.offset(view, point)
        };
        let at = at.ok_or_else(docx_span::err_range)?;
        let s = docx_span::Span {
            para: x,
            start: at,
            end: at,
        };
        ruby_guard(&para, id, s, field)?;
        let (_, para) = t.isolate_from(para, s, field)?;
        let mut whole = para.segs.iter().filter(|g| g.start < g.end);
        let seg = if after {
            whole.rfind(|g| g.end == at)
        } else {
            whole.find(|g| g.start == at)
        };
        let seg = seg.ok_or_else(docx_span::err_range)?;
        let mut n = seg.run.unwrap_or(seg.leaf);
        // Up from the run to the paragraph's child, dividing what holds
        // content on both sides. behind: the point is still after n.
        let mut behind = after;
        loop {
            if behind {
                while let Some(next) = docx_model::next_element(n)
                    .filter(|&m| named(m, ENDS) || docx_edit::comment_mark(m))
                {
                    n = next;
                }
                if let Some(next) = docx_model::next_element(n) {
                    (n, behind) = (next, false);
                }
            } else {
                while let Some(prev) = docx_model::prev_element(n).filter(|&m| named(m, STARTS)) {
                    n = prev;
                }
            }
            let Some(up) = n.parent() else {
                return Err(docx_span::err_range());
            };
            if up == x {
                return Ok(if behind { Cut::End } else { Cut::Before(n) });
            }
            let first = docx_model::prev_element(n).is_none_or(|m| named(m, WRAPPER_PROPS));
            if behind || first {
                n = up;
                continue;
            }
            if !named(up, DIVIDED) {
                let what = match up.local() {
                    "fldSimple" => "a field",
                    "sdt" => "a content control",
                    _ => "content that is one object",
                };
                return Err(split_refusal(field, id, what));
            }
            let props: Vec<Node> = up
                .elements_seq()
                .filter(|&c| named(c, WRAPPER_PROPS))
                .collect();
            let right = t.h.split_before(up, Some(n), &props)?;
            if named(right, &["ins", "del"]) {
                t.h.set_node_attr(right, &qname(right, "id"), &(t.ids)()?)?;
            }
            n = right;
        }
    }

    /// divide_properties leaves each half of a split paragraph its part of
    /// the paragraph properties, which both have: the paragraph's mark and
    /// section break are the second's. left is the first half, n the new one,
    /// whose copy of a pending change gets an id of its own.
    fn divide_properties(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        part: &str,
        left: Node,
        n: Node,
    ) -> std::result::Result<(), gostd::Error> {
        let ids = self.revision_ids(part);
        if let Some(ppr) = docx_model::child_w(left, "pPr") {
            if let Some(rpr) = docx_model::child_w(ppr, "rPr") {
                for c in rpr.elements() {
                    if named(c, MARK_REVISIONS) && !docx_model::is_w(c, "rPrChange") {
                        h.remove_node(c)?;
                    }
                }
                if !rpr.has_elements() && !rpr.has_attrs() {
                    h.remove_node(rpr)?;
                }
            }
            if let Some(sect) = docx_model::child_w(ppr, "sectPr") {
                h.remove_node(sect)?;
            }
            if !ppr.has_elements() && !ppr.has_attrs() {
                h.remove_node(ppr)?;
            }
        }
        let Some(ppr) = docx_model::child_w(n, "pPr") else {
            return Ok(());
        };
        let copied = docx_model::descendants(ppr, &mut |c| {
            named(c, &["pPrChange", "rPrChange", "numberingChange"])
                || docx_model::is_w(c, "ins")
                    && c.parent().is_some_and(|p| docx_model::is_w(p, "numPr"))
        });
        for c in copied {
            h.set_node_attr(c, &qname(c, "id"), &ids()?)?;
        }
        Ok(())
    }

    /// unjoin takes back the author's own tracked join when a split falls
    /// exactly there: at the end of a paragraph whose mark the author deleted,
    /// or at the start of the one after it. ends says whether the point is at
    /// the start and at the end of x, after which of an empty x's is meant.
    /// It returns the address of the paragraph after the break, None where
    /// there is no such join. A mark a deletion took (paragraph.delete at the
    /// end of a story) is not a join: the paragraph after it is empty.
    fn unjoin(
        &self,
        part: &str,
        x: Node,
        (at_start, at_end): (bool, bool),
        after: bool,
    ) -> std::result::Result<Option<String>, gostd::Error> {
        let joined = |p: Node| {
            docx_model::paragraph_mark_del(p)
                .filter(|m| {
                    docx_model::is_w(*m, "del") && docx_model::attr_or(*m, "author") == self.author
                })
                .filter(|_| docx_edit::has_content(p))
        };
        let live = |p: &Node| docx_edit::has_content(*p);
        let found = if at_end && (after || !at_start) {
            joined(x).and_then(|m| {
                let next = docx_model::paragraph_join_target(x).filter(live)?;
                Some((x, m, next))
            })
        } else if at_start {
            std::iter::successors(docx_model::prev_element(x), |&p| {
                docx_model::prev_element(p)
            })
            .find(|&p| !named(p, docx_model::BODY_MILESTONES))
            .filter(|&p| docx_model::is_w(p, "p") && live(&x))
            .and_then(|p| Some((p, joined(p)?, x)))
        } else {
            None
        };
        let Some((p, mark, second)) = found else {
            return Ok(None);
        };
        let h = self
            .work()
            .core()
            .range(part, "paragraph.split", p, second)?;
        let mut held = Some(mark);
        // The mark goes, with the property containers it leaves empty.
        while let Some(n) = held.filter(|n| *n != p && !n.has_elements()) {
            held = n.parent();
            h.remove_node(n)?;
            if held.is_some_and(|up| up.has_attrs()) {
                break;
            }
        }
        Ok(Some(self.work().story_address(second)))
    }
}
