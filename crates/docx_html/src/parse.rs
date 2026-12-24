//! The dialect state machine, fed the lowering's events. Its errors name
//! the rule, not just the position.

use crate::*;
use gostd::{errorf, unicode};
use std::rc::Rc;

/// TagAttr is an attribute of a dialect tag.
#[derive(Clone, Debug, Default)]
pub(crate) struct TagAttr {
    pub(crate) name: String,
    /// absent for a bare attribute
    pub(crate) value: Opt<String>,
}

/// Tag is an open or close event as the state machine reads it.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Tag<'a> {
    pub(crate) name: &'a str,
    pub(crate) closing: bool,
    /// the event, for its attributes and what it carries to the atom
    pub(crate) ev: &'a Ev,
}

impl Tag<'_> {
    /// attr is the attribute named name.
    fn attr(&self, name: &str) -> Option<&Opt<String>> {
        self.ev
            .attrs
            .iter()
            .find(|a| a.name == name)
            .map(|a| &a.value)
    }

    /// has reports whether there is an attribute named name, bare or valued.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.attr(name).is_some()
    }

    /// value is attr(..).and_then(|v| v.clone()): the value, absent when the
    /// attribute is absent or bare.
    pub(crate) fn value(&self, name: &str) -> Opt<String> {
        self.attr(name).cloned().unwrap_or_default()
    }

    /// nonEmpty is value(name) with an empty value treated as absent.
    pub(crate) fn non_empty(&self, name: &str) -> Opt<String> {
        let v = self.value(name);
        if v.v.is_empty() { Opt::default() } else { v }
    }

    /// is reports whether the attribute named name has the value want.
    pub(crate) fn is(&self, name: &str, want: &str) -> bool {
        self.attr(name).is_some_and(|v| v.ok && v.v == want)
    }

    /// marker reads a marker attribute (break-ins, or id on ins/del): absent is
    /// not wrapped, bare or empty a new wrapper, a value an existing one.
    pub(crate) fn marker(&self, name: &str) -> WrapID {
        if self.has(name) {
            some(self.non_empty(name))
        } else {
            WrapID::default()
        }
    }
}

/// isSpace reports whether r is whitespace.
pub(crate) fn is_space(r: char) -> bool {
    unicode::is_space(r)
}

/// preview cuts text to its first 40 characters, marking the cut with "…".
pub(crate) fn preview(text: &str) -> String {
    match text.char_indices().nth(40) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_string(),
    }
}

/// ParseFragment parses an HTML fragment and lowers it into items
/// (docxdriver parse_fragment: normalize, then parse_dialect). Fragments
/// carry no sections, headers or footers.
pub fn parse_fragment(input: &str, eq: LatexToOMML<'_>) -> gostd::Result<Vec<Item>> {
    parse_events(&lower_html(input, false, eq)?)
}

/// dialectState is the open-element state of ParseDialect.
#[derive(Default)]
pub(crate) struct DialectState {
    pub(crate) items: Vec<Item>,
    pub(crate) in_para: bool,
    pub(crate) para_start: usize,
    pub(crate) fmt: Fmt,
    pub(crate) pending_b: Opt<FmtPending>,
    pub(crate) pending_i: Opt<FmtPending>,
    pub(crate) pending_u: Opt<FmtPending>,
    pub(crate) pending_s: Opt<FmtPending>,
    pub(crate) pending_vert: Opt<FmtPending>,
    pub(crate) pending_format: Opt<FmtPending>,
    pub(crate) ins: WrapID,
    pub(crate) del: WrapID,
    pub(crate) link: Opt<String>,
    pub(crate) field: Opt<String>,
    pub(crate) spans: Vec<SpanState>,
    /// blockEquations: a block equation may stand outside a paragraph,
    /// as a paragraph of its own (parseEventsIn).
    pub(crate) block_equations: bool,
}

/// SpanState is the formatting an open <span> or <mark> restores at its close.
pub(crate) struct SpanState {
    pub(crate) fmt: Fmt,
    pub(crate) pending: Opt<FmtPending>,
}

pub(crate) const NEWLINE_IN_PARAGRAPH: &str = "raw newline inside a paragraph: paragraph content is a single line. For a NEW PARAGRAPH, close and reopen the paragraph element — replace <p>whole paragraph</p> with <p break-ins>first half</p> + newline + <p>second half</p> (the bare break-ins records the break as a tracked split). For a line break within the paragraph, use <br/>.";

/// firstPending returns the first present pending format, or empty when none.
pub(crate) fn first_pending(ps: &[&Opt<FmtPending>]) -> Opt<FmtPending> {
    ps.iter()
        .find(|p| p.ok)
        .map_or_else(Opt::default, |p| (*p).clone())
}

/// newPending returns the pending marker from tag t, omitting empty id and author when filterEmpty.
pub(crate) fn new_pending(t: &Tag, filter_empty: bool) -> FmtPending {
    if filter_empty {
        return FmtPending {
            id: t.non_empty("id"),
            author: t.non_empty("author"),
        };
    }
    FmtPending {
        id: t.value("id"),
        author: t.value("author"),
    }
}

