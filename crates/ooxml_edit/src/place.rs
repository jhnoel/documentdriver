use crate::*;
use gostd::strings::trim_space;
use gostd::{Result, errorf};
use ooxml_schema::Slot;
use ooxml_tree::{Document, Kind, Node};
use std::borrow::Cow;
use std::collections::BTreeMap;

gostd::sentinel! {
    /// ErrUnknownParent: the parent's complex type is not tabulated, so
    /// where a child goes is not known.
    pub fn err_unknown_parent = "edit: parent's child order is not tabulated"
}

gostd::sentinel! {
    /// ErrNotAChild: the schema does not allow the child in the parent.
    pub fn err_not_a_child = "edit: element is not a child the schema allows here"
}

gostd::sentinel! {
    /// ErrRepeated: the child's position repeats, so Ensure cannot say
    /// which occurrence is meant.
    pub fn err_repeated = "edit: child position repeats; Ensure places only single children"
}

gostd::sentinel! {
    /// ErrAmbiguousPlace: the parent holds elements the table does not
    /// know and none of its known children fixes the position.
    pub fn err_ambiguous_place = "edit: insertion point is ambiguous"
}

/// slot_index is ooxml_schema::find's slot index of the child
/// (prefix, local), None when no slot has it.
pub(crate) fn slot_index(slots: &[Slot], prefix: &str, local: &str) -> Option<usize> {
    usize::try_from(ooxml_schema::find(slots, prefix, local).0).ok()
}

/// alternative returns the declaration index of (prefix, local) among the
/// slot's names, 0 when it is not one of them.
fn alternative(slot: &Slot, prefix: &str, local: &str) -> usize {
    slot.names
        .iter()
        .rposition(|x| x.prefix == prefix && x.local == local)
        .unwrap_or(0)
}

impl Handle {
    /// typeOf walks path p from a branch element and returns the complex type
    /// of the element it reaches.
    pub(crate) fn type_of(&self, e: Node, p: &Path) -> Result<Cow<'static, str>> {
        let mut typ = self.w.type_of(e)?;
        for n in &p.0 {
            let Some(slots) = ooxml_schema::slots(&typ) else {
                return Err(wrapf!(err_unknown_parent(), "{n} (inside {typ})"));
            };
            let (k, c) = ooxml_schema::find(slots, n.ns.table, &n.local);
            if k < 0 {
                return Err(wrapf!(err_not_a_child(), "{n} in {typ}"));
            }
            typ = Cow::Borrowed(c.type_);
        }
        if ooxml_schema::slots(&typ).is_none() {
            return Err(wrapf!(err_unknown_parent(), "{p}"));
        }
        Ok(typ)
    }

    /// slot_at returns the complex type of the element at parent under
    /// branch element b, its slots and the index of child c's slot.
    fn slot_at(
        &self,
        b: Node,
        parent: &Path,
        c: &Name,
    ) -> Result<(Cow<'static, str>, &'static [Slot], usize)> {
        let typ = self.type_of(b, parent)?;
        let slots = ooxml_schema::slots(&typ).unwrap_or_default();
        match slot_index(slots, c.ns.table, &c.local) {
            Some(k) => Ok((typ, slots, k)),
            None => Err(wrapf!(err_not_a_child(), "{c} in {typ}")),
        }
    }
}

impl Workspace {
    /// type_of returns the complex type the format gives element e.
    pub(crate) fn type_of(&self, e: Node) -> Result<Cow<'static, str>> {
        self.f
            .type_
            .as_ref()
            .and_then(|f| f(e))
            .ok_or_else(|| wrapf!(err_unknown_parent(), "{}", e.name()))
    }

    /// slotOf returns the slot index of an existing child element, -1 if the
    /// table does not know it.
    pub(crate) fn slot_of(&self, slots: &[Slot], e: Node) -> Option<usize> {
        match self.f.vocab.table(e) {
            "" => None,
            t => slot_index(slots, t, e.local()),
        }
    }
}

/// Placement is what Ensure does under one parent.
enum Placement {
    /// The child is there, or the branch is not listed.
    Keep,
    /// A new child goes under the parent at the spot.
    Put(Node, Spot),
}

