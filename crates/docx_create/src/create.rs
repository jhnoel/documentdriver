use crate::*;
use docx_build::{
    AttributeError, Block, ElementError, InNoteError, Lists, NoteError, Options, Para,
};
use docx_edit::{Workspace, w};
use docx_html::{Atom, AtomKind, AtomObject, ParaAttrs};
use docx_model::{child_w, is_w};
use gostd::fmt::q;
use ooxml_edit::Handle;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Error is a refusal of the input: a contract error code and the path of
/// what is at fault ("html", "html<table>", "html@class").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Error {
    pub code: String,
    pub path: String,
    pub msg: String,
    /// What to write instead, "" for nothing to say.
    pub hint: &'static str,
}

impl gostd::ErrorValue for Error {
    fn message(&self) -> String {
        self.msg.clone()
    }
}

/// refuse returns an invalid-operation error for path with a formatted message.
pub(crate) fn refuse(path: &str, msg: impl Into<String>) -> gostd::Error {
    gostd::Error::of(Error {
        code: "invalid_operation".into(),
        path: path.into(),
        msg: msg.into(),
        hint: "",
    })
}

/// Errors are several refusals of the input, in document order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Errors(pub Vec<Error>);

impl gostd::ErrorValue for Errors {
    fn message(&self) -> String {
        let parts: Vec<_> = self.0.iter().map(|e| e.msg.as_str()).collect();
        parts.join("; ")
    }
}

/// withRefusals is refusal err of input together with every other style
/// property and attribute create refuses in it, so that one answer
/// names them all; err itself when it is not a refusal or the only one.
fn with_refusals(input: &str, err: gostd::Error) -> gostd::Error {
    let refused = err.with_as(Error::clone);
    let Some(first) = refused.filter(|e| e.code == "invalid_operation") else {
        return err;
    };
    let mut all: Vec<Error> = Vec::new();
    for r in docx_html::style_refusals(input, &docx_build::check_table_css) {
        let refused = if r.find::<AttributeError>().is_some() {
            content_refusal(r)
        } else {
            html_refusal(&r)
        };
        all.extend(refused.with_as(Error::clone));
    }
    // The first refusal names the note it is in, if any, first.
    if !all.iter().any(|e| first.msg.ends_with(&e.msg)) {
        all.push(first);
    }
    if all.len() == 1 {
        return err;
    }
    gostd::Error::of(Errors(all))
}

/// Build returns the package bytes of a new document whose body is the
/// document HTML input. The same input gives the same bytes.
/// Every style property and attribute it refuses is reported at once
/// (Errors).
pub fn build(input: &str) -> std::result::Result<Vec<u8>, gostd::Error> {
    build_at(input, None)
}

/// Written counts what a new document's body holds: its paragraphs, those
/// in table cells included, its tables, nested ones included, and its
/// pictures.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub paragraphs: i64,
    pub tables: i64,
    pub pictures: i64,
}

impl Written {
    /// of counts what the body of d holds.
    pub fn of(d: &docx_model::Document) -> Written {
        let mut w = Written::default();
        if let Some(body) = d.xml.body() {
            w.count(body);
        }
        w
    }

    /// count counts what body holds.
    fn count(&mut self, body: Node) {
        body.walk(&mut |n| {
            if is_w(n, "p") {
                self.paragraphs += 1;
            } else if is_w(n, "tbl") {
                self.tables += 1;
            } else if is_w(n, "drawing") {
                self.pictures += 1;
                return false;
            }
            true
        });
    }
}

/// BuildCounted is Build with what the document holds.
pub fn build_counted(input: &str) -> std::result::Result<(Vec<u8>, Written), gostd::Error> {
    let mut w = Written::default();
    match build_first(input, &mut w, None) {
        Ok(out) => Ok((out, w)),
        Err(err) => Err(with_refusals(input, err)),
    }
}

/// BuildAt is Build that calls mark (when not nil) where it holds the most
/// (the lowered paragraphs; the filled package; the gate's check), for the
/// memory budget (laws.WithinMemory).
pub fn build_at(
    input: &str,
    mark: Option<&mut dyn FnMut(&str)>,
) -> std::result::Result<Vec<u8>, gostd::Error> {
    build_first(input, &mut Written::default(), mark).map_err(|err| with_refusals(input, err))
}

