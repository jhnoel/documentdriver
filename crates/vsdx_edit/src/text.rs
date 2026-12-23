use crate::*;
use gostd::{Result, errorf};
use ooxml_edit::{Path, Position};
use ooxml_tree::{Kind, Node};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use vsdx_vsd as vsd;

gostd::sentinel! {
    /// ErrNoInputText is returned by RestoreText for a shape whose input
    /// text parts were not recorded: the plan made the shape, or changed
    /// its text parts before its first SetText.
    pub fn err_no_input_text = "vsdx edit: the shape's input text is not recorded"
}

/// textOriginal is what one shape of the input held of its text before
/// the plan's first SetText on it: its text parts (Character and
/// Paragraph sections and Text, isTextPart) in document order, and for
/// each the node that followed it and the node that preceded it (any
/// kind, whitespace included; nil at either end).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextOriginal {
    pub(crate) parts: Vec<Node>,
    pub(crate) next: Vec<Option<Node>>,
    pub(crate) prev: Vec<Option<Node>>,
    /// False for a shape whose text parts could not be recorded (Go
    /// stores a nil record).
    pub(crate) recorded: bool,
}

/// isTextPart reports whether e is one of the elements SetText
/// replaces: a Character or Paragraph Section, or the Text.
pub(crate) fn is_text_part(e: impl Into<Option<Node>>) -> bool {
    let Some(e) = e.into() else {
        return false;
    };
    if is_elem(e, vsd::ELEM_TEXT) {
        return true;
    }
    if !is_elem(e, vsd::ELEM_SECTION) {
        return false;
    }
    matches!(
        e.attr("N").as_deref(),
        Some(vsd::SECTION_CHARACTER | vsd::SECTION_PARAGRAPH)
    )
}

impl Workspace {
    /// noteText records the text parts of shape node of part before the
    /// plan's first SetText on it, when node is of the input and each of
    /// its text parts is the input's, unchanged. Later calls change
    /// nothing.
    pub(crate) fn note_text(&self, part: &str, node: Node) {
        if self.texts.borrow().contains_key(&node) {
            return;
        }
        let rec = self.record_text(part, node).unwrap_or_default();
        self.texts.borrow_mut().insert(node, Rc::new(rec));
    }

    /// record_text returns the record note_text makes of node, or nil
    /// when it cannot be recorded.
    fn record_text(&self, part: &str, node: Node) -> Option<TextOriginal> {
        let d = self.core.tree(part).ok()?;
        if self.core.created(node) {
            return None;
        }
        node.span_in(d)?;
        let mut rec = TextOriginal {
            recorded: true,
            ..TextOriginal::default()
        };
        for c in node.children_seq() {
            if c.kind() != Kind::ElementNode || !is_text_part(c) {
                continue;
            }
            if c.span_in(d).is_none() || c.modified() {
                return None;
            }
            rec.parts.push(c);
            rec.next.push(c.next_sibling());
            rec.prev.push(c.prev_sibling());
        }
        Some(rec)
    }

    /// InputShape returns the shape at shape as the input stored it, without
    /// the shapes in it (input_sheet), and false when the plan made the
    /// shape. A missing shape is an ErrNotFound error.
    pub fn input_shape(&self, shape: &str) -> Result<Option<Node>> {
        let (part, node) = self.shape_for_prop(shape)?;
        self.input_sheet(&part, node)
    }

