use crate::*;
use docx_html::{Atom, AtomKind, AtomObject, Fmt, RunSeed};
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

/// LinkFn gives the relationship id of an external hyperlink to a target.
pub type LinkFn = Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>>;

/// LinkAnchorFn splits an href into a relationship target and an anchor.
pub type LinkAnchorFn = Rc<dyn Fn(&str) -> (String, String)>;

/// NoteFn writes a new note of a kind and returns its reference.
pub type NoteFn = Rc<dyn Fn(NoteKind, &[Atom]) -> std::result::Result<Note, gostd::Error>>;

/// ReadNoteFn writes the note a reference names and returns its reference.
pub type ReadNoteFn = Rc<dyn Fn(NoteKind, &str) -> std::result::Result<Note, gostd::Error>>;

/// ImageFn adds the image of a data: URL and gives its picture.
pub type ImageFn = Rc<dyn Fn(&str) -> std::result::Result<Picture, gostd::Error>>;

/// TextCheckFn reports whether a name or a target passes a check.
pub type TextCheckFn = Rc<dyn Fn(&str) -> bool>;

/// Options are one lowering's settings.
#[derive(Clone, Default)]
pub struct Options {
    /// CharacterStyle checks an explicit span style against the target document.
    pub character_style: Option<TextCheckFn>,
    /// EquationRunProperties is the w:rPr (w prefix) every run of a new
    /// equation carries, the formatting template of the content it joins
    /// (math.RunProperties of a replaced equation); "" for none.
    pub equation_run_properties: String,
    /// Identity resolves items that carry an existing identity (an
    /// equation's data-ref). Nil: there is no content being replaced, and
    /// every data-ref is a RefError.
    pub identity: Option<Rc<dyn Resolver>>,
    /// ComplexFields writes a field as the complex field runs (begin,
    /// instruction, separate, result, end) rather than a w:fldSimple: a
    /// tracked insertion holds runs, so a tracked field is those runs
    /// (docxdriver's expand_simple_fields), and rejecting leaves no empty
    /// w:fldSimple behind for Word to recompute.
    pub complex_fields: bool,
    /// Link returns the relationship id of an external hyperlink to href
    /// from the part being built (the caller allocates it). Nil: links are
    /// refused.
    pub link: Option<LinkFn>,
    /// LinkAnchor splits an href into the relationship target Link is
    /// given and the hyperlink's w:anchor (LinkSplitter); a target "" is
    /// an internal link, w:anchor alone. Nil: the href is the target.
    pub link_anchor: Option<LinkAnchorFn>,
    /// OwnLink reports whether target, a relationship target with a
    /// scheme the input refuses (file:, ...), is one the content being
    /// replaced already links to, so a link read showed as data-href
    /// keeps it. Nil, or false: such a link goes to "#", as when the
    /// input ignored data-href.
    pub own_link: Option<TextCheckFn>,
    /// Note writes a new note of the kind (a footnote or an endnote)
    /// whose body is the given atoms (one paragraph's inline content) and
    /// returns its reference (Note). Nil: notes are refused, as in a
    /// header, a footer or a table cell an operation writes.
    pub note: Option<NoteFn>,
    /// ReadNote writes the note a reference read showed names (an
    /// AtomNote with NoteID: <sup data-note data-note-id> in create's
    /// document HTML, its content in the document's <aside data-notes>)
    /// and returns its reference; kind is the reference's (data-note).
    /// Nil: such references are refused.
    pub read_note: Option<ReadNoteFn>,
    /// Image adds the media part of an image's data: URL, related from
    /// the part being built (the caller allocates it and dedupes), and
    /// gives the picture's relationship id, drawing id and own size. Nil:
    /// images are refused.
    pub image: Option<ImageFn>,
}