/// build_first is BuildAt stopping at the first refusal, counting what it
/// writes in w.
fn build_first(
    input: &str,
    w: &mut Written,
    mark: Option<&mut dyn FnMut(&str)>,
) -> std::result::Result<Vec<u8>, gostd::Error> {
    let mut mark = mark;
    let mut mark = move |at: &str| {
        if let Some(mark) = &mut mark {
            mark(at);
        }
    };
    let msg = cli::char_fault("html", input);
    if !msg.is_empty() {
        return Err(refuse("html", msg));
    }
    let (sections, notes) =
        docx_html::parse_document_notes(input, Some(&docx_math::la_te_x_to_omml))
            .map_err(|err| html_refusal(&err))?;
    mark("create parsed");
    let read = lower_notes(&notes)?;
    drop(notes);
    let mut secs = Vec::with_capacity(sections.len());
    for sec in sections {
        if let Some(err) = &sec.body_err {
            return Err(html_refusal(err));
        }
        let mut s = Section {
            title: sec.title_page,
            blocks: lower_blocks(&sec.body)?,
            stories: Vec::new(),
        };
        for slot in sec.slots {
            if let Some(err) = &slot.err {
                let path = if slot.scope == "ftr" {
                    "html<footer>"
                } else {
                    "html<header>"
                };
                return Err(refuse(path, err.to_string()));
            }
            s.stories.push(Story {
                blocks: lower_blocks(&slot.items)?,
                scope: slot.scope,
                kind: slot.kind,
            });
        }
        secs.push(s);
    }
    mark("create lowered");
    let mut lists = plan_lists(&secs)?;
    if secs.iter().all(|s| s.blocks.is_empty()) {
        return Err(refuse(
            "html",
            "create html produced no content: it needs at least one paragraph",
        ));
    }
    let out = fill(&template()?, input, secs, &mut lists, &read, w, &mut mark)?;
    if let Err(err) = docx_integrity::gate_created_at(&out, Some(&mut mark)) {
        return Err(gostd::Error::of(Error {
            code: "invalid_output".into(),
            path: "html".into(),
            msg: err.to_string(),
            hint: "",
        }));
    }
    Ok(out)
}

/// lower_blocks is the blocks of a body's or a story's items, their
/// styles checked.
fn lower_blocks(items: &[docx_html::Item]) -> std::result::Result<Vec<Block>, gostd::Error> {
    let blocks = docx_build::blocks(items).map_err(content_refusal)?;
    check_styles(&blocks)?;
    Ok(blocks)
}

/// planLists plans the numbering of the sections' lists (build.Lists.Plan):
/// the body, every section's in order, is one story, and each header and
/// footer is one. A list attribute it cannot build is refused at the
/// attribute.
pub(crate) fn plan_lists(secs: &[Section]) -> std::result::Result<docx_build::Lists, gostd::Error> {
    // The body's list paragraphs, then each story's that has any.
    let mut stories = vec![Vec::new()];
    for s in secs {
        docx_build::list_paragraphs(&mut stories[0], &s.blocks);
        for st in &s.stories {
            let mut ps = Vec::new();
            docx_build::list_paragraphs(&mut ps, &st.blocks);
            if !ps.is_empty() {
                stories.push(ps);
            }
        }
    }
    let mut lists = Lists::default();
    lists.plan(&stories).map_err(content_refusal)?;
    Ok(lists)
}

/// section is one section of the input: its title-page flag, its body
/// blocks and its headers and footers.
#[derive(Clone, Default)]
pub(crate) struct Section {
    pub(crate) title: bool,
    pub(crate) blocks: Vec<docx_build::Block>,
    pub(crate) stories: Vec<Story>,
}

/// story is a header or footer of a section.
#[derive(Clone, Default)]
pub(crate) struct Story {
    pub(crate) scope: String,
    pub(crate) kind: String,
    pub(crate) blocks: Vec<docx_build::Block>,
}

/// templateCharacterStyle reports which character styles stylesXML provides.
pub(crate) fn template_character_style(id: &str) -> bool {
    id == "Hyperlink" || id == "DefaultParagraphFont"
}

