use crate::*;
use gostd::{Error, Result, errorf};
use ooxml_schema::Slot;
use ooxml_tree::{Kind, Node};
use std::borrow::Cow;

// Structural verbs. The span engine of a format isolates a span of
// content by splitting the elements that straddle its ends, wraps or
// unwraps ranges of siblings (a revision wrapper), renames elements whose
// name carries meaning (w:t and w:delText) and rewrites text. These verbs
// do that inside a handle's own content, so the format's edit layer never
// mutates a tree itself. Each takes elements the caller found by reading
// the handle's branch; each fails, changing nothing, unless the element
// lies strictly inside one of the handle's branch elements and inside no
// element the format bounds below it (another unit). They are format
// agnostic: what is split or wrapped, and which property element travels
// with a split, is the caller's.
//
// New elements (the right half of a split, a wrapper) are recorded as
// created (Workspace::created).

gostd::sentinel! {
    /// ErrOutside is returned when a structural verb is given an element that
    /// is not inside the handle's own content.
    pub fn err_outside = "edit: element is outside the handle's own content"
}

/// parent_of returns e's parent, failing for a detached element.
pub(crate) fn parent_of(e: Node) -> Result<Node> {
    e.parent()
        .ok_or_else(|| wrapf!(err_outside(), "{} is detached", e.name()))
}

/// given returns the element a caller passed, failing for none.
pub(crate) fn given(n: impl Into<Option<Node>>) -> Result<Node> {
    n.into()
        .ok_or_else(|| wrapf!(err_outside(), "not an element"))
}

impl Handle {
    /// owns checks that e lies strictly inside one of the handle's branch
    /// elements and inside no element the format bounds below it.
    pub(crate) fn owns(&self, e: impl Into<Option<Node>>) -> Result<Node> {
        let e = given(e.into().filter(|e| e.kind() == Kind::ElementNode))?;
        if let Some(reg) = &self.reg {
            return reg.owns(&self.w, e, &self.label).map(|()| e);
        }
        for p in ancestors(e).skip(1) {
            if self.br.contains(&p) {
                return Ok(e);
            }
            if self.w.bounds(p) {
                return Err(wrapf!(
                    err_outside(),
                    "{} of {} is inside another unit",
                    e.name(),
                    self.label
                ));
            }
        }
        Err(wrapf!(
            err_outside(),
            "{} is not inside {}",
            e.name(),
            self.label
        ))
    }
}

impl Workspace {
    /// shell returns a detached element with e's name, prefix and attributes
    /// (namespace declarations included) and no children.
    pub(crate) fn shell(&self, e: Node) -> Result<Node> {
        let mut frag = e.start_tag().into_owned();
        if frag.ends_with(b"/>") {
            frag.truncate(frag.len() - 2);
            frag.push(b'>');
        }
        frag.extend_from_slice(b"</");
        frag.extend_from_slice(e.name().as_bytes());
        frag.push(b'>');
        let nodes = match ooxml_tree::parse_fragment(&frag, &in_scope(e)) {
            Ok(nodes) => nodes,
            Err(err) => {
                return Err(
                    errorf!(wrap err; "edit: copying the start tag of {}: {err}", e.name()),
                );
            }
        };
        let &[n] = nodes.as_slice() else {
            return Err(errorf!("edit: start tag did not parse as one element"));
        };
        self.note_copy(n, e, false);
        Ok(n)
    }
}

/// holds_elements is the refusal of a text verb on an element with
/// element children.
fn holds_elements(e: Node) -> Error {
    errorf!("edit: {} holds elements, not only text", e.name())
}

impl Handle {
    /// SplitAt splits element e before its child at (an index into all its
    /// children, text included): a new element with e's name and attributes
    /// is placed immediately after e and takes e's children from at on. Each
    /// child before at for which keep reports true (the property element, such
    /// as w:rPr of a run) is copied to the front of the new element, so both
    /// halves keep their properties. It returns the new element. at may be 0
    /// or the number of children, leaving one half without content.
    pub fn split_at(
        &self,
        e: impl Into<Option<Node>>,
        at: i64,
        mut keep: Option<&mut dyn FnMut(Node) -> bool>,
    ) -> Result<Node> {
        let e = self.owns(e)?;
        let kids = e.children();
        let Some((before, moved)) = usize::try_from(at)
            .ok()
            .and_then(|at| kids.split_at_checked(at))
        else {
            return Err(errorf!("edit: split of {} at {at}: out of range", e.name()));
        };
        let mut props = Vec::new();
        if let Some(keep) = keep.as_mut() {
            let own = before.iter().copied();
            props.extend(own.filter(|&c| c.kind() == Kind::ElementNode && keep(c)));
        }
        self.split_before(e, moved.first().copied(), &props)
    }

