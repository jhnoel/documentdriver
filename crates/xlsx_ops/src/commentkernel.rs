use gostd::errors;
use gostd::strconv::itoa;
use ooxml_splice::Writer;
use ooxml_xmlscan::Edit;
use std::borrow::Cow;

/// CommentElement returns a <comment> in prefix p ("" or "x:") on cell
/// ref by author authorID, its text one <t> (xml:space preserve; the
/// _xHHHH_ escape for characters XML cannot carry, sml.EscapeX).
pub fn comment_element(
    p: &str,
    ref_: &str,
    author_id: i64,
    text: &str,
) -> std::result::Result<String, gostd::Error> {
    let mut w = Writer::default();
    w.start(&format!("{p}comment"));
    w.attr("ref", ref_);
    w.attr("authorId", &itoa(author_id));
    text_element(&mut w, p, text);
    w.end();
    w.string()
}

/// textElement writes a comment's <text> holding text.
pub(crate) fn text_element(w: &mut ooxml_splice::Writer, p: &str, text: &str) {
    w.start(&format!("{p}text"));
    w.start(&format!("{p}t"));
    w.attr("xml:space", "preserve");
    w.text(&xlsx_sml::escape_x(text));
    w.end();
    w.end();
}

/// NewComments returns a comments part in namespace ns with one author
/// and one comment (CommentElement), as Excel lays one out.
pub fn new_comments(
    ns: &str,
    author: &str,
    ref_: &str,
    text: &str,
) -> std::result::Result<String, gostd::Error> {
    let c = comment_element("", ref_, 0, text)?;
    let a = author_element("", author)?;
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<comments xmlns=\"{}\"><authors>{a}</authors><commentList>{c}</commentList></comments>",
        ooxml_xmlscan::escape_attr(ns, b'"')
    ))
}

/// AuthorElement returns an <author> in prefix p holding name.
pub fn author_element(p: &str, name: &str) -> std::result::Result<String, gostd::Error> {
    let mut w = Writer::default();
    w.start(&format!("{p}author"));
    w.text(&xlsx_sml::escape_x(name));
    w.end();
    w.string()
}

/// CommentsAdd returns the comments part xml (read as part) with comment
/// (a CommentElement) put into the commentList in row-major order:
/// before the first comment on a later cell (row, col), or last. When
/// author is not "", that <author> is appended to the authors list.
/// Self-closing lists are replaced by lists with content.
pub fn comments_add(
    xml: &str,
    part: &xlsx_sheet::CommentsPart,
    row: i64,
    col: i64,
    comment: &str,
    author: &str,
) -> std::result::Result<String, gostd::Error> {
    let mut edits = Vec::new();
    if !author.is_empty() {
        if part.authors_empty {
            let (open, closing) = tag_pair(&format!("{}authors", part.prefix))?;
            edits.push(Edit {
                start: part.authors_at,
                end: part.authors_end,
                text: open + author + &closing,
            });
        } else {
            edits.push(Edit {
                start: part.authors_at,
                end: part.authors_at,
                text: author.to_string(),
            });
        }
    }
    if part.list_empty {
        let (open, closing) = tag_pair(&format!("{}commentList", part.prefix))?;
        edits.push(Edit {
            start: part.list_at,
            end: part.list_end,
            text: open + comment + &closing,
        });
        return ooxml_xmlscan::apply(xml, &mut edits);
    }
    let at = part
        .comments
        .iter()
        .find(|c| c.cell_ok && (c.row > row || c.row == row && c.col > col))
        .map_or(part.list_at, |c| c.start);
    edits.push(Edit {
        start: at,
        end: at,
        text: comment.to_string(),
    });
    ooxml_xmlscan::apply(xml, &mut edits)
}