    /// InputSheet returns the shape or page sheet el of part as the input
    /// stored it: an element parsed from its input bytes, detached, and
    /// false when the plan made it or it is not of the input. The shapes a
    /// group still holds are left out: parsed with every group above them,
    /// they would cost a page of nested groups its depth over. The element
    /// is for reading only: every call for el gives the same one.
    pub fn input_sheet(&self, part: &str, el: Node) -> Result<Option<Node>> {
        if self.core.created(el) {
            return Ok(None);
        }
        let h = self.core.peek(part, "input", &[el]);
        let Some(b) = h.original(el) else {
            return Ok(None);
        };
        let Some(parent) = el.parent() else {
            return Ok(None);
        };
        if let Some(&n) = self.inputs.borrow().get(&el) {
            return Ok(Some(n));
        }
        let nodes = self
            .core
            .parse(parent, self.without_shapes(part, el, b).as_bytes(), &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: {}: its input bytes do not parse: {err}", el.local()))?;
        match nodes[..] {
            [n] if n.local() == el.local() => {
                self.inputs.borrow_mut().insert(el, n);
                Ok(Some(n))
            }
            _ => Err(errorf!(
                "vsdx edit: {}: its input bytes are not one element",
                el.local()
            )),
        }
    }

    /// b, the input bytes of el, without the Shapes elements of the input
    /// that el still holds.
    fn without_shapes(&self, part: &str, el: Node, b: &'static str) -> Cow<'static, str> {
        let Ok(d) = self.core.tree(part) else {
            return b.into();
        };
        let Some((start, _)) = el.span_in(d) else {
            return b.into();
        };
        let mut kept = String::new();
        let mut from = 0;
        for c in el.elements_seq().filter(|&c| is_elem(c, vsd::ELEM_SHAPES)) {
            let Some((s, e)) = c.span_in(d) else { continue };
            // One the plan moved here from elsewhere is not in b.
            let (Ok(s), Ok(e)) = (usize::try_from(s - start), usize::try_from(e - start)) else {
                continue;
            };
            if let (Some(before), Some(_)) = (b.get(from..s), b.get(e..)) {
                kept += before;
                from = e;
            }
        }
        if from == 0 {
            b.into()
        } else {
            (kept + &b[from..]).into()
        }
    }

    /// RestoreText puts back the input's text parts of the shape at shape
    /// (the Character and Paragraph sections and the Text SetText records
    /// before its first change): it removes the shape's text parts now, and
    /// inserts a copy of each input part, made from its input bytes, where
    /// the input had it: before the node that followed it, else after the
    /// node that preceded it, else at the end of its slot. With nothing else
    /// of the shape changed, the shape reads byte for byte as the input's.
    /// It fails with ErrNoInputText when the shape's input text was not
    /// recorded (SetText never ran on it, or could not record it).
    pub fn restore_text(&self, shape: &str) -> Result<()> {
        let (part, node) = self.shape_for_prop(shape)?;
        let unrecorded = || errorf!(wrap err_no_input_text(); "{}: {shape}", err_no_input_text());
        let rec = self.texts.borrow().get(&node).cloned();
        let Some(rec) = rec.filter(|rec| rec.recorded) else {
            return Err(unrecorded());
        };
        let h = self.core.target(&part, shape, &[node]);
        h.remove_children(&Path::default(), &mut |e| is_text_part(e))?;
        let mut copies: HashMap<Node, Node> = HashMap::with_capacity(rec.parts.len());
        for (i, &orig) in rec.parts.iter().enumerate().rev() {
            let b = h.original(orig).ok_or_else(unrecorded)?;
            let failed = |err: &str| errorf!("vsdx edit: {shape}: restoring its text: {err}");
            let nodes = self
                .core
                .parse(node, b.as_bytes(), &BTreeMap::new())
                .map_err(|err| failed(&err.to_string()))?;
            let [c] = nodes[..] else {
                return Err(failed("<nil>"));
            };
            let pos = self.text_pos(node, &rec, i, &copies)?;
            self.core.insert(&part, pos, c, &[]).map_err(wrap_edit)?;
            self.core.record_copy(c, orig);
            copies.insert(orig, c);
        }
        Ok(())
    }

    /// textPos returns where the i-th input text part of rec goes back into
    /// shape node: before the node that followed it in the input (its copy,
    /// when that was a text part put back already), else just after the
    /// node that preceded it, when either is still in node, else at the end
    /// of its slot in child order.
    pub(crate) fn text_pos(
        &self,
        node: Node,
        rec: &TextOriginal,
        i: usize,
        copies: &HashMap<Node, Node>,
    ) -> Result<Position> {
        if let Some(next) = rec.next[i] {
            let next = copies.get(&next).copied().unwrap_or(next);
            if next.parent() == Some(node) {
                return Ok(ooxml_edit::before(next));
            }
        }
        if let Some(prev) = rec.prev[i]
            && prev.parent() == Some(node)
            && !(prev.kind() == Kind::ElementNode && is_text_part(prev))
        {
            return Ok(ooxml_edit::just_after(prev));
        }
        let is_text = is_elem(rec.parts[i], vsd::ELEM_TEXT);
        let local = if is_text {
            vsd::ELEM_TEXT
        } else {
            vsd::ELEM_SECTION
        };
        self.core
            .slot_end(node, "v:Shape", &vsdx_ns().name(local), is_text, None, None)
            .map_err(wrap_edit)
    }

    /// ReplaceText replaces only a shape's own Text with text (one Text
    /// element), or puts text at the end of the Text slot when the shape
    /// has none (it showed its master's text); its Character and Paragraph
    /// sections stay where and as they are stored. It records the shape's
    /// input text parts first, as SetText does, so RestoreText can put them
    /// back. text.replace writes through it: the replace changes nothing
    /// but the text.
    pub fn replace_text(&self, shape: &str, text: &[u8]) -> Result<()> {
        let (part, shape_node) = self.text_shape(shape)?;
        let Some(text_node) = self.parse_text(shape_node, text)? else {
            return Err(errorf!("vsdx edit: ReplaceText needs a Text element"));
        };
        self.note_text(&part, shape_node);
        let h = self.core.target(&part, shape, &[shape_node]);
        self.put_text(&part, &h, shape_node, text_node)
    }

    /// InputTextShape is InputShape for text.replace: it finds the shape
    /// through the page's shape index, the lookup SetText and ReplaceText
    /// use, so a page-wide replace looks each shape up in constant time.
    pub fn input_text_shape(&self, shape: &str) -> Result<Option<Node>> {
        let (part, node) = self.text_shape(shape)?;
        self.input_sheet(&part, node)
    }

    /// textShape returns the part and the node of the page shape at shape
    /// (a shape address, not a master's), through the page's shape index;
    /// a missing shape is an ErrNotFound error.
    pub(crate) fn text_shape(&self, shape: &str) -> Result<(String, Node)> {
        let a = vsd::parse(shape).map_err(wrap_edit)?;
        if a.kind != vsd::KIND_SHAPE || a.in_master {
            return Err(errorf!(
                "vsdx edit: {shape}: want a shape address (page0/s5)"
            ));
        }
        let (part, root) = self.page_root(&page_of(&a))?;
        match self.shape_in(&part, root, a.shape, a.dup) {
            Some(node) => Ok((part, node)),
            None => Err(not_found_at(shape)),
        }
    }

    /// parseText parses text, in the scope of shapeNode, as the one Text
    /// element it must be, new (parse) or with the names of a stored one;
    /// empty text (after whitespace) is nil.
    pub(crate) fn parse_text(&self, shape_node: Node, text: &[u8]) -> Result<Option<Node>> {
        if gostd::strings::trim_space(&String::from_utf8_lossy(text)).is_empty() {
            return Ok(None);
        }
        let mut parsed = self.core.parse(shape_node, text, &BTreeMap::new());
        if parsed
            .as_ref()
            .is_ok_and(|p| p.len() == 1 && single_elem(p, vsd::ELEM_TEXT).is_none())
        {
            parsed = self.parse(shape_node, text); // a new element, not stored bytes
        }
        let parsed = parsed.map_err(|err| errorf!(wrap err; "vsdx edit: text: {err}"))?;
        match single_elem(&parsed, vsd::ELEM_TEXT) {
            Some(n) => Ok(Some(n)),
            None => Err(errorf!(
                "vsdx edit: text fragment is not a single Text element"
            )),
        }
    }

    /// putText makes textNode the Text of shapeNode in part through h: it
    /// replaces the shape's Text in place, puts textNode at the end of the
    /// Text slot when the shape has none, and removes the shape's Text
    /// when textNode is nil.
    pub(crate) fn put_text(
        &self,
        part: &str,
        h: &ooxml_edit::Handle,
        shape_node: Node,
        text_node: impl Into<Option<Node>>,
    ) -> Result<()> {
        match (child(shape_node, vsd::ELEM_TEXT), text_node.into()) {
            (Some(_), None) => h.remove(&Path(vec![vsdx_ns().name(vsd::ELEM_TEXT)])),
            (Some(old), Some(text_node)) => h.replace_with(old, text_node),
            (None, Some(text_node)) => {
                let pos = self.core.slot_end(
                    shape_node,
                    "v:Shape",
                    &vsdx_ns().name(vsd::ELEM_TEXT),
                    true,
                    None,
                    None,
                )?;
                self.core.insert(part, pos, text_node, &[])
            }
            (None, None) => Ok(()),
        }
    }
}