/// cursor walks a dialect event stream.
pub(crate) struct Cursor<'a> {
    pub(crate) evs: &'a [Ev],
    pub(crate) i: usize,
}

impl<'a> Cursor<'a> {
    /// nextText merges the run of text events at the cursor, as the dialect
    /// lexer reads text up to the next tag.
    pub(crate) fn next_text(&mut self) -> Option<String> {
        let mut b = None;
        while let Some(e) = self.evs.get(self.i).filter(|e| e.kind == EvKind::Text) {
            b.get_or_insert_with(String::new).push_str(&e.text);
            self.i += 1;
        }
        b
    }

    /// nextTag advances the cursor and returns the next tag, or nil at text or end.
    pub(crate) fn next_tag(&mut self) -> Option<Tag<'a>> {
        let evs = self.evs;
        let ev = evs.get(self.i).filter(|e| e.kind != EvKind::Text)?;
        self.i += 1;
        Some(Tag {
            name: &ev.name,
            closing: ev.kind == EvKind::Close,
            ev,
        })
    }
}

/// parseEvents runs the dialect state machine (parse.rs parse_dialect)
/// over lowered events.
pub(crate) fn parse_events(evs: &[Ev]) -> gostd::Result<Vec<Item>> {
    parse_events_in(evs, false)
}

/// parseEventsIn is parseEvents; blockEquations lets a block equation
/// stand outside a paragraph as a paragraph of its own (a document's
/// body, which create builds).
pub(crate) fn parse_events_in(evs: &[Ev], block_equations: bool) -> gostd::Result<Vec<Item>> {
    let mut c = Cursor { evs, i: 0 };
    let mut s = DialectState {
        block_equations,
        ..DialectState::default()
    };
    loop {
        if let Some(text) = c.next_text() {
            s.text(&text)?;
            continue;
        }
        let Some(t) = c.next_tag() else {
            break;
        };
        s.tag(&mut c, &t)?;
    }
    if s.in_para {
        gostd::bail!("fragment ends inside an open paragraph");
    }
    if s.ins.ok
        || s.del.ok
        || s.fmt != Fmt::default()
        || s.pending_format.ok
        || s.link.ok
        || s.field.ok
    {
        gostd::bail!("fragment ends with unclosed tags");
    }
    Ok(s.items)
}

impl DialectState {
    /// text appends text atoms, refusing text outside paragraphs or with pending formatting.
    pub(crate) fn text(&mut self, text: &str) -> gostd::Result<()> {
        if !self.in_para {
            if !text.chars().all(is_space) {
                gostd::bail!(
                    "text outside a paragraph element: {} — content lives inside <p>/<h1..6>",
                    rust_debug_string(&preview(text))
                );
            }
            return Ok(());
        }
        if self.pending_format.ok && text.contains('\t') {
            gostd::bail!("<format pending> cannot wrap tabs — only character content is supported");
        }
        if text.contains(['\n', '\r']) {
            return Err(gostd::errors::new(NEWLINE_IN_PARAGRAPH));
        }
        let pending = first_pending(&[
            &self.pending_format,
            &self.pending_b,
            &self.pending_i,
            &self.pending_u,
            &self.pending_s,
            &self.pending_vert,
        ]);
        for (i, chars) in text.split('\t').enumerate() {
            if i > 0 {
                let tab = Atom {
                    fmt: self.fmt.clone(),
                    ..self.wrapped(AtomKind::AtomTab)
                };
                self.atom(tab);
            }
            if !chars.is_empty() {
                let run = Atom {
                    text: chars.to_string(),
                    fmt: self.fmt.clone(),
                    fmt_pending: pending.clone(),
                    ..self.wrapped(AtomKind::AtomChar)
                };
                self.atom(run);
            }
        }
        Ok(())
    }

    /// wrapped is an atom of kind in the open revisions, link and field.
    fn wrapped(&self, kind: AtomKind) -> Atom {
        Atom {
            link: self.link.clone(),
            field: self.field.clone(),
            ..self.revised(kind)
        }
    }

    /// revised is an atom of kind in the open revisions only.
    fn revised(&self, kind: AtomKind) -> Atom {
        Atom {
            kind,
            ins: self.ins.clone(),
            del: self.del.clone(),
            ..Atom::default()
        }
    }