/// checkStyles refuses a class naming no style of the template, in
/// paragraphs and table cells alike.
pub(crate) fn check_styles(blocks: &[docx_build::Block]) -> std::result::Result<(), gostd::Error> {
    for b in blocks {
        if let Some(t) = &b.table {
            for c in t.rows.iter().flat_map(|r| &r.cells) {
                check_styles(&c.blocks)?;
            }
        } else if let Some(p) = &b.para
            && p.attrs.class.ok
            && !TEMPLATE_STYLES.contains(&&p.attrs.class.v[..])
        {
            return Err(unknown_style(&p.attrs));
        }
    }
    Ok(())
}

/// unknown_style refuses a paragraph's class (or data-style), which names
/// no style.
pub(crate) fn unknown_style(a: &ParaAttrs) -> gostd::Error {
    let attr = a.style_attr();
    refuse(
        &format!("html@{attr}"),
        format!(
            "{attr} {} names no paragraph style of a new document",
            q(&a.class.v)
        ),
    )
}

/// htmlRefusal maps a refusal of the HTML front end to the input's: an
/// attribute's value at html@<attribute> (html.AttrError), as an
/// operation's html field reports it.
pub(crate) fn html_refusal(err: &gostd::Error) -> gostd::Error {
    if err.find::<docx_html::ImageSourceError>().is_some() {
        return refuse("html<img>", err.to_string());
    }
    let path = docx_html::fault_path(err, "html");
    let hint = match path.as_deref() {
        Some("html<header>") => {
            "move it there, or leave it out and give create a plan with header.set at section:1"
        }
        Some("html<footer>") => {
            "move it there, or leave it out and give create a plan with footer.set at section:1"
        }
        _ => "",
    };
    if let Some(path) = path.as_deref().filter(|_| !hint.is_empty()) {
        return gostd::Error::of(Error {
            code: "invalid_operation".into(),
            path: path.into(),
            msg: err.to_string(),
            hint,
        });
    }
    refuse(path.as_deref().unwrap_or("html"), err.to_string())
}

/// contentRefusal maps a refusal of the build lowering to the input's.
pub(crate) fn content_refusal(err: gostd::Error) -> gostd::Error {
    if err.find::<NoteError>().is_some() || err.find::<InNoteError>().is_some() {
        return note_refusal(err);
    }
    if let Some(path) = err.with_as(|el: &ElementError| format!("html<{}>", el.element)) {
        return refuse(&path, err.to_string());
    }
    if let Some(path) = err.with_as(|at: &AttributeError| format!("html@{}", at.path())) {
        return refuse(&path, err.to_string());
    }
    if err.is(&docx_build::err_content()) {
        return refuse("html", err.to_string());
    }
    err
}

/// fill places the sections in the template's body, their lists numbered
/// as lists planned, and returns the package: each section's paragraphs, a copy of the template's section
/// properties ending every section but the last (on its last paragraph,
/// an empty one when it has none), its headers and footers as new parts
/// referenced from its section properties, w:titlePg for a first-page
/// section, the document's even and odd headers when a story is even, and
/// read's notes (read) where their references stand. It counts the body in
/// written.
pub(crate) fn fill(
    tpl: &[u8],
    input: &str,
    secs: Vec<Section>,
    lists: &mut Lists,
    read: &Rc<docx_build::ReadNotes>,
    written: &mut Written,
    mark: &mut dyn FnMut(&str),
) -> std::result::Result<Vec<u8>, gostd::Error> {
    let pkg = opc::open_bytes(tpl, opc::default_limits())?;
    let ws = docx_edit::new(
        &pkg,
        docx_edit::Options {
            source: gostd::hash::sha256(input.as_bytes()),
        },
    )?;
    let part = ws.document_part();
    let body = docx_model::XML {
        doc: ws.tree(part)?,
    }
    .body()
    .ok_or_else(|| gostd::errors::new("create: the template has no body"))?;
    let last_sect = child_w(body, "sectPr")
        .ok_or_else(|| gostd::errors::new("create: the template has no section properties"))?;
    let h = ws.core().story(part, "create", body);
    lists.new = Some(docx_build::new_list_in(&ws));
    let mut even = false;
    let pics = new_media(&ws);
    let styles_ws = ws.clone();
    let styles = Rc::new(move |kind| add_note_styles(&styles_ws, kind));
    let notes = docx_build::new_notes(
        &ws,
        &docx_build::NoteOptions {
            styles: Some(styles),
            ..Default::default()
        },
    );
    let read_note = read.writer(&notes);
    let opt = Options {
        note: Some(Rc::new(move |kind, body| notes.add(kind, body))),
        read_note: Some(read_note),
        ..part_options(&ws, part, &pics)
    };
    let count = secs.len();
    for (i, sec) in secs.into_iter().enumerate() {
        let half = sec.blocks.len() / 2;
        let need_last = i + 1 < count || !sec.blocks.is_empty();
        let last = place_blocks(
            &h,
            body,
            Some(last_sect),
            sec.blocks,
            lists,
            &opt,
            need_last,
            &mut |j| {
                if i == count / 2 && j == half {
                    mark("create placing"); // half placed, half to place
                }
            },
        )?;
        let mut sect = last_sect;
        if i + 1 < count {
            let cp = h.workspace().copy(last_sect)?;
            let ppr = h.ensure_in(last, &w("pPr"))?;
            h.place_new(ppr, cp)?;
            sect = cp;
        }
        if sec.title {
            h.ensure_in(sect, &w("titlePg"))?;
        }
        for st in sec.stories {
            even |= st.kind == "even";
            add_story(&ws, &h, sect, st, lists, &pics)?;
        }
    }
    if even {
        even_and_odd(&ws)?;
    }
    read.unreferenced().map_err(note_refusal)?;
    // Finish gives every new paragraph its id.
    ws.finish()?;
    ws.verify()?;
    written.count(body);
    mark("create filled");
    let mut b = Vec::new();
    pkg.write_zip(&mut b)?;
    Ok(b)
}