    /// split_before is split_at before the child first (none: after the last),
    /// for a caller that knows the children both halves keep, props, which come
    /// before it. It costs what the children from first on cost, however many
    /// come before them.
    pub fn split_before(
        &self,
        e: impl Into<Option<Node>>,
        first: Option<Node>,
        props: &[Node],
    ) -> Result<Node> {
        let e = self.owns(e)?;
        if first.is_some_and(|c| c.parent() != Some(e)) {
            return Err(errorf!("edit: split of {}: not at a child of it", e.name()));
        }
        let moved: Vec<Node> = std::iter::successors(first, |c| c.next_sibling()).collect();
        let right = self.w.shell(e)?;
        let copies = props.iter().map(|&c| self.w.copy(c));
        let copies = copies.collect::<Result<Vec<_>>>()?;
        self.w.note_placed(&moved);
        // Placed first, so the halves' children resolve their prefixes in the
        // document's scope.
        parent_of(e)?.insert_after(right, e)?;
        for p in copies {
            right.append_child(p)?;
        }
        for c in moved {
            e.remove_child(c)?;
            right.append_child(c)?;
        }
        self.w.record(&self.part, &[right]);
        Ok(right)
    }

    /// SplitText splits a text element (w:t, w:delText, a:t: an element whose
    /// children are character data only) at byte offset off of its decoded
    /// text: e keeps the text before off, and a new element with e's name and
    /// attributes, placed immediately after e, holds the rest. off must fall
    /// strictly inside the text, on a character boundary. The caller sets
    /// what each half needs (xml:space) afterwards.
    pub fn split_text(&self, e: impl Into<Option<Node>>, off: i64) -> Result<Node> {
        let e = self.owns(e)?;
        if e.has_elements() {
            return Err(holds_elements(e));
        }
        let s = e.text();
        let halves = usize::try_from(off)
            .ok()
            .and_then(|off| s.split_at_checked(off));
        let Some((left, rest)) = halves.filter(|(l, r)| !l.is_empty() && !r.is_empty()) else {
            return Err(errorf!(
                "edit: text split of {} at byte {off} of {}: not inside the text on a character boundary",
                e.name(),
                s.len()
            ));
        };
        let right = self.w.shell(e)?;
        right.set_text_from(rest, e)?;
        e.set_text(left)?;
        parent_of(e)?.insert_after(right, e)?;
        self.w.record(&self.part, &[right]);
        Ok(right)
    }

    /// Wrap wraps the siblings from first to last inclusive (and whatever lies
    /// between them) in a new element named name with the given attributes in
    /// order, placed where first was, and returns it. first and last must
    /// share a parent, with first not after last.
    pub fn wrap(
        &self,
        first: impl Into<Option<Node>>,
        last: impl Into<Option<Node>>,
        name: &Name,
        attrs: &[[String; 2]],
    ) -> Result<Node> {
        let first = self.owns(first)?;
        let parent = parent_of(first)?;
        let Some(last) = last.into().filter(|last| last.parent() == Some(parent)) else {
            return Err(errorf!("edit: wrap: first and last are not siblings"));
        };
        let mut rng = Vec::new();
        for c in std::iter::successors(Some(first), |c| c.next_sibling()) {
            rng.push(c);
            if c == last {
                break;
            }
        }
        if rng.last() != Some(&last) {
            return Err(errorf!("edit: wrap: last comes before first"));
        }
        let n = name.new_in(parent)?;
        for [name, value] in attrs {
            n.set_attr(name, value)?;
        }
        self.w.note_placed(&rng);
        parent.insert_before(n, first)?;
        for c in rng {
            parent.remove_child(c)?;
            n.append_child(c)?;
        }
        self.w.record(&self.part, &[n]);
        Ok(n)
    }