    /// paraOpen opens a paragraph in the dialect state, reading its attributes.
    pub(crate) fn para_open(&mut self, t: &Tag) -> gostd::Result<()> {
        if self.in_para {
            gostd::bail!(
                "<{}> inside a paragraph: close the previous paragraph first",
                t.name
            );
        }
        *self = DialectState {
            in_para: true,
            para_start: self.items.len(),
            items: std::mem::take(&mut self.items),
            spans: std::mem::take(&mut self.spans),
            block_equations: self.block_equations,
            ..DialectState::default()
        };
        let mut attrs = ParaAttrs {
            tag: t.name.to_string(),
            class: t.value("data-style"),
            break_ins: t.marker("break-ins"),
            break_del: t.marker("break-del"),
            num: t.value("num"),
            css: t.value("style"),
            ..ParaAttrs::default()
        };
        let chars = t.value(INDENT_CHARS_ATTR);
        if chars.ok {
            attrs.indent_chars = some(parse_indent_chars(&chars.v)?);
        }
        if t.has("data-style") {
            attrs.class_attr = "data-style".to_string();
        } else if t.has("class") {
            attrs.class = t.value("class");
            attrs.class_attr = "class".to_string();
        }
        let id = t.value("list-id");
        if id.ok {
            let Some(id) = parse_u32(&id.v) else {
                gostd::bail!("invalid list id");
            };
            let number = |name: &str| parse_u32(&t.value(name).v);
            let format = t.value("list-format");
            attrs.list = some(ListAttrs {
                continuation: t.is("list-continuation", "true"),
                id,
                level: number("list-level").unwrap_or(0),
                format: if format.ok {
                    format.v
                } else {
                    "decimal".to_string()
                },
                parent: number("list-parent").unwrap_or_default(),
                start: number("list-start").unwrap_or(1),
                start_set: t.is("list-start-set", "true"),
                key: t.value("list-key"),
                level_text: t.value("list-level-text"),
            });
        }
        self.items.push(Item {
            kind: ItemKind::ItemParaOpen,
            para: Some(Rc::new(attrs)),
            ..Item::default()
        });
        Ok(())
    }

    /// paraClose closes the open paragraph, refusing unclosed inline elements.
    pub(crate) fn para_close(&mut self, name: &str) -> gostd::Result<()> {
        if !self.in_para {
            gostd::bail!("</{name}> without an open paragraph");
        }
        if self.ins.ok || self.del.ok {
            gostd::bail!("</{name}> with an unclosed <ins>/<del>");
        }
        if self.fmt != Fmt::default() {
            gostd::bail!("</{name}> with unclosed formatting tags");
        }
        if self.pending_format.ok {
            gostd::bail!("</{name}> with an unclosed <format pending>");
        }
        if self.link.ok {
            gostd::bail!("</{name}> with an unclosed <a>");
        }
        if self.field.ok {
            gostd::bail!("</{name}> with an unclosed <field>");
        }
        self.in_para = false;
        let para = self.items.split_off(self.para_start);
        self.items.extend(merge_block_equations(para)?);
        self.items.push(Item {
            kind: ItemKind::ItemParaClose,
            ..Item::default()
        });
        Ok(())
    }

    /// atom appends item atom a to the state stream.
    pub(crate) fn atom(&mut self, a: Atom) {
        self.items.push(Item {
            kind: ItemKind::ItemAtom,
            atom: a,
            ..Item::default()
        });
    }