/// part_options are the settings of content in part: the template's
/// character styles, the part's links and its pictures.
fn part_options(ws: &Rc<Workspace>, part: &str, pics: &Rc<Media>) -> Options {
    Options {
        character_style: Some(Rc::new(template_character_style)),
        link: Some(docx_build::linker(ws, part)),
        link_anchor: Some(docx_build::link_splitter(ws, part)),
        image: Some(pics.in_(part)),
        ..Default::default()
    }
}

/// placeBlocks builds blocks in container before at and returns the last
/// paragraph placed at the top level. With needLast, a container whose
/// blocks are none, or end in a table, gets an empty paragraph after them
/// (a section break rides on a paragraph). Each block's input is dropped
/// once it is in the tree, so the lowered input and the tree it becomes
/// are not held whole at once; progress is called before each block.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_blocks(
    h: &Handle,
    container: Node,
    at: Option<Node>,
    blocks: Vec<Block>,
    lists: &mut Lists,
    opt: &Options,
    need_last: bool,
    progress: &mut dyn FnMut(usize),
) -> std::result::Result<Option<Node>, gostd::Error> {
    let mut last = None;
    for (j, b) in blocks.into_iter().enumerate() {
        progress(j);
        if let Some(t) = b.table {
            let mut para = |h: &Handle, container: Node, at: Option<Node>, p: &Para| {
                place(h, container, at, p, lists, opt).map(|_| ())
            };
            docx_build::place_table(h, container, at, &t, &mut para).map_err(content_refusal)?;
            last = None;
        } else if let Some(p) = b.para {
            last = Some(place(h, container, at, &p, lists, opt)?);
        }
    }
    if last.is_none() && need_last {
        let attrs = ParaAttrs {
            tag: "p".into(),
            ..Default::default()
        };
        last = Some(place(
            h,
            container,
            at,
            &Para {
                attrs,
                atoms: Vec::new(),
            },
            lists,
            opt,
        )?);
    }
    Ok(last)
}

/// place builds one paragraph in container before at.
pub(crate) fn place(
    h: &Handle,
    container: Node,
    at: Option<Node>,
    para: &Para,
    lists: &mut Lists,
    opt: &Options,
) -> std::result::Result<Node, gostd::Error> {
    let p = parse_one(
        h.workspace(),
        container,
        "<w:p/>",
        &[W],
        "create: a new paragraph did not parse",
    )?;
    h.place_at(container, p, at)?;
    docx_build::properties(h, p, &para.attrs).map_err(content_refusal)?;
    lists.apply(h, p, &para.attrs).map_err(content_refusal)?;
    let atoms = fresh(&para.atoms)?;
    docx_build::inline(h, p, None, &atoms, opt).map_err(content_refusal)?;
    Ok(p)
}

