use crate::*;
use gostd::{errorf, fmt::q, path, strings};
use ooxml_tree::{Kind, Node};
use pptx_derive::{A16, DML, P14, PML, REL, is};
use pptx_ops_edit::slide_name;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// SlideAdd is slide.add: a new slide part (slideN, numbered as
/// slide.duplicate numbers its copy) made from the layout, holding the
/// layout's placeholders as PowerPoint makes them for a new slide
/// (derive.NewSlidePlaceholders): empty, with no transform, so that they
/// take their position and formatting from the layout. It goes at the
/// end of the slide list and of the last section, or, with To,
/// immediately before or after To and in To's section.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideAdd {
    /// Layout is the layout's address as read lists it (slideLayout2) or
    /// its part name.
    pub layout: String,
    /// To is the slide to place the new slide beside ("" for the end of
    /// the deck); Position is "before" or "after" it.
    pub to: String,
    pub position: String,
    /// Alias is the slide alias the new slide is bound to ("" for none).
    pub alias: String,
}

/// Extension URIs PowerPoint writes the creation ids under (the
/// p14:creationId of a slide, the a16:creationId of an object), as in
/// every PowerPoint 16 slide of the corpus.
pub(crate) const EXT_SLIDE_CREATION_ID: &str = "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}";

pub(crate) const EXT_OBJECT_CREATION_ID: &str = "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}";

/// layoutRef is a layout the presentation's masters list: its part, and
/// the type of the master's relationship to it (transitional or strict).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LayoutRef {
    pub(crate) part: String,
    pub(crate) rel_type: String,
}

impl Tx {
    /// layouts returns the layouts the masters of the presentation's
    /// p:sldMasterIdLst list in their p:sldLayoutIdLst, in order, each once.
    /// A master that cannot be read lists none, as read leaves it out.
    pub(crate) fn layouts(
        &self,
        root: impl Into<Option<Node>>,
        prels: &opc::Rels,
    ) -> Vec<LayoutRef> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for mid in pptx_derive::list_rids(root, "sldMasterIdLst", "sldMasterId") {
            let Some(master) = self.rel_part(prels, &mid, ooxml_ctypes::REL_SLIDE_MASTER) else {
                continue;
            };
            let Ok(mrels) = self.pkg.rels(&master) else {
                continue;
            };
            let Ok(doc) = self.pkg.part(&master).and_then(|pt| pt.tree()) else {
                continue;
            };
            for lid in pptx_derive::list_rids(doc.root(), "sldLayoutIdLst", "sldLayoutId") {
                let Some(layout) = self.rel_part(&mrels, &lid, ooxml_ctypes::REL_SLIDE_LAYOUT)
                else {
                    continue;
                };
                if seen.insert(opc::part_key(&layout)) {
                    let rel_type = mrels.get(&lid).unwrap_or_default().type_;
                    out.push(LayoutRef {
                        part: layout,
                        rel_type,
                    });
                }
            }
        }
        out
    }

    /// relPart returns the part relationship rid of rels targets, when it is
    /// an internal relationship of type want to a part the package has.
    pub(crate) fn rel_part(&self, rels: &opc::Rels, rid: &str, want: &str) -> Option<String> {
        let r = rels.get(rid)?;
        if r.external() || !ooxml_ctypes::is(&r.type_, want) {
            return None;
        }
        rels.target_part(&r).ok().filter(|part| self.pkg.has(part))
    }
}

/// layoutAt resolves the layout field: the listed layout whose part name
/// is arg (with or without the leading slash), or whose address (the
/// part's file name without .xml, as read lists it) or file name is. A
/// name two listed layouts share is ambiguous.
pub(crate) fn layout_at(list: &[LayoutRef], arg: &str) -> gostd::Result<LayoutRef> {
    let mut found = Vec::new();
    let slashed = format!("/{arg}");
    for l in list {
        if strings::equal_fold(&l.part, arg) || strings::equal_fold(&l.part, &slashed) {
            return Ok(l.clone());
        }
        let base = path::base(&l.part);
        if strings::equal_fold(base, arg)
            || strings::equal_fold(base.strip_suffix(".xml").unwrap_or(base), arg)
        {
            found.push(l);
        }
    }
    match found[..] {
        [] => Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "layout",
            "the deck has no slide layout {}",
            q(arg)
        )
        .with_hint(format!(
            "layouts are as `{}` lists them, such as slideLayout2",
            cli::spell("pptx", "read")
        ))
        .into()),
        [l] => Ok(l.clone()),
        _ => {
            let parts: Vec<&str> = found.iter().take(20).map(|l| l.part.as_str()).collect();
            let mut e = cli::err!(
                cli::CODE_AMBIGUOUS,
                "layout",
                "{} layouts are named {arg}; the tool does not choose one",
                found.len()
            )
            .with_hint(format!("name the layout's part: {}", parts.join(", ")));
            e.matches = found.len() as i64;
            Err(e.into())
        }
    }
}