    /// tag dispatches dialect tag t to its handler in the state machine.
    pub(crate) fn tag(&mut self, c: &mut Cursor, t: &Tag) -> gostd::Result<()> {
        let name = t.name;
        match name {
            _ if is_paragraph_tag(name) => {
                return if t.closing {
                    self.para_close(name)
                } else {
                    self.para_open(t)
                };
            }
            "ins" | "del" => {
                let slot = if name == "del" {
                    &mut self.del
                } else {
                    &mut self.ins
                };
                if t.closing {
                    if !slot.ok {
                        gostd::bail!("</{name}> without an open <{name}>");
                    }
                    *slot = WrapID::default();
                    return Ok(());
                }
                if !self.in_para {
                    gostd::bail!("<{name}> outside a paragraph");
                }
                if slot.ok {
                    gostd::bail!("<{name}> nested inside <{name}>");
                }
                *slot = some(t.marker("id").v);
            }
            "mark" | "span" if t.closing => {
                let Some(top) = self.spans.pop() else {
                    gostd::bail!("</{name}> without open {name}");
                };
                (self.fmt, self.pending_format) = (top.fmt, top.pending);
            }
            "mark" => {
                self.push_span();
                let value = t.value("data-highlight");
                self.fmt.highlight = some(parse_highlight_color(if value.ok {
                    &value.v
                } else {
                    "yellow"
                })?);
            }
            "span" => {
                self.push_span();
                let id = t.value("data-style");
                if id.ok {
                    self.fmt.character_style = id;
                }
                let add = t.value(ADD_DECORATION);
                if add.ok {
                    let (underline, strike) = (self.fmt.underline, self.fmt.strike);
                    self.fmt = apply_inline_css(std::mem::take(&mut self.fmt), &add.v)
                        .map_err(style_fault)?;
                    self.fmt.underline |= underline;
                    self.fmt.strike |= strike;
                }
                let style = t.value("style");
                if style.ok {
                    self.fmt = apply_inline_css(std::mem::take(&mut self.fmt), &style.v)
                        .map_err(style_fault)?;
                }
                if t.has("pending") {
                    self.pending_format = some(new_pending(t, false));
                }
            }
            "b" | "i" | "u" | "s" => return self.toggle(t),
            "sup" | "sub" => return self.vert_align(t),
            "format" if !t.closing => return self.format_open(t),
            "format" => {
                if !self.pending_format.ok {
                    gostd::bail!("</format> without an open <format pending>");
                }
                self.pending_format = Opt::default();
            }
            "br" if !t.closing => return self.br(t),
            "image" if !t.closing => return self.image(t),
            "image" => {
                gostd::bail!("</image> without a matching <image/> — images are self-closing")
            }
            "field" if !t.closing => {
                if !self.in_para {
                    gostd::bail!("<field> outside a paragraph");
                }
                if self.field.ok {
                    gostd::bail!("<field> nested inside <field>");
                }
                let instr = t.value("instr");
                if !instr.ok {
                    gostd::bail!("<field> requires instr=\"…\"");
                }
                self.field = instr;
            }
            "field" => {
                if !self.field.ok {
                    gostd::bail!("</field> without an open <field>");
                }
                self.field = Opt::default();
            }
            "opaque" if !t.closing => {
                if !self.in_para {
                    gostd::bail!("<opaque> outside a paragraph");
                }
                let object = AtomObject {
                    ref_: t.ev.ref_.clone(),
                    placeholder_kind: t.value("data-kind").v,
                    src: t.ev.src.clone(),
                    image: t.ev.img,
                    ..AtomObject::default()
                };
                let a = Atom {
                    text: t.ev.content.clone(),
                    atom_object: Some(Rc::new(object)),
                    ..self.wrapped(AtomKind::AtomOpaque)
                };
                self.atom(a);
            }
            "opaque" => gostd::bail!("</opaque> without a matching <opaque>"),
            "equation" if !t.closing => return self.equation(c, t),
            "equation" => gostd::bail!("</equation> without a matching <equation>"),
            "a" if !t.closing => {
                if !self.in_para {
                    gostd::bail!("<a> outside a paragraph");
                }
                if self.link.ok {
                    gostd::bail!("<a> nested inside <a>");
                }
                let href = t.value("href");
                if !href.ok {
                    gostd::bail!("<a> requires href=\"…\"");
                }
                self.link = href;
            }
            "a" => {
                if !self.link.ok {
                    gostd::bail!("</a> without an open <a>");
                }
                self.link = Opt::default();
            }
            "comment-start" | "comment-end" if !t.closing => {
                if !t.ev.self_closing {
                    gostd::bail!("<{name}> must be self-closing (<{name} id=\"…\"/>)");
                }
                let id = t.value("id");
                if !id.ok {
                    gostd::bail!("<{name}/> requires an id");
                }
                let object = AtomObject {
                    start: name == "comment-start",
                    id: id.v,
                    ..AtomObject::default()
                };
                self.atom(Atom {
                    kind: AtomKind::AtomMilestone,
                    atom_object: Some(Rc::new(object)),
                    ..Atom::default()
                });
            }
            "note-ref" if !t.closing => {
                if !self.in_para {
                    gostd::bail!("a note reference (<sup data-note>) outside a paragraph");
                }
                let object = AtomObject {
                    endnote: t.is("kind", "endnote"),
                    note_id: t.value("id"),
                    ..AtomObject::default()
                };
                let a = Atom {
                    atom_object: Some(Rc::new(object)),
                    ..self.revised(AtomKind::AtomNote)
                };
                self.atom(a);
            }
            "notes" | "note" => {
                gostd::bail!(
                    "<aside data-notes> stands at the top level of the document, after its sections, as read writes it"
                )
            }
            "footnote-ref" | "endnote-ref" => {
                gostd::bail!(
                    "<{name}> was removed — notes are inline <footnote>/<endnote> elements at the reference site"
                )
            }
            "footnote" | "endnote" if !t.closing => {
                if !self.in_para {
                    gostd::bail!("<{name}> outside a paragraph");
                }
                let mut object = AtomObject {
                    endnote: name == "endnote",
                    ..AtomObject::default()
                };
                if !t.ev.self_closing {
                    let inner = take_balanced_inner(c, name)?;
                    object.body = note_body(inner)?;
                    object.inner = canonicalize_note_inner(&serialize(inner));
                }
                let a = Atom {
                    atom_object: Some(Rc::new(object)),
                    ..self.revised(AtomKind::AtomNote)
                };
                self.atom(a);
            }
            "footnote" | "endnote" => gostd::bail!("</{name}> without a matching <{name}>"),
            "table" | "tr" | "td" => {
                if self.in_para {
                    gostd::bail!("<{name}> inside a paragraph");
                }
                self.items.push(struct_item(t));
            }
            "comments" | "comment" => gostd::bail!(
                "the <comments> footer is read-only: it is not part of the editable body"
            ),
            "footnotes" | "endnotes" => {
                gostd::bail!(
                    "<{name}> footers were removed — note bodies render inline inside <footnote>/<endnote> at the reference"
                )
            }
            "page-chrome" | "sect" | "hdr" | "ftr" => {
                gostd::bail!(
                    "<{name}> was removed — use <section/>, <header>, and <footer> in the package-wide projection"
                )
            }
            "section" => {
                return Err(fault(
                    "<section>",
                    "<section> stands between the paragraphs of a document, not in one",
                ));
            }
            "header" | "footer" => {
                return Err(fault(
                    format!("<{name}>"),
                    format!(
                        "<{name}> stands before the first paragraph of the document, or right after the <section/> it belongs to, not after other content"
                    ),
                ));
            }
            _ => {
                let slash = if t.closing { "/" } else { "" };
                gostd::bail!(
                    "unsupported tag <{slash}{name}> — the dialect allows p, h1-h6, a, field, equation, image, footnote, endnote, ins, del, b, i, u, sup, sub, format, br, comment-start/end, table, tr, td"
                )
            }
        }
        Ok(())
    }