/// CommentsSetText returns the comments part xml with comment i's <text>
/// element (its first text child) replaced by one holding text, in that
/// element's prefix; the comment's attributes and its other children
/// (commentPr) are kept. A comment without a text child gets one, in the
/// comment's prefix, as its first child.
pub fn comments_set_text(
    xml: &str,
    part: &xlsx_sheet::CommentsPart,
    i: i64,
    text: &str,
) -> std::result::Result<String, gostd::Error> {
    let c = &part.comments[i as usize];
    let (start, end) = (c.start as usize, c.end as usize);
    let src = &xml[start..end];
    let t = match ooxml_xmlscan::next(src, 0) {
        Ok(t) if t.is_element() => t,
        _ => return Err(errors::new("ops: the comment's start tag does not lex")),
    };
    let name = t.name(src);
    let p = &name[..name.len() - t.local(src).len()];
    if t.kind == ooxml_xmlscan::Kind::EmptyTag {
        let repl = text_string(p, text)?;
        let (_, closing) = tag_pair(name)?;
        let open = src[..t.end as usize - 2].trim_end_matches([' ', '\t', '\r', '\n']);
        return Ok([&xml[..start], open, ">", &repl, &closing, &xml[end..]].concat());
    }
    let (content_end, _) = ooxml_xmlscan::element_end(src, t)?;
    let mut k = t.end;
    while k < content_end {
        let child = ooxml_xmlscan::next(src, k)?;
        if !child.is_element() {
            k = child.end;
            continue;
        }
        let (_, child_end) = ooxml_xmlscan::element_end(src, child)?;
        if child.local(src) == "text" {
            let q = child.name(src);
            let repl = text_string(&q[..q.len() - "text".len()], text)?;
            return Ok([
                &xml[..start + child.start as usize],
                &repl,
                &xml[start + child_end as usize..],
            ]
            .concat());
        }
        k = child_end;
    }
    let repl = text_string(p, text)?;
    let at = start + t.end as usize;
    Ok([&xml[..at], &repl, &xml[at..]].concat())
}

/// tagPair returns the start and end tags of an element named name
/// with no attributes, written by splice.Writer, for wrapping content
/// that is already XML.
pub(crate) fn tag_pair(name: &str) -> std::result::Result<(String, String), gostd::Error> {
    let mut w = Writer::default();
    w.start(name);
    w.text("x");
    w.end();
    let s = w.string()?;
    let n = name.len() + 2;
    Ok((s[..n].to_string(), s[n + 1..].to_string()))
}

/// textString returns textElement's <text> in prefix p as a string.
pub(crate) fn text_string(p: &str, text: &str) -> std::result::Result<String, gostd::Error> {
    let mut w = Writer::default();
    text_element(&mut w, p, text);
    w.string()
}

/// CommentsDelete returns the comments part xml with comment i taken
/// out; with dropAuthor, the last <author> too (the deleted comment's,
/// which no other comment names: no authorId shifts).
pub fn comments_delete(
    xml: &str,
    part: &xlsx_sheet::CommentsPart,
    i: i64,
    drop_author: bool,
) -> std::result::Result<String, gostd::Error> {
    let c = &part.comments[i as usize];
    let mut edits = Vec::new();
    if drop_author && let Some(a) = part.author_spans.last() {
        edits.push(Edit {
            start: a[0],
            end: a[1],
            text: String::new(),
        });
    }
    edits.push(Edit {
        start: c.start,
        end: c.end,
        text: String::new(),
    });
    ooxml_xmlscan::apply(xml, &mut edits)
}

/// AuthorUnused reports whether comment i's author is the last of the
/// authors list and no other comment names it, so that deleting the
/// comment may drop it.
pub fn author_unused(part: &xlsx_sheet::CommentsPart, i: i64) -> bool {
    let c = &part.comments[i as usize];
    if !c.author_ok || c.author_id != part.authors.len() as i64 - 1 {
        return false;
    }
    !part
        .comments
        .iter()
        .enumerate()
        .any(|(j, o)| j as i64 != i && (!o.author_ok || o.author_id == c.author_id))
}

