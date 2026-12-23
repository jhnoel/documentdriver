use crate::*;
use ooxml_xmlscan::{BOM, Kind, Token};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_doc::{Document, PageEntry};
use vsdx_inherit::Resolver;

/// Decls are namespace declarations by attribute name, each with its raw
/// attribute text.
pub(crate) type Decls = BTreeMap<&'static str, &'static str>;

/// VisitPage walks one page of d in stored order, giving each object
/// to visit as BuildPage would build it, but holding no page tree and
/// no objects: the page part's bytes are the only page-sized hold, and
/// each top-level Shape span is parsed on its own (tree.ParseString),
/// walked with the same walker step BuildPage uses, and dropped with
/// its tree before the next span. No placed map is kept, no
/// linkConnects runs, and offPage adds nothing; the objects a visit
/// sees have no glue (FromGlue, ToGlue, Glued). Duplicate-ID
/// suffixes carry across spans, exactly as in the whole-tree walk.
///
/// visit is called once per object (a group before its children, in
/// paint order); it returns false to stop the walk, in which case
/// VisitPage returns the notes gathered so far and runs no Connects
/// pass. It must not keep the object's node, which goes with its span. A nil visit walks the page and gathers its notes.
///
/// The returned notes are BuildPage's page notes for the page, in
/// order: the page-sheet notes, the walk notes (a shape whose ID does
/// not parse, a layer index with no layer row) in walk order, and
/// after all shapes the Connects notes of connectNotes over the
/// stored IDs an object was built for. o.Checkpoint, when not nil, is
/// called with "shape" after every 1024 top-level shapes have been
/// walked and dropped, and with "notes" after the Connects notes
/// pass. Chunk RM2.
pub fn visit_page(
    d: Option<&Rc<Document>>,
    r: &Rc<Resolver>,
    e: Option<&PageEntry>,
    o: &Options,
    visit: Option<&mut dyn FnMut(&Object) -> bool>,
) -> Result<Vec<vsdx_doc::Note>, gostd::Error> {
    let Some(d) = d else {
        gostd::bail!("vsdx: no document");
    };
    let Some(e) = e else {
        gostd::bail!("vsdx: no page");
    };
    let mut every = |_: &Object| true;
    let src = d.page_bytes(Some(e))?;
    let p = Page::default();
    page_facts(&p, d, r, e);
    let mut w = Walker::new(&p, d, r, &e.part, e.page_sheet, o);
    w.visit = Some(visit.unwrap_or(&mut every));
    let (connects, root_decls) = w.scan(src, &e.part)?;
    if w.stop {
        return Ok(p.notes.take());
    }
    if !connects.is_empty() {
        let parsed =
            parse_span(connects, &root_decls).map_err(|err| page_err(&e.part, src, err))?;
        if let Some(root) = parsed.root() {
            connect_notes(&p, root, |id| w.ids.contains(&id));
        }
    }
    if let Some(checkpoint) = &o.checkpoint {
        checkpoint("notes");
    }
    Ok(p.notes.take())
}

/// pageErr reports a malformed page as PageContents reports it: the
/// canonical parse error of the whole page when the whole page does
/// not parse (so a malformed page's note is BuildPage's), and the
/// fault found in the span otherwise.
pub(crate) fn page_err(part: &str, src: &'static str, err: gostd::Error) -> gostd::Error {
    let err = ooxml_tree::parse_string(src).err().unwrap_or(err);
    gostd::errorf!(wrap err; "vsdx: {part}: {err}")
}