    /// push_span saves the formatting for the close of a <span> or <mark>.
    fn push_span(&mut self) {
        self.spans.push(SpanState {
            fmt: self.fmt.clone(),
            pending: self.pending_format.clone(),
        });
    }

    /// toggle opens or closes a character formatting flag with its pending slot.
    pub(crate) fn toggle(&mut self, t: &Tag) -> gostd::Result<()> {
        let name = t.name;
        let (flag, slot) = match name {
            "b" => (&mut self.fmt.bold, &mut self.pending_b),
            "i" => (&mut self.fmt.italic, &mut self.pending_i),
            "u" => (&mut self.fmt.underline, &mut self.pending_u),
            _ => (&mut self.fmt.strike, &mut self.pending_s),
        };
        if t.closing {
            if !*flag {
                gostd::bail!("</{name}> without an open <{name}>");
            }
            *flag = false;
            *slot = Opt::default();
            return Ok(());
        }
        if self.pending_format.ok {
            return Err(inside_format(name));
        }
        if *flag {
            gostd::bail!("<{name}> nested inside <{name}>");
        }
        *flag = true;
        if t.has("pending") {
            if slot.ok {
                gostd::bail!("<{name} pending> nested inside another pending <{name}>");
            }
            *slot = some(new_pending(t, true));
        }
        Ok(())
    }

    /// vertAlign opens or closes superscript or subscript formatting.
    pub(crate) fn vert_align(&mut self, t: &Tag) -> gostd::Result<()> {
        let name = t.name;
        let align = if name == "sub" {
            SUBSCRIPT
        } else {
            SUPERSCRIPT
        };
        let open = self.fmt.vert_align;
        if t.closing {
            if !open.ok {
                gostd::bail!("</{name}> without an open <{name}>");
            }
            if open.v != align {
                gostd::bail!("</{name}> does not match open <{}>", open.v.dialect_tag());
            }
            self.fmt.vert_align = Opt::default();
            self.pending_vert = Opt::default();
            return Ok(());
        }
        if self.pending_format.ok {
            return Err(inside_format(name));
        }
        if open.ok {
            gostd::bail!(
                "<{name}> nested inside <{}> — superscript and subscript are mutually exclusive",
                open.v.dialect_tag()
            );
        }
        self.fmt.vert_align = some(align);
        if t.has("pending") {
            if self.pending_vert.ok {
                gostd::bail!("<{name} pending> nested inside another pending vertical-align tag");
            }
            self.pending_vert = some(new_pending(t, true));
        }
        Ok(())
    }

    /// formatOpen opens a pending-format element, validating placement and nesting.
    pub(crate) fn format_open(&mut self, t: &Tag) -> gostd::Result<()> {
        if !self.in_para {
            gostd::bail!("<format> outside a paragraph");
        }
        if !t.has("pending") {
            gostd::bail!("<format> requires the pending attribute (<format pending>…)");
        }
        if self.pending_format.ok {
            gostd::bail!("<format pending> nested inside another <format pending>");
        }
        let pending = [
            &self.pending_b,
            &self.pending_i,
            &self.pending_u,
            &self.pending_s,
            &self.pending_vert,
        ];
        if self.fmt != Fmt::default() || pending.iter().any(|p| p.ok) {
            gostd::bail!(
                "<format pending> cannot nest with <b>/<i>/<u>/<s>/<sup>/<sub> — it means live dialect format is all off"
            );
        }
        self.pending_format = some(new_pending(t, true));
        Ok(())
    }

    /// br appends a line, page or column break atom to the paragraph.
    pub(crate) fn br(&mut self, t: &Tag) -> gostd::Result<()> {
        if !self.in_para {
            gostd::bail!("<br/> outside a paragraph");
        }
        if self.pending_format.ok {
            gostd::bail!(
                "<format pending> cannot wrap breaks — only character content is supported"
            );
        }
        let br = match t.attr("type") {
            None => BrKind::BrLine,
            Some(v) if !v.ok => gostd::bail!("<br type> requires a value (page or column)"),
            Some(v) => br_kind_from_dialect(v)?,
        };
        let a = Atom {
            br,
            fmt: self.fmt.clone(),
            ..self.wrapped(AtomKind::AtomBr)
        };
        self.atom(a);
        Ok(())
    }