/// The note shape's geometry. Excel anchors a new note one column to the
/// right of its cell and one row up (x:Anchor: left column, offset, top
/// row, offset, right column, offset, bottom row, offset; 0-based
/// columns and rows, offsets in pixels), two columns wide and four rows
/// high: apache-poi 45544.xlsx and 64759.xlsx, and closedxml
/// CommentAndButton.xlsx ("1, 15, 0, 2, 3, 15, 4, 5" for a note on A1).
/// Its size is Excel 2007's (45544.xlsx: width:96pt;height:55.5pt).
pub(crate) const NOTE_WIDTH: &str = "96pt";

/// The note shape's geometry. Excel anchors a new note one column to the
/// right of its cell and one row up (x:Anchor: left column, offset, top
/// row, offset, right column, offset, bottom row, offset; 0-based
/// columns and rows, offsets in pixels), two columns wide and four rows
/// high: apache-poi 45544.xlsx and 64759.xlsx, and closedxml
/// CommentAndButton.xlsx ("1, 15, 0, 2, 3, 15, 4, 5" for a note on A1).
/// Its size is Excel 2007's (45544.xlsx: width:96pt;height:55.5pt).
pub(crate) const NOTE_HEIGHT: &str = "55.5pt";

pub(crate) const MAX_ROW0: i64 = 1048575;

pub(crate) const MAX_COL0: i64 = 16383;

/// NoteAnchor returns the x:Anchor text of a new note on cell (row, col)
/// (1-based): Excel's placement, moved left or up where the grid ends.
pub fn note_anchor(row: i64, col: i64) -> String {
    let (c0, r0) = (col - 1, row - 1);
    let (mut left, mut right) = (c0 + 1, c0 + 3);
    if right > MAX_COL0 {
        (left, right) = (c0 - 3, c0 - 1);
    }
    let mut top = (r0 - 1).max(0);
    let mut bottom = top + 4;
    if bottom > MAX_ROW0 {
        (top, bottom) = (r0 - 4, r0);
    }
    let (top_off, bottom_off) = if r0 == 0 { (2, 5) } else { (10, 4) };
    format!("{left}, 15, {top}, {top_off}, {right}, 15, {bottom}, {bottom_off}")
}

/// vmlPrefixes are the prefixes a note is written in: of the VML, Office
/// and Excel namespaces, and whether the new elements declare them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VmlPrefixes<'a> {
    pub(crate) v: &'a str,
    pub(crate) o: &'a str,
    pub(crate) x: &'a str,
    pub(crate) declare: bool,
}

impl VmlPrefixes<'_> {
    /// decls adds the three namespace declarations to the element w just
    /// opened, when p.declare.
    pub(crate) fn decls(&self, w: &mut ooxml_splice::Writer) {
        if self.declare {
            w.attr(&format!("xmlns:{}", self.v), xlsx_sml::NSVML);
            w.attr(&format!("xmlns:{}", self.o), xlsx_sml::NSVML_OFFICE);
            w.attr(&format!("xmlns:{}", self.x), xlsx_sml::NSVML_EXCEL);
        }
    }
}

/// leaf writes the empty element name with attrs (name, value pairs).
pub(crate) fn leaf(w: &mut ooxml_splice::Writer, name: &str, attrs: &[(&str, &str)]) {
    w.start(name);
    for (k, v) in attrs {
        w.attr(k, v);
    }
    w.end();
}

/// textLeaf writes element name holding text.
pub(crate) fn text_leaf(w: &mut ooxml_splice::Writer, name: &str, text: &str) {
    w.start(name);
    w.text(text);
    w.end();
}

/// noteShapeType writes the v:shapetype Excel's notes use (_x0000_t202,
/// a text box), laid out as Excel writes it (45544.xlsx).
pub(crate) fn note_shape_type(w: &mut ooxml_splice::Writer, p: &VmlPrefixes) {
    let VmlPrefixes { v, o, .. } = *p;
    w.start(&format!("{v}:shapetype"));
    p.decls(w);
    w.attr("id", "_x0000_t202");
    w.attr("coordsize", "21600,21600");
    w.attr(&format!("{o}:spt"), "202");
    w.attr("path", "m,l,21600r21600,l21600,xe");
    w.text("\n  ");
    leaf(w, &format!("{v}:stroke"), &[("joinstyle", "miter")]);
    w.text("\n  ");
    leaf(
        w,
        &format!("{v}:path"),
        &[
            ("gradientshapeok", "t"),
            (&format!("{o}:connecttype"), "rect"),
        ],
    );
    w.text("\n ");
    w.end();
}