impl Handle {
    /// Ensure makes sure the element at parent (a path from the handle's
    /// element) has a child named c, in every branch. An existing child is
    /// kept as it is. A child in the same choice group (another fill, another
    /// geometry) is replaced by a new, empty child: the group allows only one.
    /// Otherwise the new child is inserted where the schema's order puts it:
    /// before the first existing child that the schema orders after it, else
    /// after the last that it orders before it. It fails for parents whose
    /// order is not tabulated, children the schema does not allow, repeating
    /// positions, and parents whose unknown elements leave the position open.
    /// It never appends blindly.
    pub fn ensure(&self, parent: &Path, c: &Name) -> Result<()> {
        self.ensure_paths(&vec![Some(parent); self.br.len()], c)
    }

    /// EnsureEach is Ensure with one parent path per branch, for branches that
    /// hold the same property in different places (an mc:Choice p:sp and its
    /// mc:Fallback p:pic). A nil path leaves that branch as it is. As with
    /// Ensure, nothing changes unless every listed branch can take the child.
    pub fn ensure_each(&self, parent_paths: &[Option<Path>], c: &Name) -> Result<()> {
        self.ensure_paths(
            &parent_paths.iter().map(Option::as_ref).collect::<Vec<_>>(),
            c,
        )
    }

    /// ensure_paths is ensure_each on borrowed paths.
    fn ensure_paths(&self, parent_paths: &[Option<&Path>], c: &Name) -> Result<()> {
        if parent_paths.len() != self.br.len() {
            return Err(wrapf!(
                err_branch(),
                "{} paths for {} branches",
                parent_paths.len(),
                self.br.len()
            ));
        }
        let mut parents = Vec::with_capacity(self.br.len());
        for (i, p) in parent_paths.iter().enumerate() {
            parents.push(match p {
                Some(p) => Some((self.need(i, p)?, *p)),
                None => None,
            });
        }
        let mut plans = Vec::with_capacity(parents.len());
        for (i, parent) in parents.into_iter().enumerate() {
            let Some((pe, path)) = parent else {
                plans.push(Placement::Keep);
                continue;
            };
            let (typ, slots, k) = self.slot_at(self.br[i], path, c)?;
            if slots[k].multi && !self.w.property_choice(&typ, slots, k) {
                return Err(wrapf!(err_repeated(), "{c} in {typ}"));
            }
            plans.push(self.w.placement(pe, &typ, slots, k, c));
        }
        for p in plans {
            if let Placement::Put(pe, sp) = p {
                self.w.put_at(&self.part, pe, sp, c.new_in(pe)?)?;
            }
        }
        Ok(())
    }
}

impl Workspace {
    /// propertyChoice reports whether slot k of complex type typ is a
    /// repeated choice whose alternatives are properties that each appear
    /// once, in any order the schema allows (WordprocessingML's run
    /// properties, EG_RPrBase), as the format says (Format.PropertyChoices).
    /// The schema, transitional or strict, fixes no order among them; Ensure
    /// places a new one by the alternatives' declaration order in the table
    /// (the order Word writes), keeps an existing one, and never reorders or
    /// flags the others.
    pub(crate) fn property_choice(&self, typ: &str, slots: &[Slot], k: usize) -> bool {
        slots[k].multi
            && slots[k].names.len() > 1
            && self.f.property_choices.get(typ).copied().unwrap_or(false)
    }

    /// ahead_of_extensions reports whether a child of slot k of complex type
    /// typ stands before the extension properties the table does not know
    /// (w14:glow in a w:rPr): typ holds a property choice (property_choice)
    /// at slot k or a later one.
    fn ahead_of_extensions(&self, typ: &str, slots: &[Slot], k: usize) -> bool {
        (k..slots.len()).any(|i| self.property_choice(typ, slots, i))
    }

    /// rank orders e among the children of a parent for placing a child of
    /// slot k named c: its slot, and within a repeated choice its
    /// alternative's declaration index; ok is false for an element the table
    /// does not know.
    pub(crate) fn rank(&self, slots: &[Slot], e: Node) -> Option<(usize, usize)> {
        let t = self.f.vocab.table(e);
        if t.is_empty() {
            return None;
        }
        let local = e.local();
        slots.iter().enumerate().find_map(|(k, s)| {
            Some((
                k,
                s.names
                    .iter()
                    .position(|x| x.prefix == t && x.local == local)?,
            ))
        })
    }
}

/// Spot is where a new child goes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// In the place of this child.
    Same(Node),
    /// Right before this child.
    Before(Node),
    /// Right after this child.
    After(Node),
    /// Before the parent's first element, or at the end of a parent
    /// without elements.
    First,
}