    /// image appends an image atom, requiring self-closing form and a data URL source.
    pub(crate) fn image(&mut self, t: &Tag) -> gostd::Result<()> {
        if !self.in_para {
            gostd::bail!("<image/> outside a paragraph");
        }
        if !t.ev.self_closing {
            gostd::bail!("<image> must be self-closing (<image/>)");
        }
        // Bound existing sites omit src (the rid is recovered from the XML);
        // authored inserts carry src="data:<mime>;base64,<payload>".
        let src = t.value("src").v;
        if !src.is_empty() && !src.starts_with("data:") {
            // Document HTML refuses such a src before this (ImageSourceError);
            // here it is fragment html, whose images are the document's.
            gostd::bail!(
                "<img src=\"{src}\"> has no data-ref: an image the document has is sent back as read shows it, with its data-ref and src (or left out and its address listed in delete); a src is never read as a file or URL"
            );
        }
        let extent = |name: &str, what: &str| match t.value(name) {
            v if !v.ok => Ok(Opt::default()),
            v => parse_u32(&v.v)
                .map(some)
                .ok_or_else(|| errorf!("invalid image {what}")),
        };
        let object = AtomObject {
            src,
            rid: t.value("rid").v,
            alt: t.value("alt"),
            width: extent("w", "width")?,
            height: extent("h", "height")?,
            ..AtomObject::default()
        };
        let a = Atom {
            atom_object: Some(Rc::new(object)),
            ..self.wrapped(AtomKind::AtomImage)
        };
        self.atom(a);
        Ok(())
    }

    /// equation reads <equation display="…">LaTeX</equation>; the lowering has
    /// validated it and converted it to Office Math.
    pub(crate) fn equation(&mut self, c: &mut Cursor, t: &Tag) -> gostd::Result<()> {
        let display = t.is("display", "block");
        let own = !self.in_para && self.block_equations && display;
        if !self.in_para && !own {
            gostd::bail!("<equation> outside a paragraph");
        }
        let text = c.next_text().unwrap_or_default(); // the lowering rejects an empty equation
        if !c
            .next_tag()
            .is_some_and(|end| end.name == "equation" && end.closing)
        {
            gostd::bail!(
                "<equation> must be immediately closed by </equation> — equations are atomic and cannot contain markup"
            );
        }
        let mut in_link = Opt::default();
        if !t.ev.ref_.is_empty() {
            in_link = self.link.clone();
        }
        let object = AtomObject {
            omml: t.ev.omml.clone(),
            ref_: t.ev.ref_.clone(),
            in_link,
            display,
            ..AtomObject::default()
        };
        let a = Atom {
            text,
            atom_object: Some(Rc::new(object)),
            ..self.revised(AtomKind::AtomEquation)
        };
        if own {
            // A block equation of a document's body standing alone is a
            // paragraph of its own, as Word holds a display equation.
            let para = ParaAttrs {
                tag: "p".to_string(),
                ..ParaAttrs::default()
            };
            self.items.push(Item {
                kind: ItemKind::ItemParaOpen,
                para: Some(Rc::new(para)),
                ..Item::default()
            });
            self.atom(a);
            self.items.push(Item {
                kind: ItemKind::ItemParaClose,
                ..Item::default()
            });
            return Ok(());
        }
        self.atom(a);
        Ok(())
    }
}

/// inside_format is the refusal of formatting tag name in <format pending>.
fn inside_format(name: &str) -> gostd::Error {
    errorf!(
        "<{name}> inside <format pending> — the neutral wrapper is only for live dialect format all off"
    )
}

/// struct_item is the table-structure item of tag t (table, tr or td).
fn struct_item(t: &Tag) -> Item {
    if t.closing {
        return Item {
            kind: ItemKind::ItemStruct,
            struct_: format!("/{}", t.name),
            ..Item::default()
        };
    }
    let table = TableAttrs {
        colspan: t.value("colspan"),
        rowspan: t.value("rowspan"),
        css: t.value("style"),
    };
    let mut token = t.name.to_string();
    if t.name == "td" {
        // Canonical span attributes ride in the token so the lockstep
        // walk compares them verbatim like the rest of the structure.
        for (name, span) in [("colspan", &table.colspan), ("rowspan", &table.rowspan)] {
            if span.ok {
                token.push_str(&format!(" {name}=\"{}\"", span.v));
            }
        }
    }
    Item {
        kind: ItemKind::ItemStruct,
        struct_: token,
        table: Some(Rc::new(table)),
        ..Item::default()
    }
}

/// takeBalancedInner returns the events inside an open <name> up to its
/// matching close, respecting nesting, and moves the cursor past the close.
pub(crate) fn take_balanced_inner<'a>(c: &mut Cursor<'a>, name: &str) -> gostd::Result<&'a [Ev]> {
    let evs = c.evs;
    let start = c.i;
    let mut depth = 1;
    while let Some(e) = evs.get(c.i) {
        c.i += 1;
        if e.kind == EvKind::Text || e.name != name {
            continue;
        }
        if e.kind == EvKind::Close {
            depth -= 1;
            if depth == 0 {
                return Ok(&evs[start..c.i - 1]);
            }
        } else if !e.self_closing {
            depth += 1;
        }
    }
    Err(errorf!("unclosed <{name}>"))
}