    /// Unwrap replaces element e by its children (a revision wrapper whose
    /// content stays). It fails, changing nothing, when e declares namespaces
    /// its children might use.
    pub fn unwrap(&self, e: impl Into<Option<Node>>) -> Result<()> {
        let e = self.owns(e)?;
        if e.attr_names_seq()
            .any(|name| name == "xmlns" || (name.len() > 6 && name.starts_with("xmlns:")))
        {
            return Err(errorf!("edit: unwrap: {} declares namespaces", e.name()));
        }
        let parent = parent_of(e)?;
        let kids = e.children();
        self.w.note_placed(&kids);
        for c in kids {
            e.remove_child(c)?;
            parent.insert_before(c, e)?;
        }
        parent.remove_child(e)
    }

    /// Rename changes element e's local name within its namespace (w:t to
    /// w:delText, w:instrText to w:delInstrText), keeping its attributes and
    /// children.
    pub fn rename(&self, e: impl Into<Option<Node>>, local: &str) -> Result<()> {
        self.owns(e)?.rename(local)
    }

    /// SetText replaces the character data of text element e with s. It fails
    /// when e holds elements.
    pub fn set_text(&self, e: impl Into<Option<Node>>, s: &str) -> Result<()> {
        let e = self.owns(e)?;
        if e.has_elements() {
            return Err(holds_elements(e));
        }
        e.set_text(s)
    }

    /// SetNodeAttr sets attribute qname to value on element e, which must lie
    /// inside the handle's own content (an attribute of an element the caller
    /// found or created, such as xml:space on a split w:t).
    pub fn set_node_attr(
        &self,
        e: impl Into<Option<Node>>,
        qname: &str,
        value: &str,
    ) -> Result<()> {
        self.owns(e)?.set_attr(qname, value)
    }

    /// RemoveNode removes element e from the handle's own content.
    pub fn remove_node(&self, e: impl Into<Option<Node>>) -> Result<()> {
        let e = self.owns(e)?;
        parent_of(e)?.remove_child(e)
    }

    /// holds checks that c may take children through the handle: an element
    /// of the handle's content, a branch element, or a region's root.
    pub(crate) fn holds(&self, c: impl Into<Option<Node>>) -> Result<Node> {
        match c.into() {
            Some(c)
                if self.br.contains(&c) || self.reg.as_ref().is_some_and(|r| r.root == Some(c)) =>
            {
                Ok(c)
            }
            c => self.owns(c),
        }
    }

    /// moveTo checks that n is an attached element of the handle's content,
    /// detaches it, and puts it where put says.
    pub(crate) fn move_to(
        &self,
        n: impl Into<Option<Node>>,
        put: impl FnOnce(Node) -> Result<()>,
    ) -> Result<()> {
        let n = self.owns(n)?;
        let Some(from) = n.parent() else {
            return Err(errorf!(
                "edit: move takes an attached element; new ones are placed by the schema"
            ));
        };
        self.w.note_placed(&[n]);
        from.remove_child(n)?;
        put(n)
    }

    /// PutBefore moves element n, already in the handle's content, to
    /// immediately before ref. New elements are not placed this way: they go
    /// through Ensure, EnsureIn, PlaceNew or ReplaceWith.
    pub fn put_before(
        &self,
        n: impl Into<Option<Node>>,
        ref_: impl Into<Option<Node>>,
    ) -> Result<()> {
        let ref_ = self.owns(ref_)?;
        let n = n.into();
        if n == Some(ref_) {
            return Ok(());
        }
        self.move_to(n, |n| parent_of(ref_)?.insert_before(n, ref_))
    }

    /// PutAfter moves element n, already in the handle's content, to
    /// immediately after ref.
    pub fn put_after(
        &self,
        n: impl Into<Option<Node>>,
        ref_: impl Into<Option<Node>>,
    ) -> Result<()> {
        let ref_ = self.owns(ref_)?;
        let n = n.into();
        if n == Some(ref_) {
            return Ok(());
        }
        self.move_to(n, |n| parent_of(ref_)?.insert_after(n, ref_))
    }