impl Walker<'_> {
    /// scan walks src's token stream with xmlscan, validating the root as
    /// PageContents does, and walks each top-level Shape span as it
    /// reaches it. It returns the span of the root's first Connects
    /// element ("" when there is none) and the root's namespace
    /// declarations. w.stop is set when visit stops the walk.
    pub(crate) fn scan(
        &mut self,
        src: &'static str,
        part: &str,
    ) -> Result<(&'static str, Decls), gostd::Error> {
        let syntax = || page_err(part, src, ooxml_xmlscan::err_syntax());
        let mut stack: Vec<&str> = Vec::new();
        let mut in_shapes = false;
        let mut shapes_seen = false;
        let mut connects_seen = false;
        let mut connects = "";
        let mut root_decls = Decls::new();
        let mut shapes_decls = Decls::new();
        let mut top = 0;
        let mut saw_root = false;
        let mut i = 0;
        while (i as usize) < src.len() {
            let t = ooxml_xmlscan::next(src, i).map_err(|err| page_err(part, src, err))?;
            match t.kind {
                Kind::StartTag | Kind::EmptyTag => {
                    let open = t.kind == Kind::StartTag;
                    if !saw_root {
                        check_root(src, t, part)?;
                        saw_root = true;
                        root_decls = decls_of(src, t);
                        if open {
                            stack.push(t.name(src));
                        }
                        i = t.end;
                        continue;
                    }
                    let local = t.local(src);
                    let is_connects =
                        stack.len() == 1 && local == vsdx_vsd::ELEM_CONNECTS && !connects_seen;
                    let is_shape = in_shapes && stack.len() == 2 && local == vsdx_vsd::ELEM_SHAPE;
                    if stack.len() == 1 && local == vsdx_vsd::ELEM_SHAPES && !shapes_seen {
                        shapes_seen = true;
                        if open {
                            in_shapes = true;
                            shapes_decls = merge_decls(&root_decls, &decls_of(src, t));
                        }
                    } else if is_connects || is_shape {
                        // An element taken as a span of its own.
                        let end = if open {
                            ooxml_xmlscan::element_end(src, t)
                                .map_err(|err| page_err(part, src, err))?
                                .1
                        } else {
                            t.end
                        };
                        let span = &src[t.start as usize..end as usize];
                        i = end;
                        if is_connects {
                            connects_seen = true;
                            connects = span;
                            continue;
                        }
                        self.walk_span(span, &shapes_decls, part, src)?;
                        if self.stop {
                            return Ok(("", Decls::new()));
                        }
                        top += 1;
                        if top % 1024 == 0
                            && let Some(checkpoint) = &self.o.checkpoint
                        {
                            checkpoint("shape");
                        }
                        continue;
                    }
                    if open {
                        stack.push(t.name(src));
                    }
                }
                Kind::EndTag => {
                    if stack.pop() != Some(t.name(src)) {
                        return Err(syntax());
                    }
                    if stack.len() == 1 && t.local(src) == vsdx_vsd::ELEM_SHAPES {
                        in_shapes = false;
                    }
                }
                Kind::Text => {
                    let mut text = &src[t.start as usize..t.end as usize];
                    if t.start == 0 {
                        text = text.strip_prefix(BOM).unwrap_or(text);
                    }
                    if stack.is_empty() && !gostd::strings::trim_space(text).is_empty() {
                        return Err(syntax());
                    }
                }
                _ => {}
            }
            i = t.end;
        }
        if !saw_root || !stack.is_empty() {
            return Err(syntax());
        }
        Ok((connects, root_decls))
    }
}

/// checkRoot reports whether the first element of src (the token t)
/// is a PageContents element in a Visio main namespace, as
/// PageContents requires, resolving the root's own namespace
/// declarations.
pub(crate) fn check_root(src: &str, t: Token, part: &str) -> Result<(), gostd::Error> {
    let prefix = t.name(src).split_once(':').map(|(prefix, _)| prefix);
    let mut uri = String::new();
    for a in ooxml_xmlscan::attrs(src, t) {
        let name = a.name(src);
        let declares = match prefix {
            None => name == "xmlns",
            Some(prefix) => name.strip_prefix("xmlns:") == Some(prefix),
        };
        if declares {
            uri = a.value(src).into_owned();
        }
    }
    if t.local(src) != vsdx_vsd::ELEM_PAGE_CONTENTS || !vsdx_vsd::is_main(&uri) {
        gostd::bail!(
            "vsdx: {part} is not a {} part",
            vsdx_vsd::ELEM_PAGE_CONTENTS
        );
    }
    Ok(())
}

/// declsOf returns the namespace declarations of the tag t of src,
/// by attribute name ("xmlns" or "xmlns:prefix"), as the raw
/// attribute text (leading whitespace and quotes included).
pub(crate) fn decls_of(src: &'static str, t: Token) -> Decls {
    ooxml_xmlscan::attrs(src, t)
        .map(|a| (a.name(src), &src[a.start as usize..a.end() as usize]))
        .filter(|(name, _)| *name == "xmlns" || name.starts_with("xmlns:"))
        .collect()
}