/// Content is what Inline placed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Content {
    /// Nodes are the top-level elements placed in the paragraph, in order:
    /// runs, hyperlinks, simple fields and equations.
    pub nodes: Vec<Node>,
    /// Groups are runs of consecutive sibling elements (runs and equations)
    /// that one revision wrapper may hold, placeholders (existing content,
    /// moved) left out: the content placed directly in
    /// the paragraph, and the content of each hyperlink or field, which a
    /// w:ins cannot hold whole. A tracking operation wraps each in its own
    /// w:ins (revise.Reviser.Insert).
    pub groups: Vec<Vec<Node>>,
}

/// nsW are the prefixes new fragments use; the edit core maps them to the
/// family member the part declares.
pub(crate) fn ns_w() -> &'static BTreeMap<String, String> {
    static NS_W: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
        BTreeMap::from([
            ("w".to_string(), docx_model::NSW.to_string()),
            ("r".to_string(), ooxml_edit::REL.uris[0].to_string()),
        ])
    });
    &NS_W
}

/// builder places one paragraph's content.
pub(crate) struct Builder<'a> {
    pub(crate) h: &'a ooxml_edit::Handle,
    pub(crate) p: Node,
    pub(crate) opt: &'a Options,
    pub(crate) out: Content,
    /// moved are the placeholders already placed, by key, and kept the
    /// nodes placing them put in the content (no revision wraps those).
    pub(crate) moved: HashSet<Option<Node>>,
    pub(crate) kept: HashSet<Node>,
}

/// object_of is the fields only milestones, notes, equations, images and
/// placeholders have; empty for the other kinds.
pub(crate) fn object_of(a: &Atom) -> Rc<AtomObject> {
    a.atom_object.clone().unwrap_or_default()
}

/// wq is the qualified name of WordprocessingML attribute local on e.
pub(crate) fn wq(e: Node, local: &str) -> String {
    match e.lookup_namespace(e.space()) {
        Some(p) if !p.is_empty() && docx_edit::wml().has(e) => format!("{p}:{local}"),
        _ => format!("w:{local}"),
    }
}

/// Inline places atoms, one paragraph's inline content, in paragraph p
/// (an element h's region holds) before its child before, or at its end
/// when before is nil, and returns what it placed. Consecutive characters
/// with the same formatting share a run and a w:t; a break or a tab has
/// the formatting of the markup it sits in, and shares the run before it
/// only when that has the same; a change of formatting starts a new run; content
/// with a link goes into one w:hyperlink per link, content of a field
/// (PAGE, NUMPAGES) into a w:fldSimple. Refusals of the content wrap
/// ErrContent; an unknown data-ref is a RefError.
pub fn inline(
    h: &ooxml_edit::Handle,
    p: Node,
    before: impl Into<Option<Node>>,
    atoms: &[Atom],
    opt: &Options,
) -> std::result::Result<Content, gostd::Error> {
    let before = before.into();
    for a in atoms {
        let id = &a.fmt.character_style;
        if id.ok
            && !opt
                .character_style
                .as_ref()
                .is_some_and(|known| known(&id.v))
        {
            return Err(character_style_err(&id.v));
        }
    }
    let mut b = Builder::new(h, p, opt);
    for wrapped in atoms.chunk_by(|a, b| a.link == b.link && a.field == b.field) {
        b.wrapper(before, wrapped)?;
    }
    Ok(b.out)
}

/// Hyperlink places a new, empty w:hyperlink to href in container (an
/// element h's region holds) before its child before (nil: at its end)
/// and returns it, as Inline writes the hyperlink of linked content (the
/// link's relationship from opt.Link, its fragment from opt.LinkAnchor),
/// for existing content to move into.
pub fn hyperlink(
    h: &ooxml_edit::Handle,
    container: Node,
    before: impl Into<Option<Node>>,
    href: &str,
    opt: &Options,
) -> std::result::Result<Node, gostd::Error> {
    Builder::new(h, container, opt).hyperlink(container, before.into(), href)
}

