use crate::*;
use ooxml_tree::{Document, Kind, Node};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

/// Workspace is a plan's editing view of a deck: the edit core's
/// workspace (which records the write set Verify checks at commit, hands
/// out handles and places units) with slide addresses on top. It resolves
/// addresses, hands out Handles, allocates ids and binds aliases. It never
/// saves: internal/pptx/ops does.
#[derive(Clone)]
pub struct Workspace {
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) core: Rc<ooxml_edit::Workspace>,
    /// slide parts in presentation order, once listed
    pub(crate) slides: RefCell<Vec<String>>,
    pub(crate) listed: Cell<bool>,
    pub(crate) aliases: RefCell<std::collections::BTreeMap<Alias, Ref>>,
    /// by part key: the next id to allocate
    pub(crate) next_id: RefCell<std::collections::BTreeMap<String, i64>>,
    /// by part key: the ids to skip, when next_id starts below them
    pub(crate) used_id: RefCell<std::collections::BTreeMap<String, HashSet<i64>>>,
    /// the objects of a slide while hold_objects holds them
    pub(crate) held: RefCell<Option<Rc<Objects>>>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        Workspace::verify(self)
    }
}

/// pptx is what the edit core needs from PresentationML: its namespaces,
/// the slide units, the complex type of an object element (where Ensure
/// and the placed inserts start their walk) and the objects a path must
/// not step into.
pub(crate) fn pptx() -> ooxml_edit::Format {
    ooxml_edit::Format {
        vocab: vocab(),
        units: units(),
        type_: Some(Rc::new(|e| object_type(e).map(Into::into))),
        bound: Some(Rc::new(|e| is_object(e) || is_ac(e))),
        property_choices: Default::default(),
    }
}

/// New returns a workspace over pkg.
pub fn new(pkg: &Rc<opc::Package>) -> Rc<Workspace> {
    Rc::new(Workspace {
        pkg: pkg.clone(),
        core: ooxml_edit::new(pkg, &pptx()),
        slides: RefCell::default(),
        listed: Cell::new(false),
        aliases: RefCell::default(),
        next_id: RefCell::default(),
        used_id: RefCell::default(),
        held: RefCell::default(),
    })
}

/// partKey returns the canonical key for a part name.
pub(crate) fn part_key(name: &str) -> String {
    plan::part_key(name)
}

impl Workspace {
    /// Slides returns the slide part names in presentation order.
    pub fn slides(&self) -> std::result::Result<Vec<String>, gostd::Error> {
        if self.listed.get() {
            return Ok(self.slides.borrow().clone());
        }
        let mut slides = Vec::new();
        self.each_slide(&mut |name| {
            slides.push(name);
            true
        })?;
        self.slides.replace(slides.clone());
        self.listed.set(true);
        Ok(slides)
    }

    /// first_slide is the first of slides, read without the others.
    pub fn first_slide(&self) -> std::result::Result<Option<String>, gostd::Error> {
        if self.listed.get() {
            return Ok(self.slides.borrow().first().cloned());
        }
        let mut first = None;
        self.each_slide(&mut |name| {
            first = Some(name);
            false
        })?;
        Ok(first)
    }