impl Op for SlideAdd {
    /// Name implements Op.
    fn name(&self) -> String {
        "slide.add".into()
    }

    /// apply makes the slide and places it.
    fn apply(&mut self, t: &Rc<Tx>) -> gostd::Result<()> {
        let pres = t.ws.presentation()?;
        let prels = t.pkg.rels(&pres)?;
        let h = t.ws.presentation_region()?;
        let root = h.elem(0);
        let lay = layout_at(&t.layouts(root, &prels), &self.layout)?;
        let ldoc = t.pkg.part(&lay.part)?.tree().map_err(|err| {
            slide_unreadable(
                "layout",
                "the layout is not well formed, so its placeholders cannot be read",
                err.to_string(),
                err,
            )
        })?;
        let (_, has_sections) = section_slides(root, "");
        // The entry of To in the slide list, and in the sections when the
        // deck has them.
        let mut anchor = None;
        let mut secs = Vec::new();
        if !self.to.is_empty() {
            let to = t.slide_at("to", &self.to)?;
            let entry = entry_of(&t.slide_entries(root, &prels), &to, "to")?;
            secs = section_slides(root, &entry.id).0;
            if has_sections && secs.len() != 1 {
                return Err(refuse(
                    "to",
                    "",
                    format!(
                        "the sections (p14:sectionLst) list {} {} times, not once; the tool does not choose the new slide's section",
                        slide_name(&to),
                        secs.len()
                    ),
                ));
            }
            anchor = Some(entry.el);
        }
        let id = next_slide_id(root, "layout")?;
        let name = t.new_slide_name()?;
        let ids = t.ids();
        let data = new_slide_xml(ldoc.root(), &mut || ids.guid()).map_err(|err| {
            refuse(
                "layout",
                "",
                format!("a slide cannot be made from {}: {err}", lay.part),
            )
        })?;
        t.ws.declare_part(opc::CONTENT_TYPES_NAME);
        t.pkg.add_part(
            &name,
            &data,
            ooxml_ctypes::CT_APPLICATION_VND_OPENXMLFORMATS_OFFICEDOCUMENT_PRESENTATIONML_SLIDE_XML,
        )?;
        t.ws.declare_part(&name);
        let srels = t.pkg.rels(&name)?;
        t.ws.declare_part(&srels.name());
        srels.add(&lay.rel_type, &rel_target(&name, &lay.part), false)?;
        let Some(slide_rel) = ooxml_ctypes::rebase(&lay.rel_type, ooxml_ctypes::REL_SLIDE) else {
            return Err(errorf!(
                "layout relationship type {} has no vocabulary",
                q(&lay.rel_type)
            ));
        };
        t.ws.declare_part(&prels.name());
        let rid = prels.add(&slide_rel, &rel_target(&pres, &name), false)?;
        let cw = h.workspace();
        let at = match anchor {
            Some(el) => beside(el, &self.position),
            // A deck with no slide list (a template, an empty deck) gets one
            // where CT_Presentation places it.
            None => ooxml_edit::into(h.ensure_in(root, &pptx_ops_edit::p("sldIdLst"))?),
        };
        insert_entry(cw, &pres, at, &id, &rid)?;
        if has_sections {
            self.section(cw, &pres, root, &secs, &id)?;
        }
        if self.to.is_empty() {
            t.ws.slide_appended(&name);
        } else {
            t.ws.slides_changed();
        }
        t.created_slides.borrow_mut().push(slide_name(&name));
        t.bind_slide(&self.alias, &name);
        Ok(())
    }
}

impl SlideAdd {
    /// section lists the new slide id in its section: beside To's entry
    /// (secs, the one entry the sections have for To), or at the end of the
    /// last section.
    pub(crate) fn section(
        &self,
        cw: &ooxml_edit::Workspace,
        pres: &str,
        root: Node,
        secs: &[Node],
        id: &str,
    ) -> gostd::Result<()> {
        if !self.to.is_empty() {
            return insert_section_entry(cw, pres, beside(secs[0], &self.position), id);
        }
        let mut last = None;
        root.walk(&mut |n| {
            if n.kind() != Kind::ElementNode {
                return false;
            }
            if is(n, P14, "section") && is(n.parent(), P14, "sectionLst") {
                last = Some(n);
                return false;
            }
            true
        });
        let Some(last) = last else {
            return Ok(()); // an empty section list: the slide has no section to join
        };
        let Some(lst) = pptx_derive::child(last, P14, "sldIdLst") else {
            return Err(refuse(
                "layout",
                "",
                "the last section of the deck has no slide list (p14:sldIdLst) to put the new slide in",
            ));
        };
        insert_section_entry(cw, pres, ooxml_edit::into(lst), id)
    }
}