/// relID is the qualified name of the relationship id attribute on e: r:id
/// with the prefix the part binds to the relationships namespace.
pub(crate) fn rel_id(e: Node) -> String {
    for uri in ooxml_edit::REL.uris {
        if let Some(p) = e.lookup_namespace(uri)
            && !p.is_empty()
        {
            return format!("{p}:id");
        }
    }
    "r:id".to_string()
}

/// CurrentRun is the run new content goes on in: its formatting and the
/// seed its properties started from.
struct CurrentRun {
    node: Node,
    fmt: Fmt,
    seed: Option<Rc<RunSeed>>,
}

/// same_seed reports whether a and b are one seed, or both none.
fn same_seed(a: &Option<Rc<RunSeed>>, b: &Option<Rc<RunSeed>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl<'a> Builder<'a> {
    /// new returns the builder of paragraph p's content.
    pub(crate) fn new(h: &'a ooxml_edit::Handle, p: Node, opt: &'a Options) -> Builder<'a> {
        Builder {
            h,
            p,
            opt,
            out: Content::default(),
            moved: HashSet::new(),
            kept: HashSet::new(),
        }
    }

    /// elem parses frag (one element, w and r prefixes) as a detached element
    /// for placement under at.
    pub(crate) fn elem(&self, at: Node, frag: &str) -> std::result::Result<Node, gostd::Error> {
        one_node(
            Ok(self.h.workspace().parse(at, frag.as_bytes(), ns_w())?),
            "build: a fragment did not parse as one element",
        )
    }

    /// place places n in container before at, noting it as the paragraph's
    /// content when container is the paragraph.
    fn place(
        &mut self,
        container: Node,
        at: Option<Node>,
        n: Node,
    ) -> std::result::Result<(), gostd::Error> {
        self.h.place_at(container, n, at)?;
        if container == self.p {
            self.out.nodes.push(n);
        }
        Ok(())
    }

    /// wrapper places atoms, which share a link and a field, in their wrapper
    /// elements (none, a hyperlink, a simple field, or both) before before.
    pub(crate) fn wrapper(
        &mut self,
        before: Option<Node>,
        atoms: &[Atom],
    ) -> std::result::Result<(), gostd::Error> {
        let (mut container, mut at) = (self.p, before);
        let Some(Atom { link, field, .. }) = atoms.first() else {
            return Ok(());
        };
        if link.ok {
            container = self.hyperlink(container, at, &link.v)?;
            at = None;
        }
        if field.ok {
            let instr = gostd::strings::trim_space(&field.v);
            if instr != "PAGE" && instr != "NUMPAGES" {
                return Err(content_err("only PAGE and NUMPAGES fields can be written"));
            }
            if self.opt.complex_fields {
                return self.complex_field(container, at, instr, atoms);
            }
            let fs = self.elem(container, "<w:fldSimple/>")?;
            self.place(container, at, fs)?;
            // No w:dirty: a dirty field makes Word ask to update fields that
            // "may refer to other files" on open; PAGE and NUMPAGES are
            // refreshed at layout anyway, and the result run caches "1".
            self.h.set_node_attr(fs, &wq(fs, "instr"), &field.v)?;
            container = fs;
            at = None;
        }
        let group = self.runs(container, at, atoms)?;
        if container == self.p {
            self.out.nodes.extend_from_slice(&group);
        }
        self.out.groups.extend(
            group
                .split(|n| self.kept.contains(n))
                .filter(|g| !g.is_empty())
                .map(<[Node]>::to_vec),
        );
        Ok(())
    }

    /// hyperlink places a new w:hyperlink to href in container before at and
    /// returns it: an r:id naming the relationship to the target (Link), and
    /// a w:anchor when LinkAnchor splits a fragment off (none and no r:id for
    /// an internal link).
    pub(crate) fn hyperlink(
        &mut self,
        container: Node,
        at: Option<Node>,
        href: &str,
    ) -> std::result::Result<Node, gostd::Error> {
        let opt = self.opt;
        let Some(link) = &opt.link else {
            return Err(content_err("links cannot be written here"));
        };
        let (mut target, mut anchor) = self.split_link(href);
        if !docx_html::safe_url(href) && !opt.own_link.as_ref().is_some_and(|own| own(&target)) {
            (target, anchor) = self.split_link("#");
        }
        let rid = if target.is_empty() {
            String::new()
        } else {
            link(&target)?
        };
        let hl = self.elem(container, "<w:hyperlink/>")?;
        self.place(container, at, hl)?;
        if !rid.is_empty() {
            self.h.set_node_attr(hl, &rel_id(hl), &rid)?;
        }
        if !anchor.is_empty() {
            self.h.set_node_attr(hl, &wq(hl, "anchor"), &anchor)?;
        }
        Ok(hl)
    }

    /// splitLink splits href into its relationship target and w:anchor with
    /// Options.LinkAnchor (the href whole without one).
    pub(crate) fn split_link(&self, href: &str) -> (String, String) {
        match &self.opt.link_anchor {
            Some(split) => split(href),
            None => (href.to_string(), String::new()),
        }
    }

    /// ensure returns the run content of formatting f goes in: cur when it
    /// has that formatting and seed, else a new one in container before at,
    /// its properties started from seed's run when there is one.
    fn ensure(
        &self,
        cur: &mut Option<CurrentRun>,
        placed: &mut Vec<Node>,
        container: Node,
        at: Option<Node>,
        f: &Fmt,
        seed: &Option<Rc<RunSeed>>,
    ) -> std::result::Result<Node, gostd::Error> {
        if let Some(run) = cur
            && run.fmt == *f
            && same_seed(&run.seed, seed)
        {
            return Ok(run.node);
        }
        let r = self.elem(container, "<w:r/>")?;
        self.h.place_at(container, r, at)?;
        match seed {
            Some(seed) => self.seeded_properties(r, f, seed)?,
            None => run_properties(self.h, r, f)?,
        }
        *cur = Some(CurrentRun {
            node: r,
            fmt: f.clone(),
            seed: seed.clone(),
        });
        placed.push(r);
        Ok(r)
    }

    /// runs places atoms as runs and equations in container before at and
    /// returns them in order.
    pub(crate) fn runs(
        &mut self,
        container: Node,
        at: Option<Node>,
        atoms: &[Atom],
    ) -> std::result::Result<Vec<Node>, gostd::Error> {
        let mut placed = Vec::new();
        let mut run = None;
        let alike = |a: &Atom, b: &Atom| {
            a.kind == AtomKind::AtomChar
                && b.kind == AtomKind::AtomChar
                && a.fmt == b.fmt
                && same_seed(&a.seed, &b.seed)
        };
        for same in atoms.chunk_by(alike) {
            let a = &same[0];
            match a.kind {
                AtomKind::AtomChar => {
                    let text: String = same.iter().map(|a| a.text.as_str()).collect();
                    let r = self.ensure(&mut run, &mut placed, container, at, &a.fmt, &a.seed)?;
                    self.add_text(r, &text)?;
                }
                AtomKind::AtomBr => {
                    // A break, like a tab, has the formatting of the markup it
                    // sits in (ruling R1): it shares the run before it only
                    // when that run has the same formatting.
                    let r = self.ensure(&mut run, &mut placed, container, at, &a.fmt, &a.seed)?;
                    let t = a.br.dialect_type();
                    if t.ok {
                        self.add(r, &format!(r#"<w:br w:type="{}"/>"#, t.v))?;
                    } else {
                        self.add(r, "<w:br/>")?;
                    }
                }
                AtomKind::AtomTab => {
                    let r = self.ensure(&mut run, &mut placed, container, at, &a.fmt, &a.seed)?;
                    self.add(r, "<w:tab/>")?;
                }
                AtomKind::AtomEquation => {
                    let eq = self.equation(container, a)?;
                    self.h.place_at(container, eq, at)?;
                    placed.push(eq);
                    run = None;
                }
                AtomKind::AtomOpaque => {
                    placed.extend(self.placeholder(container, at, a)?);
                    run = None;
                }
                AtomKind::AtomImage => {
                    let Some(image) = &self.opt.image else {
                        return Err(unsupported("img"));
                    };
                    let pic = image(&object_of(a).src)?;
                    let (cx, cy) = extent(a, &pic)?;
                    // A picture is a run of its own, with the run formatting
                    // the HTML gives it.
                    run = None;
                    let r = self.ensure(&mut run, &mut placed, container, at, &a.fmt, &None)?;
                    self.add(r, &drawing(a, &pic, cx, cy))?;
                    run = None;
                }
                AtomKind::AtomNote => {
                    let reference = self.note(container, a)?;
                    self.h.place_at(container, reference, at)?;
                    placed.push(reference);
                    run = None;
                }
                AtomKind::AtomMilestone => {
                    return Err(content_err(
                        "comment markers are not content: comments are separate operations",
                    ));
                }
            }
        }
        Ok(placed)
    }

    /// complexField places a field as its complex field runs in container
    /// before at: begin (not dirty: see wrapper), the instruction,
    /// separate, the result's runs, end. They are one group, as the runs a
    /// tracked insertion holds.
    pub(crate) fn complex_field(
        &mut self,
        container: Node,
        at: Option<Node>,
        instr: &str,
        atoms: &[Atom],
    ) -> std::result::Result<(), gostd::Error> {
        let mut group = Vec::new();
        let instr = format!(
            r#"<w:instrText xml:space="preserve"> {} </w:instrText>"#,
            escaped(instr)
        );
        for frag in [
            r#"<w:fldChar w:fldCharType="begin"/>"#,
            &instr,
            r#"<w:fldChar w:fldCharType="separate"/>"#,
        ] {
            group.push(self.field_run(container, at, frag)?);
        }
        let result = self.runs(container, at, atoms)?;
        if container == self.p {
            self.out.nodes.extend_from_slice(&result);
        }
        group.extend(result);
        group.push(self.field_run(container, at, r#"<w:fldChar w:fldCharType="end"/>"#)?);
        self.out.groups.push(group);
        Ok(())
    }

    /// field_run places a run holding frag, a piece of a complex field, in
    /// container before at and returns it.
    fn field_run(
        &mut self,
        container: Node,
        at: Option<Node>,
        frag: &str,
    ) -> std::result::Result<Node, gostd::Error> {
        let r = self.elem(container, &format!("<w:r>{frag}</w:r>"))?;
        self.place(container, at, r)?;
        Ok(r)
    }
}

/// escaped is text escaped for element content (tree.EscapeText).
pub(crate) fn escaped(text: &str) -> String {
    String::from_utf8_lossy(&ooxml_tree::escape_text(text)).into_owned()
}

/// textElement is a w:t holding text, with xml:space="preserve" when
/// whitespace at its ends or a run of spaces inside would otherwise be
/// open to collapsing.
pub(crate) fn text_element(text: &str) -> String {
    let esc = escaped(text);
    if text.starts_with(' ') || text.ends_with(' ') || text.contains("  ") {
        return format!(r#"<w:t xml:space="preserve">{esc}</w:t>"#);
    }
    format!("<w:t>{esc}</w:t>")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use docx_html::{Opt, ParaAttrs};

    pub(crate) const DOC: &str = concat!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
        r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
        r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body>"#,
        r#"<w:p><w:r><w:t>old</w:t></w:r><m:oMath><m:r><w:rPr><w:sz w:val="30"/></w:rPr><m:t>y</m:t></m:r></m:oMath></w:p>"#,
        r#"</w:body></w:document>"#
    );

    /// fixture_of returns a region over a private copy of src's body, a new
    /// empty paragraph placed at its end, and the existing paragraph.
    pub(crate) fn fixture_of(src: &str) -> (Rc<ooxml_edit::Handle>, Node, Node) {
        let body = ooxml_tree::parse(src.as_bytes())
            .unwrap()
            .root()
            .unwrap()
            .elements()[0];
        let h = ooxml_edit::private(&docx_edit::format(), body);
        let p = h.workspace().parse(body, b"<w:p/>", ns_w()).unwrap()[0];
        h.place_at(body, p, None).unwrap();
        (h, p, body.elements()[0])
    }

    /// bytes is n as text.
    pub(crate) fn bytes(n: Node) -> String {
        String::from_utf8(n.bytes().to_vec()).unwrap()
    }

    /// atoms are the inline atoms of the content s of one paragraph.
    pub(crate) fn atoms(s: &str) -> Vec<Atom> {
        let items =
            docx_html::parse_fragment(&format!("<p>{s}</p>"), Some(&docx_math::la_te_x_to_omml))
                .unwrap();
        paragraph_atoms(&items).unwrap()
    }

    /// linked are options whose links all have the id rId7.
    fn linked() -> Options {
        Options {
            link: Some(Rc::new(|_: &str| Ok("rId7".to_string()))),
            ..Default::default()
        }
    }

    #[test]
    fn text_that_could_collapse_is_preserved() {
        assert_eq!(text_element("a b"), "<w:t>a b</w:t>");
        for s in [" a", "a ", "a  b"] {
            assert_eq!(
                text_element(s),
                format!(r#"<w:t xml:space="preserve">{s}</w:t>"#)
            );
        }
    }

    /// Run properties go in the schema's declaration order whatever order
    /// the HTML nests them in.
    #[test]
    fn run_property_order() {
        let (h, p, _) = fixture_of(DOC);
        let html = r#"<span style="font-family:Arial;font-size:12pt;color:#00ff00"><sup><u><i><b><mark data-highlight="cyan">x</mark></b></i></u></sup></span>"#;
        inline(&h, p, None, &atoms(html), &Options::default()).unwrap();
        let want = r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:b/><w:i/><w:strike w:val="0"/><w:color w:val="00FF00"/><w:sz w:val="24"/><w:highlight w:val="cyan"/><w:u w:val="single"/><w:vertAlign w:val="superscript"/></w:rPr><w:t>x</w:t></w:r></w:p>"#;
        assert_eq!(bytes(p), want);
    }

    /// Characters with one formatting share a run, breaks and tabs share
    /// the run before them when formatted alike, an equation ends a run,
    /// and a link's content is its own group.
    #[test]
    fn runs_and_groups() {
        let (h, p, _) = fixture_of(DOC);
        let c = inline(
            &h,
            p,
            None,
            &atoms(r#"a  b<br/>c<b>d&#9;</b><equation display="inline">x</equation>e"#),
            &linked(),
        )
        .unwrap();
        let got = bytes(p);
        for want in [
            r#"<w:r><w:t xml:space="preserve">a  b</w:t><w:br/><w:t>c</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>d</w:t><w:tab/></w:r><m:oMath"#,
            "</m:oMath><w:r><w:t>e</w:t></w:r>",
        ] {
            assert!(got.contains(want), "no {want} in {got}");
        }
        assert_eq!(
            (c.groups.len(), c.groups[0].len(), c.nodes.len()),
            (1, 4, 4)
        );

        let (h, p, _) = fixture_of(DOC);
        let c = inline(
            &h,
            p,
            None,
            &atoms(r#"<a href="https://e.com">l<b>k</b></a>"#),
            &linked(),
        )
        .unwrap();
        assert!(bytes(p).starts_with(r#"<w:p><w:hyperlink r:id="rId7"><w:r><w:t>l</w:t></w:r>"#));
        assert_eq!((c.groups.len(), c.nodes.len()), (1, 1));
        assert_eq!(c.groups[0][0].parent(), Some(c.nodes[0]));
    }

    /// A tab or a break takes the formatting of the markup it sits in,
    /// never that of the text before it (ruling R1).
    #[test]
    fn atom_format() {
        const TAB: &str = r#"<span data-tab="true">&#9;</span>"#;
        for (html, want) in [
            (
                format!("<b>How</b><i>{TAB}</i>2"),
                r#"<w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:tab/></w:r><w:r><w:t>2</w:t></w:r>"#,
            ),
            (
                format!("<b>How</b>{TAB}2"),
                r#"<w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t></w:r><w:r><w:tab/><w:t>2</w:t></w:r>"#,
            ),
            (
                format!("<b>How{TAB}</b>2"),
                r#"<w:r><w:rPr><w:b/></w:rPr><w:t>How</w:t><w:tab/></w:r><w:r><w:t>2</w:t></w:r>"#,
            ),
            (
                "a<i><br/></i>b".into(),
                r#"<w:r><w:t>a</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:br/></w:r><w:r><w:t>b</w:t></w:r>"#,
            ),
            (
                "<i>a</i><br/>b".into(),
                r#"<w:r><w:rPr><w:i/></w:rPr><w:t>a</w:t></w:r><w:r><w:br/><w:t>b</w:t></w:r>"#,
            ),
            (
                format!(r#"<a href="https://e.com"><b>k</b>{TAB}</a>2"#),
                r#"<w:hyperlink r:id="rId7"><w:r><w:rPr><w:b/></w:rPr><w:t>k</w:t></w:r><w:r><w:tab/></w:r></w:hyperlink><w:r><w:t>2</w:t></w:r>"#,
            ),
            (
                format!(r#"<a href="https://e.com"><b>k</b></a>{TAB}2"#),
                r#"<w:hyperlink r:id="rId7"><w:r><w:rPr><w:b/></w:rPr><w:t>k</w:t></w:r></w:hyperlink><w:r><w:tab/><w:t>2</w:t></w:r>"#,
            ),
        ] {
            let (h, p, _) = fixture_of(DOC);
            inline(&h, p, None, &atoms(&html), &linked()).unwrap();
            assert_eq!(bytes(p), format!("<w:p>{want}</w:p>"), "{html}");
        }
    }

    /// New page fields carry no w:dirty (Word would ask to update fields on
    /// open) and cache a result, as w:fldSimple and as complex field runs.
    #[test]
    fn fields_are_not_dirty() {
        for complex_fields in [false, true] {
            let (h, p, _) = fixture_of(DOC);
            let items = docx_html::parse_fragment(
                "<p>Page <page-number/> of <page-count/></p>",
                Some(&docx_math::la_te_x_to_omml),
            )
            .unwrap();
            let paras = paragraphs(&items).unwrap();
            inline(
                &h,
                p,
                None,
                &paras[0].atoms,
                &Options {
                    complex_fields,
                    ..Default::default()
                },
            )
            .unwrap();
            let got = bytes(p);
            assert!(
                !got.contains("dirty") && got.matches("<w:t>1</w:t>").count() == 2,
                "{got}"
            );
        }
    }

    /// Style from the tag or class, CSS in schema order.
    #[test]
    fn paragraph_properties() {
        let (h, p, _) = fixture_of(DOC);
        let some = |v: &str| Opt {
            v: v.to_string(),
            ok: true,
        };
        let a = ParaAttrs {
            tag: "p".into(),
            class: some("Quote"),
            css: some("text-align:center;margin-top:6pt;margin-left:12pt"),
            ..Default::default()
        };
        properties(&h, p, &a).unwrap();
        let want = r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:spacing w:before="120"/><w:ind w:left="240"/><w:jc w:val="center"/></w:pPr></w:p>"#;
        assert_eq!(bytes(p), want);
        assert_eq!(
            style_of(&ParaAttrs {
                tag: "h2".into(),
                ..Default::default()
            }),
            "Heading2"
        );
    }
}