/// noteShape writes the v:shape of a hidden note on cell (row, col)
/// (1-based) with shape id _x0000_s<id> and z-index z, as Excel 2007
/// writes one (45544.xlsx) without the margins of its style, which Excel
/// derives from column widths the tool does not compute (x:Anchor
/// places the note). The empty text box div is written self-closed (as
/// openpyxl's vba-comments-saved.xlsm has it).
pub(crate) fn note_shape(
    w: &mut ooxml_splice::Writer,
    p: &VmlPrefixes,
    id: i64,
    z: i64,
    row: i64,
    col: i64,
) {
    let VmlPrefixes { v, o, x, .. } = *p;
    w.start(&format!("{v}:shape"));
    p.decls(w);
    w.attr("id", &format!("_x0000_s{id}"));
    w.attr("type", "#_x0000_t202");
    w.attr("style", &format!("position:absolute;width:{NOTE_WIDTH};height:{NOTE_HEIGHT};z-index:{z};visibility:hidden"));
    w.attr("fillcolor", "#ffffe1");
    w.attr(&format!("{o}:insetmode"), "auto");
    w.text("\n  ");
    leaf(w, &format!("{v}:fill"), &[("color2", "#ffffe1")]);
    w.text("\n  ");
    leaf(
        w,
        &format!("{v}:shadow"),
        &[("on", "t"), ("color", "black"), ("obscured", "t")],
    );
    w.text("\n  ");
    leaf(
        w,
        &format!("{v}:path"),
        &[(&format!("{o}:connecttype"), "none")],
    );
    w.text("\n  ");
    w.start(&format!("{v}:textbox"));
    w.attr("style", "mso-direction-alt:auto");
    w.text("\n   ");
    leaf(w, "div", &[("style", "text-align:left")]);
    w.text("\n  ");
    w.end();
    w.text("\n  ");
    w.start(&format!("{x}:ClientData"));
    w.attr("ObjectType", "Note");
    w.text("\n   ");
    leaf(w, &format!("{x}:MoveWithCells"), &[]);
    w.text("\n   ");
    leaf(w, &format!("{x}:SizeWithCells"), &[]);
    w.text("\n   ");
    text_leaf(
        w,
        &format!("{x}:Anchor"),
        &format!("\n    {}", note_anchor(row, col)),
    );
    w.text("\n   ");
    text_leaf(w, &format!("{x}:AutoFill"), "False");
    w.text("\n   ");
    text_leaf(w, &format!("{x}:Row"), &itoa(row - 1));
    w.text("\n   ");
    text_leaf(w, &format!("{x}:Column"), &itoa(col - 1));
    w.text("\n  ");
    w.end();
    w.text("\n ");
    w.end();
}

/// NewVML returns a VML drawing with id block idmap holding the note
/// shape of cell (row, col), as Excel lays one out (45544.xlsx).
pub fn new_vml(idmap: i64, row: i64, col: i64) -> std::result::Result<String, gostd::Error> {
    let mut p = VmlPrefixes {
        v: "v",
        o: "o",
        x: "x",
        declare: true,
    };
    let mut w = Writer::default();
    w.start("xml");
    p.decls(&mut w);
    w.text("\n ");
    w.start("o:shapelayout");
    w.attr("v:ext", "edit");
    w.text("\n  ");
    leaf(
        &mut w,
        "o:idmap",
        &[("v:ext", "edit"), ("data", &itoa(idmap))],
    );
    w.text("\n ");
    w.end();
    p.declare = false;
    note_shape_type(&mut w, &p);
    note_shape(
        &mut w,
        &p,
        idmap.wrapping_mul(1024).wrapping_add(1),
        1,
        row,
        col,
    );
    w.end();
    w.string()
}