/// fresh is a paragraph's atoms as new content: read's markup carries the
/// addresses of the document it was read from, which a new document does
/// not have. An equation's data-ref is dropped (the equation is built from
/// its LaTeX, as table.insert's cells do); a placeholder, content the HTML
/// cannot express, is refused, since there is nothing to copy it from.
pub(crate) fn fresh(atoms: &[Atom]) -> std::result::Result<Vec<Atom>, gostd::Error> {
    let mut atoms = atoms.to_vec();
    for a in &mut atoms {
        if a.kind == AtomKind::AtomOpaque {
            let none = AtomObject::default();
            let obj = a.atom_object.as_deref().unwrap_or(&none);
            return Err(refuse(
                "html",
                format!(
                    "data-ref {} is a placeholder for content of the document read showed it from ({}); a new document cannot copy it: remove the element, or write the content in HTML",
                    obj.ref_,
                    placeholder_kind(obj)
                ),
            ));
        }
        if a.kind == AtomKind::AtomEquation
            && let Some(obj) = a.atom_object.as_ref().filter(|o| !o.ref_.is_empty())
        {
            a.atom_object = Some(Rc::new(AtomObject {
                ref_: String::new(),
                ..(**obj).clone()
            }));
        }
    }
    Ok(atoms)
}

/// placeholderKind names what a placeholder stands for, for a refusal.
pub(crate) fn placeholder_kind(obj: &AtomObject) -> &str {
    if obj.placeholder_kind.is_empty() {
        "an object"
    } else {
        &obj.placeholder_kind
    }
}