/// insertEntry inserts a new slide list entry, p:sldId with the slide id
/// and relationship id, at p, in the prefixes in scope there.
pub(crate) fn insert_entry(
    cw: &ooxml_edit::Workspace,
    pres: &str,
    p: ooxml_edit::Position,
    id: &str,
    rid: &str,
) -> gostd::Result<()> {
    let c = container(p)?;
    let pfx = c.lookup_namespace(c.space()).unwrap_or_default();
    let (rel, decl) = rel_prefix(c);
    let rid = ooxml_xmlscan::escape_attr(rid, b'"');
    let n = parse_one(
        cw,
        c,
        &format!(
            "<{}{decl} id=\"{id}\" {rel}:id=\"{rid}\"/>",
            qname(pfx, "sldId")
        ),
    )?;
    cw.insert(pres, p, n, &[])
}

/// insertSectionEntry inserts a new p14:sldId with the slide id at p, in
/// a section's slide list.
pub(crate) fn insert_section_entry(
    cw: &ooxml_edit::Workspace,
    pres: &str,
    p: ooxml_edit::Position,
    id: &str,
) -> gostd::Result<()> {
    let c = container(p)?;
    let pfx = c.lookup_namespace(c.space()).unwrap_or_default();
    let n = parse_one(cw, c, &format!("<{} id=\"{id}\"/>", qname(pfx, "sldId")))?;
    cw.insert(pres, p, n, &[])
}

/// container is the element p is a position in; every position made here
/// has one.
fn container(p: ooxml_edit::Position) -> gostd::Result<Node> {
    p.container()
        .ok_or_else(|| errorf!("no list to put the slide list entry in"))
}

/// parseOne parses frag, one element, as content of c.
pub(crate) fn parse_one(cw: &ooxml_edit::Workspace, c: Node, frag: &str) -> gostd::Result<Node> {
    let nodes = cw.parse(c, frag.as_bytes(), &BTreeMap::new())?;
    match nodes[..] {
        [n] => Ok(n),
        _ => Err(errorf!("{} nodes for one slide list entry", nodes.len())),
    }
}

/// relPrefix returns the prefix the relationships namespace has in scope
/// at c, or "r" with the declaration to add when it has none.
pub(crate) fn rel_prefix(c: Node) -> (String, String) {
    match REL
        .iter()
        .find_map(|u| c.lookup_namespace(u).filter(|p| !p.is_empty()))
    {
        Some(p) => (p.into(), String::new()),
        None => ("r".into(), format!(" xmlns:r=\"{}\"", REL[0])),
    }
}

/// qname is local with prefix pfx ("" for the default namespace).
pub(crate) fn qname(pfx: &str, local: &str) -> String {
    if pfx.is_empty() {
        return local.into();
    }
    format!("{pfx}:{local}")
}

impl Tx {
    /// newSlideName returns the part name of a new slide: slideN.xml in the
    /// folder of the deck's first slide (/ppt/slides/ for a deck without
    /// one), N one more than any slide part name in use, targeted or deleted
    /// by the plan (Tx.newNames).
    pub(crate) fn new_slide_name(&self) -> gostd::Result<String> {
        let dir = match self.ws.first_slide() {
            Ok(Some(slide)) => path::dir(&slide) + "/",
            _ => "/ppt/slides/".into(),
        };
        let template = dir + "slide.xml";
        let mut names = self.new_names(std::slice::from_ref(&template))?;
        Ok(names.remove(&opc::part_key(&template)).unwrap_or_default())
    }
}