/// VMLAddNote returns the VML drawing xml (read as m) with a note shape
/// for cell (row, col) appended (and the note shape type before it when
/// the drawing has none). The shape id is one past the largest the
/// drawing uses, or the first of its first id block (1025 without one),
/// moved past the ids its grouped and named shapes have (VML.other_ids);
/// an id outside the drawing's id blocks is an error (the caller
/// refuses). A drawing whose root does not declare the VML, Office and
/// Excel namespaces (ClosedXML declares them on each shape: corpus
/// closedxml AddingComments.xlsx) gets them declared on the new
/// elements, as that drawing does.
pub fn vml_add_note(
    xml: &str,
    m: &xlsx_sheet::VML,
    row: i64,
    col: i64,
    fresh: i64,
) -> std::result::Result<String, gostd::Error> {
    let mut p = VmlPrefixes {
        v: &m.v,
        o: &m.o,
        x: &m.x,
        declare: false,
    };
    if p.v.is_empty() || p.o.is_empty() || p.x.is_empty() {
        p = VmlPrefixes {
            v: "v",
            o: "o",
            x: "x",
            declare: true,
        };
    }
    let mut id = m.max_shape_id.wrapping_add(1);
    if m.id_map.is_empty() {
        id = id.max(fresh);
    } else if m.max_shape_id == 0 {
        id = m.id_map[0].wrapping_mul(1024).wrapping_add(1);
    }
    let taken: std::collections::HashSet<i64> = m.other_ids.iter().copied().collect();
    while taken.contains(&id) {
        id = id.wrapping_add(1);
    }
    let in_block = |b: i64| id >= b.wrapping_mul(1024) && id < b.wrapping_add(1).wrapping_mul(1024);
    if !m.id_map.is_empty() && !m.id_map.iter().any(|&b| in_block(b)) {
        return Err(errors::new(
            "the VML drawing has no free shape id in its id blocks",
        ));
    }
    let mut w = Writer::default();
    if !m.note_type {
        note_shape_type(&mut w, &p);
    }
    note_shape(&mut w, &p, id, m.shapes.len() as i64 + 1, row, col);
    let add = w.string()?;
    let (head, tail) = xml.split_at(m.content_end as usize);
    Ok([head, &add, tail].concat())
}

/// VMLDeleteNotes returns the VML drawing xml (read as m) with every
/// note shape on cell (row, col) taken out, and how many went. When no
/// shape left is of the note type (#_x0000_t202), its v:shapetype goes
/// too, so that a note added and deleted leaves the drawing as it was.
pub fn vml_delete_notes<'a>(
    xml: &'a str,
    m: &xlsx_sheet::VML,
    row: i64,
    col: i64,
) -> std::result::Result<(Cow<'a, str>, i64), gostd::Error> {
    let (mut edits, n) = vml_drop_notes(m, |r, c| (r, c) == (row, col));
    if n == 0 {
        return Ok((Cow::Borrowed(xml), 0));
    }
    let out = ooxml_xmlscan::apply(xml, &mut edits)?;
    Ok((Cow::Owned(out), n as i64))
}

/// vml_drop_notes are the edits that take out of the VML drawing m each note
/// shape on a cell gone accepts, and how many there are. When they leave no
/// shape of the note type, its v:shapetype goes too.
pub(crate) fn vml_drop_notes(
    m: &xlsx_sheet::VML,
    gone: impl Fn(i64, i64) -> bool,
) -> (Vec<Edit>, usize) {
    let out = |start, end| Edit {
        start,
        end,
        text: String::new(),
    };
    let mut edits = Vec::new();
    let mut typed = 0;
    for s in &m.shapes {
        if s.note && s.cell_ok && gone(s.row, s.col) {
            edits.push(out(s.start, s.end));
        } else if s.type_ == "#_x0000_t202" {
            typed += 1;
        }
    }
    let n = edits.len();
    if n > 0 && m.note_type && typed == 0 {
        edits.push(out(m.note_type_start, m.note_type_end));
    }
    (edits, n)
}