impl Workspace {
    /// spotFor decides where a new child of slot k (alternative alt) goes
    /// under pe, changing nothing. An existing child of the same choice slot
    /// (not repeated) is replaced. Otherwise the child goes before the first
    /// known child the schema orders after it, else right after the last
    /// known child it orders before. Elements the table does not know
    /// (extensions, mc:AlternateContent) never stop a placement and are never
    /// moved: with no known child to place against, the new child goes first,
    /// ahead of them (wildcards and extension lists come last in every
    /// content model), and so does a child the schema puts before every other
    /// (w:pPr in a paragraph that starts with mc:AlternateContent). Among
    /// properties (property_choice) an extension stands after every property and
    /// before what follows them, a change record: a new property, or a mark
    /// before the properties, goes ahead of the first extension. Existing
    /// children are never reordered, whatever their order.
    pub(crate) fn spot_for(
        &self,
        pe: Node,
        typ: &str,
        slots: &[Slot],
        k: usize,
        alt: usize,
    ) -> Spot {
        let (mut same, mut before, mut after) = (None, None, None);
        let rc = self.property_choice(typ, slots, k);
        let ahead = self.ahead_of_extensions(typ, slots, k);
        for e in pe.elements_seq() {
            let Some((sk, sa)) = self.rank(slots, e) else {
                if ahead && after.is_none() && self.f.vocab.table(e).is_empty() && !MC.has(e) {
                    after = Some(e);
                }
                continue;
            };
            if sk == k && !slots[k].multi {
                same = Some(e);
            } else if sk < k || (sk == k && rc && sa < alt) {
                before = Some(e);
            } else if (sk > k || (sk == k && rc && sa > alt)) && after.is_none() {
                after = Some(e);
            }
        }
        match (same, after, before) {
            (Some(e), _, _) => Spot::Same(e),
            // no element may stand before it, known or not
            (_, Some(_), _) if k == 0 && !slots[k].multi => Spot::First,
            (_, Some(e), _) => Spot::Before(e),
            (_, _, Some(e)) => Spot::After(e),
            _ => Spot::First,
        }
    }

    /// putAt inserts n under pe at sp and records it as created in part.
    pub(crate) fn put_at(&self, part: &str, pe: Node, sp: Spot, n: Node) -> Result<()> {
        match sp {
            Spot::Same(e) => pe.replace_child(n, e)?,
            Spot::Before(e) => pe.insert_before(n, e)?,
            Spot::After(e) => pe.insert_after(n, e)?,
            Spot::First => match pe.first_element() {
                Some(e) => pe.insert_before(n, e)?, // only unknown elements: first
                None => pe.append_child(n)?,        // no element children: the only place
            },
        }
        self.record(part, &[n]);
        Ok(())
    }

    /// placement decides, without changing anything, how to ensure child c of
    /// slot k under parent pe, and returns the change to make.
    fn placement(&self, pe: Node, typ: &str, slots: &[Slot], k: usize, c: &Name) -> Placement {
        if pe.elements_seq().any(|e| c.matches(e)) {
            return Placement::Keep;
        }
        let alt = alternative(&slots[k], c.ns.table, &c.local);
        Placement::Put(pe, self.spot_for(pe, typ, slots, k, alt))
    }

    /// place inserts the detached element n, of slot k, under pe where the
    /// schema puts it (see spotFor); an existing child with n's name in a
    /// repeated choice is replaced.
    pub(crate) fn place(
        &self,
        part: &str,
        pe: Node,
        typ: &str,
        slots: &[Slot],
        k: usize,
        n: Node,
    ) -> Result<()> {
        let alt = alternative(&slots[k], self.f.vocab.table(n), n.local());
        if self.property_choice(typ, slots, k) {
            if let Some(e) = pe
                .elements_seq()
                .find(|e| e.space() == n.space() && e.local() == n.local())
            {
                pe.replace_child(n, e)?;
                self.record(part, &[n]);
                return Ok(());
            }
        } else if slots[k].multi {
            return Err(wrapf!(err_repeated(), "{}", n.name()));
        }
        self.put_at(part, pe, self.spot_for(pe, typ, slots, k, alt), n)
    }
}

// Placed inserts. Repeated slots (guides in an avLst, colour modifiers,
// paragraphs, the objects of a shape tree or group) cannot be filled by
// Ensure, which cannot say which occurrence is meant. A placed insert says
// it: at an end of the slot, or before or after an existing member. With
// Ensure these are the only insertions, and like Ensure they put children
// where the schema table puts the slot.