/// newSlideXML returns the bytes of a new slide made from the layout (a
/// p:sldLayout root), as PowerPoint writes one (derive.NewSlidePlaceholders
/// cites the corpus): an empty group shape tree holding the layout's
/// placeholders, ids from 2, each with an empty p:spPr, its p:ph's type,
/// orient, sz and idx, an a16:creationId and, where it takes text, an
/// empty text body; the slide's p14:creationId; and the master's colour
/// map. The namespaces are those the layout uses (transitional or
/// strict). guid supplies the creation ids.
pub(crate) fn new_slide_xml(
    layout: impl Into<Option<Node>>,
    guid: &mut dyn FnMut() -> String,
) -> gostd::Result<Vec<u8>> {
    use ooxml_xmlscan::escape_attr;
    let layout = layout.into();
    let ns = |fam: &[&'static str]| {
        fam.iter()
            .find(|u| layout.is_some_and(|l| l.lookup_namespace(u).is_some()))
            .copied()
            .unwrap_or(fam[0])
    };
    let mut b = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n");
    b += &format!(
        r#"<p:sld xmlns:a="{}" xmlns:r="{}" xmlns:p="{}">"#,
        ns(DML),
        ns(REL),
        ns(PML)
    );
    b += r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>"#;
    b += r#"<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
    for (id, sp) in (2..).zip(pptx_derive::new_slide_placeholders(layout)) {
        let attr = |n: Option<Node>, name: &str| n.and_then(|n| n.attr(name));
        let lname =
            attr(pptx_derive::path(sp, PML, &["nvSpPr", "cNvPr"]), "name").unwrap_or_default();
        let ph = pptx_derive::path(sp, PML, &["nvSpPr", "nvPr", "ph"]);
        b += &format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{}">"#,
            escape_attr(&placeholder_name(&lname, id), b'"')
        );
        b += &format!(
            r#"<a:extLst><a:ext uri="{EXT_OBJECT_CREATION_ID}"><a16:creationId xmlns:a16="{}" id="{}"/></a:ext></a:extLst></p:cNvPr>"#,
            A16[0],
            guid()
        );
        b += r#"<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph"#;
        for a in ["type", "orient", "sz", "idx"] {
            if let Some(v) = attr(ph, a) {
                b += &format!(r#" {a}="{}""#, escape_attr(&v, b'"'));
            }
        }
        b += "/></p:nvPr></p:nvSpPr><p:spPr/>";
        if pptx_derive::placeholder_has_text(&attr(ph, "type").unwrap_or_default()) {
            b += "<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>";
        }
        b += "</p:sp>";
    }
    b += &format!(
        r#"</p:spTree><p:extLst><p:ext uri="{EXT_SLIDE_CREATION_ID}"><p14:creationId xmlns:p14="{}" val="{}"/></p:ext></p:extLst></p:cSld>"#,
        P14[0],
        creation_value(&guid())
    );
    b += "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>";
    ooxml_tree::parse(b.as_bytes())?;
    Ok(b.into_bytes())
}

/// placeholderName is the name PowerPoint gives a new slide's
/// placeholder with id id copied from the layout's placeholder named
/// name: the name without the number after it, then id - 1 ("Title 1"
/// for id 2). An empty name stays empty.
pub(crate) fn placeholder_name(name: &str, id: i64) -> String {
    let stem = strings::trim_space(strings::trim_right(name, "0123456789"));
    if stem.is_empty() {
        return String::new();
    }
    format!("{stem} {}", id - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_names_are_renumbered() {
        for (name, id, want) in [
            ("Title 1", 2, "Title 1"),
            ("Text Placeholder 12", 4, "Text Placeholder 3"),
            (" 7", 2, ""),
            ("", 3, ""),
            ("Körper", 3, "Körper 2"),
        ] {
            assert_eq!(placeholder_name(name, id), want);
        }
    }

    #[test]
    fn layouts_resolve_by_part_address_or_file_name() {
        let l = |p: &str| LayoutRef {
            part: p.into(),
            rel_type: "t".into(),
        };
        let list = [
            l("/ppt/slideLayouts/slideLayout1.xml"),
            l("/ppt/slideLayouts/slideLayout2.xml"),
            l("/other/slideLayout2.xml"),
        ];
        for arg in [
            "slideLayout1",
            "SLIDELAYOUT1.XML",
            "ppt/slideLayouts/slideLayout1.xml",
            "/ppt/slideLayouts/slideLayout1.xml",
        ] {
            assert_eq!(layout_at(&list, arg).unwrap(), list[0], "{arg}");
        }
        assert_eq!(layout_at(&list, "other/slideLayout2.xml").unwrap(), list[2]);
        let err = layout_at(&list, "slideLayout2").unwrap_err();
        let (matches, hint) = err
            .with_as(|e: &cli::Error| (e.matches, e.hint.clone()))
            .unwrap();
        let want =
            "name the layout's part: /ppt/slideLayouts/slideLayout2.xml, /other/slideLayout2.xml";
        assert_eq!((matches, hint.as_str()), (2, want));
        assert_eq!(
            err.to_string(),
            "ambiguous layout: 2 layouts are named slideLayout2; the tool does not choose one"
        );
        let err = layout_at(&list, "x").unwrap_err().to_string();
        assert_eq!(err, "not_found layout: the deck has no slide layout \"x\"");
    }

    /// A layout's placeholder without p:cNvPr gives an unnamed one.
    #[test]
    fn new_slide_unnamed_placeholder() {
        let layout = format!(
            r#"<p:sldLayout xmlns:p="{}"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp></p:spTree></p:cSld></p:sldLayout>"#,
            PML[0]
        );
        let doc = ooxml_tree::parse(layout.as_bytes()).unwrap();
        let got = new_slide_xml(doc.root(), &mut || {
            "{00000000-0000-4000-8000-000000000001}".into()
        });
        let got = String::from_utf8(got.unwrap()).unwrap();
        assert!(got.contains(r#"<p:cNvPr id="2" name="">"#), "{got}");
        assert!(got.contains(r#"<p:ph type="title"/>"#), "{got}");
    }
}