/// noteBody parses the events inside a <footnote> or <endnote> as the
/// content of one paragraph of its own and returns its atoms: a note's
/// body is inline content (the lowering refuses a paragraph element
/// there), and it takes none of the formatting, link or revision state
/// around the reference. A note inside it is an AtomNote of the body,
/// which the builder refuses.
pub(crate) fn note_body(evs: &[Ev]) -> gostd::Result<Vec<Atom>> {
    let mut atoms = Vec::new();
    for it in parse_events(&wrap("p", Vec::new(), evs.to_vec()))? {
        match it.kind {
            ItemKind::ItemAtom => atoms.push(it.atom),
            ItemKind::ItemStruct => {
                gostd::bail!("a note's body is inline content, not <{}>", it.struct_)
            }
            ItemKind::ItemParaOpen | ItemKind::ItemParaClose => {}
        }
    }
    Ok(atoms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn fragment(input: &str) -> Vec<Item> {
        parse_fragment(input, None).expect(input)
    }

    #[test]
    fn equations() {
        let got = RefCell::new(Vec::new());
        let conv = |latex: &str, block: bool| {
            got.borrow_mut().push(format!("{latex}/{block}"));
            Ok("<m:oMath/>".to_string())
        };
        let input = r#"<p>Area <equation display="inline">\pi r^2</equation> and <ins><equation display="block">a &lt; b &amp; c</equation></ins></p>"#;
        let items = parse_fragment(input, Some(&conv)).expect("parses");
        let eqs: Vec<&Atom> = items
            .iter()
            .map(|it| &it.atom)
            .filter(|a| a.kind == AtomKind::AtomEquation)
            .collect();
        assert_eq!(
            eqs.iter().map(|a| a.text.as_str()).collect::<Vec<_>>(),
            [r"\pi r^2", "a < b & c"]
        );
        assert!(
            eqs[1].ins.ok
                && eqs.iter().all(|a| a
                    .atom_object
                    .as_ref()
                    .is_some_and(|o| o.omml == "<m:oMath/>"))
        );
        assert_eq!(*got.borrow(), [r"\pi r^2/false", "a < b & c/true"]);
    }

    #[test]
    fn equation_errors() {
        let conv = |latex: &str, _: bool| {
            if latex == "bad" {
                Err(errorf!("unknown command"))
            } else {
                Ok("<m:oMath/>".to_string())
            }
        };
        for (input, want) in [
            (
                "<p><equation>x</equation></p>",
                r#"<equation> requires display="inline" or display="block""#,
            ),
            (
                r#"<p><equation display="wide">x</equation></p>"#,
                r#"<equation> requires display="inline" or display="block""#,
            ),
            (
                r#"<p><equation display="inline" latex="x"></equation></p>"#,
                "unknown HTML attribute latex on <equation>; an equation's LaTeX is its text",
            ),
            (
                r#"<p><equation display="inline">a<b>c</b></equation></p>"#,
                "<equation> holds LaTeX text only; found <b> (write < as &lt;)",
            ),
            (
                r#"<p><equation display="inline"> </equation></p>"#,
                "<equation> is empty",
            ),
            (
                r#"<p><equation display="inline">bad</equation></p>"#,
                "invalid LaTeX equation: unknown command",
            ),
            (
                r#"<equation display="inline">x</equation>"#,
                "<equation> outside a paragraph",
            ),
            (
                "<p><math><mi>x</mi></math></p>",
                r#"MathML is not supported: write an equation as <equation display="inline">LaTeX</equation> (or display="block")"#,
            ),
        ] {
            let err = parse_fragment(input, Some(&conv)).err().expect(input);
            assert_eq!(err.to_string(), want, "{input}");
        }
        let err = parse_fragment(r#"<p><equation display="inline">x</equation></p>"#, None)
            .err()
            .expect("refused");
        assert!(err.is(&err_no_equations()));
    }

    #[test]
    fn list_continuation() {
        let mut got: Vec<(String, u32, u32, String, bool)> = Vec::new();
        for it in fragment(
            r#"<ol start="3"><li>a<p>b</p><p>c</p><ul><li>d</li></ul></li><li>e</li></ol>"#,
        ) {
            if let Some(para) = &it.para {
                let l = &para.list.v;
                got.push((
                    String::new(),
                    l.id,
                    l.level,
                    l.format.clone(),
                    l.continuation,
                ));
            } else if let Some(last) = got.last_mut() {
                last.0 += &it.atom.text;
            }
        }
        let para = |text: &str, id, level, format: &str, cont| {
            (text.to_string(), id, level, format.to_string(), cont)
        };
        assert_eq!(
            got,
            [
                para("a", 1, 0, "decimal", false),
                para("b", 1, 0, "decimal", true),
                para("c", 1, 0, "decimal", true),
                para("d", 2, 1, "bullet", false),
                para("e", 1, 0, "decimal", false),
            ]
        );
    }

    #[test]
    fn fragment_errors() {
        for (input, want) in [
            (
                "<p>a</p>text",
                r#"text outside a paragraph element: "\ntext" — content lives inside <p>/<h1..6>"#,
            ),
            ("<p><a>x</a></p>", "<a> requires href"),
            (
                r#"<p><a href="javascript:x">x</a></p>"#,
                "unsupported hyperlink URL scheme",
            ),
            (
                "<p><field>1</field></p>",
                "unsupported HTML element <field>",
            ),
            (
                "<p><ins><ins>a</ins></ins></p>",
                "<ins> nested inside <ins>",
            ),
            (
                r#"<p><mark data-highlight="nope">x</mark></p>"#,
                r#"unknown highlight palette value "nope""#,
            ),
            (
                r#"<p style="bogus:1">x</p>"#,
                "unsupported paragraph CSS property bogus",
            ),
            (
                r#"<p onclick="x">a</p>"#,
                "unknown HTML attribute onclick on <p>",
            ),
            (
                r#"<table style="x"><tr><td>a</td></tr></table>"#,
                "unsupported table formatting attribute style on <table>; set table formatting with table.format, row.format or cell.format",
            ),
            (
                "<section><p>x</p></section>",
                "sections require document HTML",
            ),
            (
                "<ul><li>a<div>b</div></li></ul>",
                "<div> is block content; use a paragraph operation",
            ),
            (
                "<p>&amp</p>",
                "invalid HTML: missing-semicolon-after-character-reference at line 1, column 7",
            ),
            ("<script>x</script>", "unsupported HTML element <script>"),
            (
                r#"<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p>x</p></div></aside>"#,
                "unsupported HTML element <aside>",
            ),
        ] {
            let err = parse_fragment(input, None).err().expect(input);
            assert_eq!(err.to_string(), want, "{input}");
        }
    }

    #[test]
    fn tables() {
        let items = fragment(
            r#"<table><tr><th colspan=2>a</th></tr><tr><td><p>b</p><p>c</p></td><td>d</td></tr></table>"#,
        );
        let structs: Vec<&str> = items
            .iter()
            .filter(|it| it.kind == ItemKind::ItemStruct)
            .map(|it| it.struct_.as_str())
            .collect();
        assert_eq!(
            structs.join("|"),
            r#"table|tr|td colspan="2"|/td|/tr|tr|td|/td|td|/td|/tr|/table"#
        );
    }

    #[test]
    fn nested_decorations() {
        for (input, underline, strike) in [
            ("<p><u><s>x</s></u></p>", true, true),
            ("<p><strike><u>x</u></strike></p>", true, true),
            ("<p><u>x</u></p>", true, false),
            ("<p><s>x</s></p>", false, true),
            (
                r#"<p><u><s style="text-decoration:none">x</s></u></p>"#,
                false,
                false,
            ),
            (
                r#"<p><u><span style="text-decoration:line-through">x</span></u></p>"#,
                false,
                true,
            ),
            (
                r#"<p><span style="text-decoration:underline"><s>x</s></span></p>"#,
                true,
                true,
            ),
        ] {
            let items = fragment(input);
            let fmt = &items
                .iter()
                .find(|it| it.atom.text == "x")
                .expect(input)
                .atom
                .fmt;
            assert_eq!(
                (fmt.underline, fmt.strike, fmt.resets & 12),
                (underline, strike, 12),
                "{input}"
            );
        }
    }

    /// The state machine alone, over events the lowering would emit.
    #[test]
    fn dialect_events() {
        let p = |body: Vec<Ev>| wrap("p", Vec::new(), body);
        let evs = p(vec![
            text_ev("a\t"),
            text_ev("\tb"),
            empty_ev("br", vec![valued("type", "page")]),
        ]);
        let items = parse_events(&evs).expect("parses");
        let kinds: Vec<AtomKind> = items
            .iter()
            .filter(|it| it.kind == ItemKind::ItemAtom)
            .map(|it| it.atom.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                AtomKind::AtomChar,
                AtomKind::AtomTab,
                AtomKind::AtomTab,
                AtomKind::AtomChar,
                AtomKind::AtomBr
            ]
        );

        let note = wrap(
            "footnote",
            Vec::new(),
            vec![open_ev("b", Vec::new()), text_ev("n"), close_ev("b")],
        );
        let items = parse_events(&p(note)).expect("parses");
        let object = items[1].atom.atom_object.as_ref().expect("a note's object");
        assert!(object.inner == "<b>n</b>" && object.body.len() == 1 && object.body[0].fmt.bold);

        for (evs, want) in [
            (vec![close_ev("p")], "</p> without an open paragraph"),
            (
                vec![open_ev("p", Vec::new())],
                "fragment ends inside an open paragraph",
            ),
            (
                p(vec![open_ev("i", Vec::new())]),
                "</p> with unclosed formatting tags",
            ),
            (
                p(vec![open_ev("sup", Vec::new()), close_ev("sub")]),
                "</sub> does not match open <sup>",
            ),
            (p(vec![text_ev("a\nb")]), NEWLINE_IN_PARAGRAPH),
            (
                p(vec![open_ev("endnote", Vec::new())]),
                "unclosed <endnote>",
            ),
            (
                p(vec![empty_ev("br", vec![valued("type", "x")])]),
                "unknown break type \"x\" (expected page or column)",
            ),
        ] {
            assert_eq!(parse_events(&evs).err().expect(want).to_string(), want);
        }
    }

    #[test]
    fn previews_cut_at_characters() {
        assert_eq!(preview(&"é".repeat(41)), format!("{}…", "é".repeat(40)));
        assert_eq!(preview(&"é".repeat(40)), "é".repeat(40));
    }
}