    /// Append moves element n, already in the handle's content, to the end
    /// of c's content (content joined onto the end of a paragraph).
    pub fn append(&self, c: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> Result<()> {
        let c = self.holds(c)?;
        self.move_to(n, |n| c.append_child(n))
    }

    /// Prepend moves element n, already in the handle's content, to the
    /// start of c's content.
    pub fn prepend(&self, c: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> Result<()> {
        let c = self.holds(c)?;
        self.move_to(n, |n| c.insert_at(0, n))
    }

    /// EnsureIn is Ensure on element e of the handle's content (rather than a
    /// path from the branch element): e gets a child named c where the schema
    /// places it, or keeps the one it has. It returns that child.
    pub fn ensure_in(&self, e: impl Into<Option<Node>>, c: &Name) -> Result<Node> {
        let e = self.holds(e)?;
        if let Some(x) = e.elements_seq().find(|&x| c.matches(x)) {
            return Ok(x);
        }
        let typ = self.w.type_of(e)?;
        let slots = ooxml_schema::slots(&typ).unwrap_or_default();
        let Some(k) = slot_index(slots, c.ns.table, &c.local) else {
            return Err(wrapf!(err_not_a_child(), "{c} in {typ}"));
        };
        let n = c.new_in(e)?;
        self.w.place(&self.part, e, &typ, slots, k, n)?;
        Ok(n)
    }

    /// PlaceNew places the detached element n (from Workspace.Parse or Copy:
    /// a property snapshot being restored) under element e of the handle's
    /// content, where the schema puts its name; an existing child of the same
    /// name, or of the same choice, is replaced. It fails when the schema does
    /// not allow n under e.
    pub fn place_new(&self, e: impl Into<Option<Node>>, n: impl Into<Option<Node>>) -> Result<()> {
        let e = self.holds(e)?;
        let n = given(n)?;
        if n.parent().is_some() {
            return Err(errorf!("edit: PlaceNew takes a detached element"));
        }
        let (typ, slots, k) = self.slot_in(e, n)?;
        self.w.place(&self.part, e, &typ, slots, k, n)
    }

    /// slotIn returns the complex type of element e (through the format) and
    /// the slot index of an element named like n (or n itself) in it.
    pub(crate) fn slot_in(
        &self,
        e: Node,
        n: Node,
    ) -> Result<(Cow<'static, str>, &'static [Slot], usize)> {
        let typ = self.w.type_of(e)?;
        let slots = ooxml_schema::slots(&typ).unwrap_or_default();
        match slot_index(slots, self.w.f.vocab.table(n), n.local()) {
            Some(k) => Ok((typ, slots, k)),
            None => Err(wrapf!(err_not_a_child(), "{} in {typ}", n.name())),
        }
    }

    /// fits checks that a child of slot k may stand between the known
    /// elements nearest before and after a position under parent (prev is the
    /// element before the position, or nil; next the element after it):
    /// placing it there introduces no order violation, and a slot that takes
    /// one element is not taken already. Elements the table does
    /// not know are skipped; disorder elsewhere among existing children is not
    /// looked at.
    pub(crate) fn fits(
        &self,
        name: &str,
        slots: &[Slot],
        k: usize,
        prev: Option<Node>,
        next: Option<Node>,
        skip: Option<Node>,
    ) -> Result<()> {
        let w = &self.w;
        if !slots[k].multi
            && let Some(pe) = prev.or(next).and_then(Node::parent)
            && let Some(e) = pe
                .elements_seq()
                .find(|&e| Some(e) != skip && w.slot_of(slots, e) == Some(k))
        {
            return Err(errorf!(
                "edit: {name}: the parent already has {}, and the schema allows one",
                e.name()
            ));
        }
        // The nearest element the table knows from a node on, with its slot.
        let known = |from: Option<Node>, step: fn(Node) -> Option<Node>| {
            std::iter::successors(from, |&e| step(e))
                .filter(|&e| Some(e) != skip && e.kind() == Kind::ElementNode)
                .find_map(|e| w.slot_of(slots, e).map(|s| (e, s)))
        };
        if let Some((b, s)) = known(prev, Node::prev_sibling)
            && s > k
        {
            return Err(errorf!(
                "edit: {name} would follow {}, which the schema orders after it",
                b.name()
            ));
        }
        if let Some((a, s)) = known(next, Node::next_sibling)
            && s < k
        {
            return Err(errorf!(
                "edit: {name} would precede {}, which the schema orders before it",
                a.name()
            ));
        }
        Ok(())
    }

    /// PlaceAt places the detached element n (from Workspace.Parse or Copy)
    /// under element e of the handle's content, immediately before before (a
    /// child of e), or at the end when before is nil: a positional insert into
    /// a repeated slot whose order the caller chooses (a run among a
    /// paragraph's runs, revision wrappers, hyperlinks and fields). It fails
    /// unless the schema allows n under e and the position keeps n after the
    /// known children the schema orders before it (a paragraph's properties)
    /// and before those it orders after it.
    pub fn place_at(
        &self,
        e: impl Into<Option<Node>>,
        n: impl Into<Option<Node>>,
        before: impl Into<Option<Node>>,
    ) -> Result<()> {
        let e = self.holds(e)?;
        let n = given(n)?;
        let before = before.into();
        if n.parent().is_some() {
            return Err(errorf!("edit: PlaceAt takes a detached element"));
        }
        if before.is_some_and(|b| b.parent() != Some(e)) {
            return Err(errorf!(
                "edit: PlaceAt: before is not a child of the parent"
            ));
        }
        let (_, slots, k) = self.slot_in(e, n)?;
        self.fits(n.name(), slots, k, prev_element(e, before), before, None)?;
        match before {
            Some(b) => e.insert_before(n, b)?,
            None => e.append_child(n)?,
        }
        self.w.record(&self.part, &[n]);
        Ok(())
    }

    /// ReplaceWith puts the detached element n where element old of the
    /// handle's content is, and removes old: a property element replaced by
    /// its recorded snapshot, or a unit replaced by another the schema allows
    /// in the same place (an emptied table becoming a paragraph). n must be an
    /// element the schema allows under old's parent at old's position (same
    /// name, another alternative of old's choice, or a slot that fits between
    /// old's known neighbours); under a parent whose type is not tabulated,
    /// only an element of old's name. A replaced unit inside a region is a
    /// declared change; outside one the handle must own old. n's original is
    /// old's (Handle.Original).
    pub fn replace_with(
        &self,
        old: impl Into<Option<Node>>,
        n: impl Into<Option<Node>>,
    ) -> Result<()> {
        let old = self.owns(old)?;
        let n = given(n)?;
        if n.parent().is_some() {
            return Err(errorf!("edit: ReplaceWith takes a detached element"));
        }
        let pe = parent_of(old)?;
        if n.space() != old.space() || n.local() != old.local() {
            let (_, slots, k) = self.slot_in(pe, n)?;
            self.fits(
                n.name(),
                slots,
                k,
                prev_element(pe, Some(old)),
                next(old),
                Some(old),
            )?;
        }
        pe.replace_child(n, old)?;
        self.w.record(&self.part, &[n]);
        self.w.note_replaced(n, old);
        Ok(())
    }

    /// ReplaceWithNew replaces element old of the handle's content with a new,
    /// empty element named name, under the same rules as ReplaceWith, and
    /// returns it.
    pub fn replace_with_new(&self, old: impl Into<Option<Node>>, name: &Name) -> Result<Node> {
        let old = given(old)?;
        let Some(parent) = old.parent() else {
            return Err(errorf!("edit: ReplaceWithNew takes an attached element"));
        };
        let n = name.new_in(parent)?;
        self.replace_with(old, n)?;
        Ok(n)
    }

    /// RemoveNodeAttr removes attribute qname, where present, from element e
    /// of the handle's content.
    pub fn remove_node_attr(&self, e: impl Into<Option<Node>>, qname: &str) -> Result<()> {
        self.owns(e)?.remove_attr(qname);
        Ok(())
    }
}

/// prevElement returns the element child of e just before before (a child
/// of e), or e's last element child when before is nil; nil when there is
/// none. It scans back from the end without building a list of the
/// children, so placing near the end of a large body costs nothing per
/// sibling.
pub(crate) fn prev_element(e: Node, before: Option<Node>) -> Option<Node> {
    let k = match before {
        None => e.last_child(),
        Some(b) if b.parent() != Some(e) => None,
        Some(b) => b.prev_sibling(),
    };
    std::iter::successors(k, |k| k.prev_sibling()).find(|k| k.kind() == Kind::ElementNode)
}