impl Handle {
    /// AppendEach appends a new element named c, with the given attributes in
    /// order, at the end of its repeated slot under the element at parent, in
    /// every branch: after the last child of the same or an earlier slot,
    /// before any child of a later slot. It fails unless every branch has the
    /// parent, the schema tabulates the parent's type with c in a repeated
    /// slot, and every existing child is in the table.
    pub fn append_each(&self, parent: &Path, c: &Name, attrs: &[[String; 2]]) -> Result<()> {
        self.append_all(parent, c, &[attrs.to_vec()])
    }

    /// AppendAll is AppendEach of one element after another, one for each
    /// entry of all, its attributes.
    pub fn append_all(&self, parent: &Path, c: &Name, all: &[Vec<[String; 2]>]) -> Result<()> {
        let mut plan = Vec::with_capacity(self.br.len());
        for (i, &b) in self.br.iter().enumerate() {
            let pe = self.need(i, parent)?;
            let (typ, slots, k) = self.slot_at(b, parent, c)?;
            if !slots[k].multi {
                return Err(errorf!(
                    "edit: {c} is not a repeated child of {typ}; use Ensure"
                ));
            }
            // Unknown elements (extensions) stay attached to the element
            // before them: the new one goes after such a run, never inside it.
            let (mut last, mut after) = (None, None);
            for e in pe.elements_seq() {
                match self.w.slot_of(slots, e) {
                    None if last.is_some() => last = Some(e),
                    None => {}
                    Some(sk) if sk <= k => last = Some(e),
                    Some(_) => {
                        // Nothing after the first later child moves the place.
                        after = Some(e);
                        break;
                    }
                }
            }
            plan.push(match (after, last) {
                (Some(e), _) => (pe, Spot::Before(e)),
                (None, Some(e)) => (pe, Spot::After(e)),
                (None, None) => (pe, Spot::First),
            });
        }
        for attrs in all {
            for (pe, sp) in &mut plan {
                let n = c.new_in(*pe)?;
                for [name, value] in attrs {
                    n.set_attr(name, value)?;
                }
                // Where the next one goes; after unknown elements alone.
                let next = match *sp {
                    Spot::First => pe.elements_seq().last().unwrap_or(n),
                    _ => n,
                };
                self.w.put_at(&self.part, *pe, *sp, n)?;
                if !matches!(sp, Spot::Before(_)) {
                    *sp = Spot::After(next);
                }
            }
        }
        Ok(())
    }

    /// AppendExt adds an extension to the element at parent in every branch:
    /// its extension list lst (made through Ensure, where the schema puts it)
    /// gains, at the end, an ext with the given uri (in lst's namespace)
    /// holding the nodes parsed from frag. frag's prefixes resolve through ns,
    /// mapped to the vocabulary's family member in scope, or through
    /// declarations in frag itself, which is how Office writes extension
    /// content (asvg:svgBlip declares asvg). It fails, changing nothing,
    /// unless every branch has the parent and none has an extension with that
    /// uri already, and the fragment parses as elements only.
    pub fn append_ext(
        &self,
        parent: &Path,
        lst: &Name,
        uri: &str,
        frag: &[u8],
        ns: &BTreeMap<String, String>,
    ) -> Result<()> {
        for i in 0..self.br.len() {
            let pe = self.need(i, parent)?;
            if ext_of(pe, lst, uri).is_some() {
                return Err(errorf!(
                    "edit: {} already has extension {uri} in branch {i}",
                    self.label
                ));
            }
            let nodes = match ooxml_tree::parse_fragment(frag, &self.w.f.vocab.remap(pe, ns)) {
                Ok(nodes) => nodes,
                Err(e) => return Err(errorf!(wrap e; "edit: extension content: {e}")),
            };
            if nodes.iter().any(|n| n.kind() != Kind::ElementNode) {
                return Err(errorf!(
                    "edit: extension content holds something other than elements"
                ));
            }
        }
        self.ensure(parent, lst)?;
        let mut at = parent.clone();
        at.0.push(lst.clone());
        for l in self.all(&at)? {
            let x = ooxml_tree::new_element(l.space(), l.prefix(), "ext")?;
            x.set_attr("uri", uri)?;
            l.append_child(x)?;
            self.w.record(&self.part, &[x]);
            x.insert_fragment(0, frag, &self.w.f.vocab.remap(l, ns))?;
        }
        Ok(())
    }