    /// each_slide calls visit with each slide part name the presentation
    /// lists, in order, until it returns false.
    fn each_slide(
        &self,
        visit: &mut dyn FnMut(String) -> bool,
    ) -> std::result::Result<(), gostd::Error> {
        let pres = self.presentation()?;
        let doc = self.tree(&pres)?;
        let prels = self.pkg.rels(&pres)?;
        if let Some(lst) = pptx_derive::child(doc.root(), pptx_derive::PML, "sldIdLst") {
            for id in lst.elements_seq() {
                let Some(rid) = pptx_derive::attr_ns(id, pptx_derive::REL, "id") else {
                    continue;
                };
                let Some(r) = prels.get(&rid) else {
                    continue;
                };
                if let Ok(name) = prels.target_part(&r)
                    && self.pkg.has(&name)
                    && !visit(name)
                {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Presentation returns the presentation part's name: the target of the
    /// package's one officeDocument relationship (opc's MainPart).
    pub fn presentation(&self) -> std::result::Result<String, gostd::Error> {
        self.pkg
            .main_part("presentation", &[ooxml_ctypes::REL_OFFICE_DOCUMENT])
    }

    /// SlidePart maps a slide argument (slide3, slide3.xml, or the part name
    /// with or without its leading slash) to a slide part in the slide list.
    pub fn slide_part(&self, arg: &str) -> std::result::Result<String, gostd::Error> {
        use gostd::strings::equal_fold;
        if !self.listed.get() {
            self.slides()?;
        }
        let slides = self.slides.borrow();
        // A part name as slides gives it can match no other slide.
        if arg.starts_with('/') && slides.iter().any(|s| s == arg) {
            return Ok(arg.to_string());
        }
        let key = part_key(arg);
        for s in slides.iter() {
            let short = slide_name(s);
            if equal_fold(arg, &short)
                || equal_fold(arg, &format!("{short}.xml"))
                || key == part_key(s)
            {
                return Ok(s.clone());
            }
        }
        gostd::bail!(wrap err_bad_address(); "{}: no slide {} in the presentation's slide list", err_bad_address(), gostd::fmt::q(arg))
    }

    /// tree returns the parsed document for a package part.
    pub(crate) fn tree(&self, part: &str) -> std::result::Result<Document, gostd::Error> {
        self.core.tree(part)
    }

    /// spTree returns a slide's shape tree.
    pub(crate) fn sp_tree(
        &self,
        part: &str,
    ) -> std::result::Result<(Document, Node), gostd::Error> {
        let doc = self.tree(part)?;
        match pptx_derive::path(doc.root(), pptx_derive::PML, &["cSld", "spTree"]) {
            Some(st) => Ok((doc, st)),
            None => gostd::bail!("{part} has no p:cSld/p:spTree"),
        }
    }

    /// Resolve resolves a full address (slide3#17, slide3#17~2) against the
    /// current working state.
    pub fn resolve(&self, addr: &str) -> std::result::Result<Ref, gostd::Error> {
        let Some((slide, id)) = addr.split_once('#') else {
            gostd::bail!(wrap err_bad_address(); "{}: {} has no #", err_bad_address(), gostd::fmt::q(addr));
        };
        let part = self.slide_part(slide)?;
        self.resolve_in(&part, id)
    }

    /// ResolveIn resolves an object id as the views show it (s17, s17~2; the
    /// s is optional) on the slide part, or an alias ($cache) bound earlier.
    pub fn resolve_in(&self, part: &str, id: &str) -> std::result::Result<Ref, gostd::Error> {
        if let Some(a) = parse_alias(id) {
            return self.lookup(&a);
        }
        let (raw, ord) = parse_id(id)?;
        self.find(part, &raw, ord)?;
        Ok(Ref {
            part: part.to_string(),
            id: raw,
            ord,
        })
    }

    /// Kind returns the local name of the projected element ref addresses
    /// (sp, cxnSp, grpSp, pic, graphicFrame, contentPart), without declaring
    /// anything.
    pub fn kind(&self, ref_: &Ref) -> std::result::Result<String, gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        Ok(e.local().to_string())
    }

    /// find returns the projected element of the ord-th object with cNvPr id
    /// raw on the slide.
    pub(crate) fn find(
        &self,
        part: &str,
        raw: &str,
        ord: i64,
    ) -> std::result::Result<Node, gostd::Error> {
        let ref_ = Ref {
            part: part.to_string(),
            id: raw.to_string(),
            ord,
        };
        if let Some(l) = self.held_objects(part)
            && let Some(e) = l.nodes.get(&ref_)
        {
            return Ok(*e);
        }
        let (_, st) = self.sp_tree(part)?;
        let mut n = 0;
        let mut found = None;
        walk_projected(st, &mut |e| {
            if object_id(e) == raw {
                n += 1;
                if n == ord {
                    found = Some(e);
                    return false;
                }
            }
            true
        });
        found.ok_or_else(|| {
            gostd::errorf!(wrap err_no_object(); "{}: {} has no object {}", err_no_object(), slide_name(part), ref_.short())
        })
    }
}

gostd::sentinel! {
    /// ErrAmbiguous is returned when a glue id names more than one object.
    pub fn err_ambiguous = "ambiguous glue id"
}

impl Workspace {
    /// ResolveGlue resolves a connector glue id as written (stCxn/endCxn id) on
    /// the slide. Glue to an id shared by several objects is ambiguous and is
    /// never resolved to the first: it fails with ErrAmbiguous naming every
    /// candidate, so the caller must choose an explicit address.
    pub fn resolve_glue(&self, part: &str, raw: &str) -> std::result::Result<Ref, gostd::Error> {
        let (_, st) = self.sp_tree(part)?;
        let mut n = 0;
        walk_projected(st, &mut |e| {
            if object_id(e) == raw {
                n += 1;
            }
            true
        });
        let nth = |ord| Ref {
            part: part.to_string(),
            id: raw.to_string(),
            ord,
        };
        match n {
            0 => {
                gostd::bail!(wrap err_no_object(); "{}: {} has no object with id {raw} (dangling glue)", err_no_object(), slide_name(part))
            }
            1 => Ok(nth(1)),
            _ => {
                let c: Vec<String> = (1..=n).map(|k| nth(k).short()).collect();
                gostd::bail!(wrap err_ambiguous(); "{}: id {raw} is shared by {}", err_ambiguous(), c.join(", "))
            }
        }
    }

    /// Bind names ref with alias a for the rest of the plan. An alias is bound
    /// once.
    pub fn bind(&self, a: &str, ref_: &Ref) -> std::result::Result<(), gostd::Error> {
        if self.aliases.borrow().contains_key(a) {
            gostd::bail!("alias ${a} is already bound");
        }
        if ref_.is_zero() {
            gostd::bail!("alias ${a} bound to nothing");
        }
        self.aliases
            .borrow_mut()
            .insert(a.to_string(), ref_.clone());
        Ok(())
    }

    /// Aliases returns a copy of the aliases bound so far.
    pub fn aliases(&self) -> std::collections::BTreeMap<Alias, Ref> {
        self.aliases.borrow().clone()
    }

    /// Lookup returns the Ref bound to alias a.
    pub fn lookup(&self, a: &str) -> std::result::Result<Ref, gostd::Error> {
        match self.aliases.borrow().get(a) {
            Some(r) => Ok(r.clone()),
            None => {
                gostd::bail!(wrap err_no_object(); "{}: alias ${a} is not bound (yet)", err_no_object())
            }
        }
    }

    /// NextID allocates a new object id on the slide: one more than the
    /// largest id of any cNvPr in the part (every mc:AlternateContent branch,
    /// every group, any namespace), of any connector glue reference (so a
    /// dangling stCxn or endCxn never becomes glued to a new object), of any
    /// animation target (spid, so that an animation left without its object
    /// never plays on a new one; a value above the largest object id is no
    /// object's and does not count), or allocated earlier in the plan. When only
    /// an animation target leaves no id above it, the new ids are the lowest
    /// ones none of these holds. Existing ids are never reused or renumbered.
    pub fn next_id(&self, part: &str) -> std::result::Result<String, gostd::Error> {
        let k = part_key(part);
        let known = self.next_id.borrow().get(&k).copied();
        let mut next = match known {
            Some(next) => next,
            None => {
                let doc = self.tree(part)?;
                const LAST: i64 = u32::MAX as i64;
                let (mut objects, mut targets) = (0, 0); // the largest of each
                walk_ids(&doc, |id, target| match target {
                    false => objects = objects.max(id),
                    true if id <= LAST => targets = targets.max(id),
                    true => {}
                });
                if objects < LAST && targets == LAST {
                    let mut used = HashSet::new();
                    walk_ids(&doc, |id, _| {
                        used.insert(id);
                    });
                    self.used_id.borrow_mut().insert(k.clone(), used);
                    1
                } else {
                    objects.max(targets).min(LAST) + 1
                }
            }
        };
        if let Some(used) = self.used_id.borrow().get(&k) {
            while used.contains(&next) {
                next += 1;
            }
        }
        if next > u32::MAX as i64 {
            // ST_DrawingElementId is xsd:unsignedInt
            gostd::bail!("{part}: no free object id");
        }
        self.next_id.borrow_mut().insert(k, next + 1);
        Ok(next.to_string())
    }
}

/// walkIDs calls visit with each object id doc states in a number
/// (objectIDAttr), and whether it is an animation target's (spid).
fn walk_ids(doc: &Document, mut visit: impl FnMut(i64, bool)) {
    let Some(root) = doc.root() else {
        return;
    };
    root.walk(&mut |n: Node| {
        if n.kind() == Kind::ElementNode {
            let name = object_id_attr(n.local());
            if let Some(s) = n.attr(name)
                && let Ok(id) = gostd::strconv::parse_int(gostd::strings::trim_space(&s), 10, 64)
            {
                visit(id, name == "spid");
            }
        }
        true
    });
}

/// objectIDAttr returns the attribute in which an element with this local
/// name states an object's id: id on an object and on connector glue, spid
/// elsewhere (the timing tree's p:spTgt, p:bldP, ...), and "" for a control
/// or an embedded object, whose spid names a shape of the VML drawing.
pub(crate) fn object_id_attr(local: &str) -> &'static str {
    match local {
        "cNvPr" | "stCxn" | "endCxn" => "id",
        "control" | "oleObj" => "",
        _ => "spid",
    }
}

/// isObjectKind reports whether local names a slide object; all but contentPart
/// must be in the PresentationML namespace.
pub(crate) fn is_object_kind(local: &str) -> bool {
    matches!(
        local,
        "sp" | "cxnSp" | "grpSp" | "pic" | "graphicFrame" | "contentPart"
    )
}

/// isObject reports whether e is a slide object element.
pub(crate) fn is_object(e: impl Into<Option<Node>>) -> bool {
    e.into().is_some_and(|e| {
        e.kind() == Kind::ElementNode
            && is_object_kind(e.local())
            && (e.local() == "contentPart" || pptx_derive::in_(e, pptx_derive::PML))
    })
}

/// isGroup reports whether e is a PresentationML group element.
pub(crate) fn is_group(e: impl Into<Option<Node>>) -> bool {
    pptx_derive::is(e, pptx_derive::PML, "grpSp")
}

/// isAC reports whether e is an mc:AlternateContent element.
pub(crate) fn is_ac(e: impl Into<Option<Node>>) -> bool {
    pptx_derive::is(e, pptx_derive::MC, "AlternateContent")
}

/// objectID returns the cNvPr id of an object element as written.
pub(crate) fn object_id(e: Node) -> String {
    for c in e.elements_seq() {
        if c.local().starts_with("nv") {
            return match c.elements_seq().find(|cc| cc.local() == "cNvPr") {
                Some(cc) => cc.attr("id").unwrap_or_default().into_owned(),
                None => String::new(),
            };
        }
    }
    String::new()
}

/// walkProjected visits the objects under container in document order,
/// descending into groups and into the projected branch of each
/// mc:AlternateContent, as the read model does. fn returns false to stop.
pub(crate) fn walk_projected(container: Node, fn_: &mut dyn FnMut(Node) -> bool) -> bool {
    for e in container.elements_seq() {
        if is_ac(e) {
            if let Some(b) = pptx_derive::select_branch(e).node
                && !walk_projected(b, fn_)
            {
                return false;
            }
            continue;
        }
        if !is_object(e) {
            continue;
        }
        if !fn_(e) {
            return false;
        }
        if is_group(e) && !walk_projected(e, fn_) {
            return false;
        }
    }
    true
}

impl Workspace {
    /// Peek returns a Handle on the object at ref for reading only: unlike
    /// Target it declares nothing, so any change made through it fails
    /// Verify. Operations use it to read objects they do not write (the
    /// children whose boxes a new group frame encloses).
    pub fn peek(self: &Rc<Self>, ref_: &Ref) -> std::result::Result<Rc<Handle>, gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let br = counterparts(e).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
        let handle = self.core.peek(&ref_.part, &ref_.string(), &br);
        Ok(Rc::new(Handle {
            handle,
            w: self.clone(),
            ref_: ref_.clone(),
            cell: false,
        }))
    }

    /// Children returns the addresses of the group's direct child objects in
    /// paint order (the projected branch of a child mc:AlternateContent), as
    /// the read model lists them.
    pub fn children(&self, ref_: &Ref) -> std::result::Result<Vec<Ref>, gostd::Error> {
        let g = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        if !is_group(g) {
            gostd::bail!("{ref_} is not a group");
        }
        let l = self.objects(&ref_.part)?;
        let mut direct = Vec::new();
        for e in g.elements_seq() {
            if is_ac(e) {
                if let Some(b) = pptx_derive::select_branch(e).node {
                    direct.extend(b.elements_seq().filter(|&c| is_object(c)));
                }
            } else if is_object(e) {
                direct.push(e);
            }
        }
        Ok(direct
            .into_iter()
            .map(|e| l.refs.get(&e).cloned().unwrap_or_default())
            .collect())
    }
}