/// VMLIDBlocks returns the o:idmap data blocks of a VML drawing, read as
/// tokens (xmlscan) so that a drawing that is not well-formed XML (an
/// unclosed <br>) still gives its blocks. A data value that is not a
/// list of numbers, or a token that does not lex, is an error.
pub fn vmlid_blocks(xml: &str) -> std::result::Result<Vec<i64>, gostd::Error> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < xml.len() as i64 {
        let t = ooxml_xmlscan::next(xml, i)?;
        if t.is_element()
            && t.local(xml) == "idmap"
            && let Some(a) = ooxml_xmlscan::find_attr(xml, t, "data")
        {
            let data = a.value(xml);
            for f in data.split([',', ' ']).filter(|f| !f.is_empty()) {
                match gostd::strconv::atoi(f) {
                    Ok(k) if k >= 0 => out.push(k),
                    _ => {
                        return Err(errors::new(format!(
                            "ops: VML idmap data {}",
                            gostd::strconv::quote(&data)
                        )));
                    }
                }
            }
        }
        i = t.end;
    }
    Ok(out)
}

/// CommentRef is the ref a comment on cell (row, col) stores ("B2").
pub fn comment_ref(row: i64, col: i64) -> String {
    xlsx_formula::FormulaCell {
        row,
        col,
        ..Default::default()
    }
    .string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Excel's placement, moved left or up at the grid's edges.
    #[test]
    fn note_anchor_placement() {
        for (row, col, want) in [
            (1, 1, "1, 15, 0, 2, 3, 15, 4, 5"),
            (2, 2, "2, 15, 0, 10, 4, 15, 4, 4"),
            (10, 3, "3, 15, 8, 10, 5, 15, 12, 4"),
            (
                1048576,
                16384,
                "16380, 15, 1048571, 10, 16382, 15, 1048575, 4",
            ),
            (
                1048574,
                16382,
                "16378, 15, 1048569, 10, 16380, 15, 1048573, 4",
            ),
        ] {
            assert_eq!(note_anchor(row, col), want, "({row}, {col})");
        }
    }

    /// A comments part with comments on B2 and D4.
    const COMMENTS: &str = concat!(
        r#"<comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>Ada</author><author>Bob</author></authors><commentList>"#,
        r#"<comment ref="B2" authorId="0"><text><t>b</t></text></comment><comment ref="D4" authorId="1"><text><r><t>d</t></r></text><commentPr/></comment></commentList></comments>"#
    );

    fn refs(x: &str) -> String {
        let p = xlsx_sheet::read_comments(x).unwrap();
        let shown: Vec<_> = p
            .comments
            .iter()
            .map(|c| format!("{}:{}:{}", c.ref_, p.authors[c.author_id as usize], c.text))
            .collect();
        shown.join(" ")
    }

    /// Add keeps row-major order and appends a new author; set replaces
    /// only the text child; delete drops the last author only when no
    /// other comment names it.
    #[test]
    fn comments_kernel() {
        let part = xlsx_sheet::read_comments(COMMENTS).unwrap();
        for (row, col, author, want) in [
            (1, 5, "", "E1:Ada:n B2:Ada:b D4:Bob:d"),
            (2, 3, "", "B2:Ada:b C2:Ada:n D4:Bob:d"),
            (4, 3, "", "B2:Ada:b C4:Ada:n D4:Bob:d"),
            (9, 1, "Cy", "B2:Ada:b D4:Bob:d A9:Cy:n"),
        ] {
            let (id, auth) = if author.is_empty() {
                (0, String::new())
            } else {
                (2, author_element("", author).unwrap())
            };
            let el = comment_element("", &comment_ref(row, col), id, "n").unwrap();
            let out = comments_add(COMMENTS, &part, row, col, &el, &auth).unwrap();
            assert_eq!(refs(&out), want);
        }
        let out = comments_set_text(COMMENTS, &part, 1, "new <&>").unwrap();
        let want = r#"<comment ref="D4" authorId="1"><text><t xml:space="preserve">new &lt;&amp;&gt;</t></text><commentPr/></comment>"#;
        assert!(out.contains(want), "{out}");
        assert!(author_unused(&part, 1) && !author_unused(&part, 0));
        let out = comments_delete(COMMENTS, &part, 1, true).unwrap();
        assert_eq!(refs(&out), "B2:Ada:b");
        assert!(!out.contains("Bob"), "{out}");
    }

    /// A comment without a text child gets one; self-closing lists open.
    #[test]
    fn comments_self_closing() {
        let xml = r#"<x:comments xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:authors/><x:commentList/></x:comments>"#;
        let part = xlsx_sheet::read_comments(xml).unwrap();
        let el = comment_element(&part.prefix, "A1", 0, "n").unwrap();
        let out = comments_add(
            xml,
            &part,
            1,
            1,
            &el,
            &author_element(&part.prefix, "Ada").unwrap(),
        )
        .unwrap();
        assert_eq!(refs(&out), "A1:Ada:n");
        let xml = out.replace(&el, r#"<x:comment ref="A1" authorId="0" />"#);
        let part = xlsx_sheet::read_comments(&xml).unwrap();
        let out = comments_set_text(&xml, &part, 0, "é").unwrap();
        let want = r#"<x:comment ref="A1" authorId="0"><x:text><x:t xml:space="preserve">é</x:t></x:text></x:comment>"#;
        assert!(out.contains(want), "{out}");
    }

    /// A drawing with id block 2 and a note on B2 (_x0000_s2049).
    const DRAWING: &str = concat!(
        r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel">"#,
        r#"<o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="2"/></o:shapelayout>"#,
        r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"/>"#,
        r##"<v:shape id="_x0000_s2049" type="#_x0000_t202"><x:ClientData ObjectType="Note"><x:Row>1</x:Row><x:Column>1</x:Column></x:ClientData></v:shape></xml>"##
    );

    /// A note gets the next id in the drawing's block, the fresh id in a
    /// drawing without blocks, and is refused past its blocks; deleting
    /// the last note of the note type drops the type.
    #[test]
    fn vml_kernel() {
        let read = |x: &str| xlsx_sheet::read_vml(x).unwrap();
        let out = vml_add_note(DRAWING, &read(DRAWING), 3, 3, 9999).unwrap();
        assert!(
            out.contains(r#"id="_x0000_s2050""#) && out.matches("<v:shapetype").count() == 1,
            "{out}"
        );
        let (back, n) = vml_delete_notes(&out, &read(&out), 3, 3).unwrap();
        assert_eq!((back.as_ref(), n), (DRAWING, 1));
        let (none, n) = vml_delete_notes(DRAWING, &read(DRAWING), 5, 5).unwrap();
        assert_eq!((none.as_ref(), n), (DRAWING, 0));
        let (b2, n) = vml_delete_notes(DRAWING, &read(DRAWING), 2, 2).unwrap();
        assert!(
            n == 1 && !b2.contains("_x0000_t202") && !b2.contains("v:shape "),
            "{b2}"
        );
        let full = DRAWING.replace(r#"id="_x0000_s2049""#, r#"id="_x0000_s3071""#);
        assert!(vml_add_note(&full, &read(&full), 3, 3, 0).is_err());
        let bare =
            r#"<xml><v:shape xmlns:v="urn:schemas-microsoft-com:vml" id="_x0000_s7"/></xml>"#;
        let out = vml_add_note(bare, &read(bare), 1, 1, 3073).unwrap();
        let want = r#"<v:shape xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel" id="_x0000_s3073""#;
        assert!(out.contains(want), "{out}");
        read(&out);
        assert_eq!(
            vmlid_blocks(r#"<xml><o:idmap data="1, 3,7"/><br></xml>"#).unwrap(),
            [1, 3, 7]
        );
        assert!(vmlid_blocks(r#"<xml><o:idmap data="x"/></xml>"#).is_err());
    }
}