    /// ReplaceRun replaces the run of one repeated child under the element at
    /// parent: in each branch i with frags[i] not nil, the children of that
    /// element from its first child named c to its last inclusive (whatever
    /// lies between them included) become the nodes parsed from frags[i]. A
    /// fragment is a sequence of c elements, at least one, with only
    /// whitespace, comments or processing instructions between them; its
    /// prefixes are those in scope at the parent or declared on the elements
    /// themselves. When the parent has no c, the nodes go where the schema
    /// puts c's slot: right after the first element of the latest earlier
    /// slot present, else before the first element of a later slot, else at
    /// the end. Children before the first c and after the last are never
    /// touched; a nil frags[i] leaves branch i as it is. For a text body it
    /// replaces the paragraphs and keeps a:bodyPr and a:lstStyle.
    ///
    /// Nothing changes unless every listed branch has the parent, its type is
    /// tabulated with c in a repeated slot, and each fragment checks.
    pub fn replace_run(&self, parent: &Path, c: &Name, frags: &[Option<Vec<u8>>]) -> Result<()> {
        if frags.len() != self.br.len() {
            return Err(wrapf!(
                err_branch(),
                "{} fragments for {} branches",
                frags.len(),
                self.br.len()
            ));
        }
        let mut plan = Vec::new();
        for (i, frag) in frags.iter().enumerate() {
            let Some(frag) = frag else { continue };
            let el = self.need(i, parent)?;
            let (typ, slots, k) = self.slot_at(self.br[i], parent, c)?;
            if !slots[k].multi {
                return Err(errorf!(
                    "edit: {c} is not a repeated child of {typ}; use Ensure"
                ));
            }
            // The run is children [run.0, run.1).
            let mut run: Option<(usize, usize)> = None;
            // The end of the first element of the latest earlier slot, and
            // the first element of a later one.
            let mut earliest: BTreeMap<usize, usize> = BTreeMap::new();
            let mut later = None;
            let mut count = 0;
            for (x, n) in el.children_seq().enumerate() {
                count = x + 1;
                if c.matches(n) {
                    run = Some((run.map_or(x, |r| r.0), x + 1));
                    continue;
                }
                match self.w.slot_of(slots, n) {
                    Some(sk) if sk < k => {
                        earliest.entry(sk).or_insert(x);
                    }
                    Some(sk) if sk > k && later.is_none() => later = Some(x),
                    _ => {}
                }
            }
            let run = run.unwrap_or_else(|| {
                let at = earliest
                    .values()
                    .max()
                    .map(|x| x + 1)
                    .or(later)
                    .unwrap_or(count);
                (at, at)
            });
            if let Err(e) = check_run(el, c, frag) {
                return Err(errorf!(wrap e; "{}: branch {i}: {e}", self.label));
            }
            plan.push((el, run, frag));
        }
        for (el, (from, to), frag) in plan {
            let old: Vec<Node> = el.children_seq().take(to).skip(from).collect();
            for o in old {
                el.remove_child(o)?;
            }
            let nodes = el.insert_fragment(from as i64, frag, &BTreeMap::new())?;
            self.w.record(&self.part, &nodes);
        }
        Ok(())
    }
}

/// parseIn parses frag as it will be inserted under el, with the namespace
/// declarations in scope there, inside a wrapper element.
pub(crate) fn parse_in(el: Node, frag: &[u8]) -> Result<Document> {
    let mut b = String::from("<x");
    for (p, uri) in in_scope(el) {
        b.push_str(" xmlns");
        if !p.is_empty() {
            b.push(':');
            b.push_str(&p);
        }
        b.push_str("=\"");
        for c in uri.chars() {
            match c {
                '&' => b.push_str("&amp;"),
                '<' => b.push_str("&lt;"),
                '"' => b.push_str("&quot;"),
                c => b.push(c),
            }
        }
        b.push('"');
    }
    b.push('>');
    let mut b = b.into_bytes();
    b.extend_from_slice(frag);
    b.extend_from_slice(b"</x>");
    ooxml_tree::parse(&b)
}