/// addStory writes a header or footer as a new part referenced from sect.
pub(crate) fn add_story(
    ws: &Rc<Workspace>,
    h: &Handle,
    sect: Node,
    st: Story,
    lists: &mut Lists,
    pics: &Rc<Media>,
) -> std::result::Result<(), gostd::Error> {
    let (word, rel, ct) = if st.scope == "ftr" {
        (
            "footer",
            ooxml_ctypes::REL_FOOTER,
            ooxml_ctypes::CT_WORDPROCESSINGML_FOOTER,
        )
    } else {
        (
            "header",
            ooxml_ctypes::REL_HEADER,
            ooxml_ctypes::CT_WORDPROCESSINGML_HEADER,
        )
    };
    let name = ws.part_name("word", word, ".xml");
    let empty = format!(
        r#"{XML_DECL}<w:{} xmlns:w="{}" xmlns:r="{}"/>"#,
        st.scope,
        docx_model::NSW,
        ooxml_edit::REL.uris[0]
    );
    let rid = ws.add_part(rel, ct, &name, &empty)?;
    let frag = format!(r#"<w:{word}Reference w:type="{}" r:id="{rid}"/>"#, st.kind);
    let reference = parse_one(
        h.workspace(),
        sect,
        &frag,
        &[W, ("r", ooxml_edit::REL.uris[0])],
        "create: a story reference did not parse",
    )?;
    let at = sect
        .elements_seq()
        .find(|&c| !is_w(c, "headerReference") && !is_w(c, "footerReference"));
    h.place_at(sect, reference, at)?;
    let root = ws
        .tree(&name)?
        .root()
        .ok_or_else(|| gostd::errors::new("create: a new story has no root element"))?;
    let sh = ws.core().story(&name, &format!("create {word}"), root);
    place_blocks(
        &sh,
        root,
        None,
        st.blocks,
        lists,
        &part_options(ws, &name, pics),
        true,
        &mut |_| {},
    )?;
    Ok(())
}

/// evenAndOdd turns the template's even and odd headers on.
pub(crate) fn even_and_odd(ws: &docx_edit::Workspace) -> std::result::Result<(), gostd::Error> {
    let part = "/word/settings.xml";
    let h = ws.core().part(part)?;
    h.ensure_in(ws.tree(part)?.root(), &w("evenAndOddHeaders"))?;
    Ok(())
}

/// addNoteStyles adds the template's note styles of the kind, Word's
/// "footnote text" and "footnote reference" (or the endnote ones), to the
/// new document's styles part: a document gets them with its first note
/// of the kind, as Word adds them.
pub(crate) fn add_note_styles(
    ws: &docx_edit::Workspace,
    kind: docx_build::NoteKind,
) -> std::result::Result<(), gostd::Error> {
    let part = "/word/styles.xml";
    let h = ws.core().part(part)?;
    let root = ws
        .tree(part)?
        .root()
        .ok_or_else(|| gostd::errors::new("create: the styles part has no root element"))?;
    let (text, reference) = note_styles(kind);
    for frag in [text, reference] {
        let style = parse_one(
            ws.core(),
            root,
            &frag,
            &[W],
            "create: a note style did not parse",
        )?;
        h.place_at(root, style, None)?;
    }
    Ok(())
}

/// W is the w prefix of the fragments built here.
const W: (&str, &str) = ("w", docx_model::NSW);

/// parse_one parses frag, with the prefixes ns, as one detached element
/// for placement under at; anything else is an error saying what.
fn parse_one(
    core: &ooxml_edit::Workspace,
    at: Node,
    frag: &str,
    ns: &[(&str, &str)],
    what: &str,
) -> std::result::Result<Node, gostd::Error> {
    let ns: BTreeMap<String, String> = ns
        .iter()
        .map(|(p, uri)| (p.to_string(), uri.to_string()))
        .collect();
    let what = gostd::errors::new(what);
    match core.parse(at, frag.as_bytes(), &ns) {
        Ok(nodes) => match nodes[..] {
            [n] => Ok(n),
            _ => Err(what),
        },
        Err(err) => Err(gostd::errors::join(vec![what.clone(), err]).unwrap_or(what)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The code, path and message of a refusal.
    fn parts(err: gostd::Error) -> (String, String, String) {
        err.with_as(|e: &Error| (e.code.clone(), e.path.clone(), e.msg.clone()))
            .expect("a create::Error")
    }

    /// A refusal of the input at path.
    fn at(path: &str, msg: &str) -> (String, String, String) {
        ("invalid_operation".into(), path.into(), msg.into())
    }

    #[test]
    fn refusals_name_their_place() {
        let el = gostd::Error::of(ElementError {
            element: "img".into(),
            msg: "no image".into(),
        });
        assert_eq!(
            parts(content_refusal(el)),
            at("html<img>", "<img>: no image")
        );
        let own = refuse("html@class", "kept");
        assert_eq!(parts(content_refusal(own)), at("html@class", "kept"));
        let other = content_refusal(gostd::errors::new("plain"));
        assert!(other.find::<Error>().is_none());
    }

    #[test]
    fn note_refusals_name_the_note() {
        let note = gostd::Error::of(NoteError {
            at: "<aside>".into(),
            msg: "no reference".into(),
        });
        assert_eq!(
            parts(content_refusal(note)),
            at("html<aside>", "no reference")
        );
        let err = gostd::Error::of(ElementError {
            element: "img".into(),
            msg: "no image".into(),
        });
        let inner = InNoteError {
            kind: docx_build::NoteKind::EndnoteKind,
            id: "4".into(),
            err,
        };
        assert_eq!(
            parts(content_refusal(gostd::Error::of(inner))),
            at(
                "html<img>",
                "endnote 4 in <aside data-notes>: <img>: no image"
            )
        );
    }

    #[test]
    fn classes_name_template_styles() {
        let block = |class: &str| {
            let mut attrs = ParaAttrs {
                tag: "p".into(),
                ..Default::default()
            };
            attrs.class.ok = true;
            attrs.class.v = class.into();
            Block {
                para: Some(Para {
                    attrs,
                    atoms: Vec::new(),
                }),
                table: None,
            }
        };
        assert!(check_styles(&[block("Quote")]).is_ok());
        let (_, path, msg) = parts(check_styles(&[block("FootnoteText")]).unwrap_err());
        assert_eq!(path, "html@class");
        assert_eq!(
            msg,
            r#"class "FootnoteText" names no paragraph style of a new document"#
        );
        assert!(note_style("FootnoteText") && note_style("EndnoteText") && !note_style("Nope"));
    }

    #[test]
    fn placeholders_are_refused() {
        let obj = AtomObject {
            ref_: "b1/i2".into(),
            ..Default::default()
        };
        let mut a = Atom {
            kind: AtomKind::AtomOpaque,
            atom_object: Some(Rc::new(obj)),
            ..Default::default()
        };
        let (_, path, msg) = parts(fresh(std::slice::from_ref(&a)).err().unwrap());
        assert_eq!(path, "html");
        assert!(msg.starts_with("data-ref b1/i2 is a placeholder for content of the document read showed it from (an object); "), "{msg}");
        a.kind = AtomKind::AtomEquation;
        let out = fresh(&[a]).unwrap();
        assert_eq!(out[0].atom_object.as_ref().unwrap().ref_, "");
    }
}