/// mergeDecls returns the declarations in scope inside an element
/// that declares inner within outer: inner wins on a shared name.
pub(crate) fn merge_decls(outer: &Decls, inner: &Decls) -> Decls {
    let mut merged = outer.clone();
    merged.extend(inner);
    merged
}

/// parseSpan parses one span (a top-level Shape or the Connects
/// element) on its own with tree.ParseString, redeclaring on the
/// span's root element any in-scope prefixed namespace a name inside
/// the span uses but the span does not declare itself. A span in a
/// document that declares a prefix only on PageContents (a Foreign
/// shape's Rel with r:id in V15) is otherwise an undeclared-prefix
/// parse error; an unprefixed span needs no declaration and is
/// parsed as it stands.
pub(crate) fn parse_span(
    span: &'static str,
    decls: &Decls,
) -> Result<ooxml_tree::Document, gostd::Error> {
    let mut needed: Decls = decls
        .iter()
        .filter(|(name, _)| {
            name.strip_prefix("xmlns:")
                .is_some_and(|prefix| span.contains(&format!("{prefix}:")))
        })
        .map(|(name, raw)| (*name, *raw))
        .collect();
    if needed.is_empty() {
        return ooxml_tree::parse_string(span);
    }
    let t = ooxml_xmlscan::next(span, 0)?;
    for a in ooxml_xmlscan::attrs(span, t) {
        needed.remove(a.name(span));
    }
    if needed.is_empty() {
        return ooxml_tree::parse_string(span);
    }
    // The declarations are not written into the span: a namespace can be as
    // long as the page, a page has many spans, and what is parsed is kept.
    let mut ns = Vec::with_capacity(needed.len());
    for (name, raw) in &needed {
        let value = raw.split_once('=').map_or("", |(_, value)| value.trim());
        let (Some(prefix), Some(uri), Ok(())) = (
            name.strip_prefix("xmlns:"),
            value.get(1..value.len().saturating_sub(1)),
            ooxml_tree::check(format!("<a{raw}/>").as_bytes()),
        ) else {
            // Not a declaration: parsing it gives the error, which ends
            // the walk.
            let (head, tail) = span.split_at(t.name_end as usize);
            let extra: String = needed.into_values().collect();
            return ooxml_tree::parse_string(ooxml_tree::keep(format!("{head}{extra}{tail}")));
        };
        ns.push(match ooxml_xmlscan::decode_attr(uri) {
            Cow::Borrowed(uri) => (prefix, uri),
            Cow::Owned(uri) => (prefix, ooxml_tree::intern(&uri)),
        });
    }
    ooxml_tree::parse_string_within(span, &ns)
}

impl Walker<'_> {
    /// walkSpan parses one top-level Shape span and walks its subtree
    /// with the walker's stack, dropping the parsed tree when the walk
    /// ends. decls are the namespace declarations in scope at the span.
    /// src is the whole page, for a canonical error report.
    pub(crate) fn walk_span(
        &mut self,
        span: &'static str,
        decls: &Decls,
        part: &str,
        src: &'static str,
    ) -> Result<(), gostd::Error> {
        let parsed = parse_span(span, decls).map_err(|err| page_err(part, src, err))?;
        let Some(root) = parsed.root() else {
            return Err(page_err(part, src, ooxml_xmlscan::err_syntax()));
        };
        self.stack.push(WalkFrame {
            node: root,
            parent: String::new(),
            f: vsdx_place::page(),
            master: 0,
            has_master: false,
        });
        while !self.stop
            && let Some(fr) = self.stack.pop()
        {
            self.step(fr);
        }
        self.stack.clear();
        // What could hold a node of the span: the walker's frames, cleared
        // above; its placed shapes, not kept in a visit; the objects, dropped
        // after visit, which may not keep their node; the text formats, which
        // hold values; and the resolver, whose caches are of the masters' and
        // the document's own trees.
        parsed.recycle();
        Ok(())
    }
}