/// checkRun checks that frag, parsed as it will be inserted under el,
/// holds only c elements, at least one, with nothing but whitespace,
/// comments and processing instructions between them.
pub(crate) fn check_run(el: Node, c: &Name, frag: &[u8]) -> Result<()> {
    let doc = match parse_in(el, frag) {
        Ok(doc) => doc,
        Err(e) => {
            return Err(
                errorf!(wrap e; "edit: {c} content does not parse with the prefixes in scope at {}: {e}", el.name()),
            );
        }
    };
    let mut any = false;
    for x in doc.root().into_iter().flat_map(Node::children_seq) {
        match x.kind() {
            Kind::ElementNode => {
                if !c.matches(x) {
                    return Err(errorf!("edit: content holds {}, not only {c}", x.name()));
                }
                any = true;
            }
            Kind::TextNode => {
                if !trim_space(x.raw_string()).is_empty() {
                    return Err(errorf!("edit: content holds text outside {c}"));
                }
            }
            Kind::CommentNode | Kind::PINode => {}
            k => return Err(errorf!("edit: content holds a {} node", k.string())),
        }
    }
    if !any {
        return Err(errorf!("edit: no {c}; the run needs at least one"));
    }
    Ok(())
}

impl Handle {
    /// ReplaceChildren replaces the children of a list element inside the
    /// handle's element: in each branch i with frags[i] not nil, every child
    /// of the element at p becomes the nodes parsed from frags[i]. The
    /// element's type must be tabulated with only repeated slots (a list: a
    /// custom geometry's a:pathLst, a:cxnLst, a:ahLst, a:avLst or a:gdLst),
    /// and the fragment must hold only elements of those slots, in slot order,
    /// with whitespace, comments or processing instructions between them; its
    /// prefixes are those in scope at the element or declared on its own
    /// elements. An empty fragment empties the list. Nothing changes unless
    /// every listed branch has the element and its fragment checks.
    pub fn replace_children(&self, p: &Path, frags: &[Option<Vec<u8>>]) -> Result<()> {
        if frags.len() != self.br.len() {
            return Err(wrapf!(
                err_branch(),
                "{} fragments for {} branches",
                frags.len(),
                self.br.len()
            ));
        }
        let mut plan = Vec::new();
        for (i, frag) in frags.iter().enumerate() {
            let Some(frag) = frag else { continue };
            let el = self.need(i, p)?;
            let typ = self.type_of(self.br[i], p)?;
            let slots = ooxml_schema::slots(&typ).unwrap_or_default();
            if slots.iter().any(|s| !s.multi) {
                return Err(errorf!(
                    "edit: {p} ({typ}) is not a list; ReplaceChildren replaces only repeated children"
                ));
            }
            if let Err(e) = self.w.check_list(el, slots, &typ, frag) {
                return Err(errorf!(wrap e; "{}: branch {i}: {e}", self.label));
            }
            plan.push((el, frag));
        }
        for (el, frag) in plan {
            for o in el.children() {
                el.remove_child(o)?;
            }
            if gostd::strings::bytes::trim_space(frag).is_empty() {
                continue;
            }
            let nodes = el.insert_fragment(0, frag, &BTreeMap::new())?;
            self.w.record(&self.part, &nodes);
        }
        Ok(())
    }
}

impl Workspace {
    /// checkList parses frag as it will be inserted under el, with the
    /// namespace declarations in scope there, and checks that its elements
    /// belong to el's slots, in order.
    pub(crate) fn check_list(
        &self,
        el: Node,
        slots: &[Slot],
        typ: &str,
        frag: &[u8],
    ) -> Result<()> {
        let doc = match parse_in(el, frag) {
            Ok(doc) => doc,
            Err(e) => {
                return Err(
                    errorf!(wrap e; "edit: list content does not parse with the prefixes in scope at {}: {e}", el.name()),
                );
            }
        };
        let mut last = 0;
        for c in doc.root().into_iter().flat_map(Node::children_seq) {
            match c.kind() {
                Kind::ElementNode => {
                    let Some(k) = self.slot_of(slots, c) else {
                        return Err(wrapf!(err_not_a_child(), "{} in {typ}", c.name()));
                    };
                    if k < last {
                        return Err(errorf!("edit: {} out of schema order in {typ}", c.name()));
                    }
                    last = k;
                }
                Kind::TextNode => {
                    if !trim_space(c.raw_string()).is_empty() {
                        return Err(errorf!("edit: text in {typ}"));
                    }
                }
                Kind::CommentNode | Kind::PINode => {}
                k => return Err(errorf!("edit: list content holds a {} node", k.string())),
            }
        }
        Ok(())
    }
}
