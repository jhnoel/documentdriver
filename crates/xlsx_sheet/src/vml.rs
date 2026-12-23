use crate::*;
use gostd::errors::new as new_error;
use gostd::{errorf, fmt::q, strconv, strings};
use ooxml_tree::{ScanNode, ScanStack, ScanVisitor};
use xlsx_sml::{NSVML, NSVML_EXCEL, NSVML_OFFICE};

/// VMLShape is one top-level element of a VML drawing other than
/// o:shapelayout and v:shapetype.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VMLShape {
    /// Start and End are its byte span.
    pub start: i64,
    pub end: i64,
    /// Note is true for a shape whose x:ClientData has ObjectType Note;
    /// Row and Col are its x:Row and x:Column plus one (1-based, as a
    /// Comment's), CellOK whether both parsed.
    pub note: bool,
    pub row: i64,
    pub col: i64,
    pub cell_ok: bool,
    /// Type is the shape's type attribute ("#_x0000_t202"), "" when
    /// absent.
    pub type_: String,
}

/// VML is a VML drawing read by ReadVML. Offsets are into its text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VML {
    /// V, O and X are the prefixes the root declares for the VML, Office
    /// and Excel namespaces ("" when it declares none).
    pub v: String,
    pub o: String,
    pub x: String,
    /// ContentEnd is the start of the root's end tag, where a new shape
    /// goes.
    pub content_end: i64,
    /// IDMap are the o:idmap data blocks; MaxShapeID is the largest N
    /// of the shape ids _x0000_sN (0 for none).
    pub id_map: Vec<i64>,
    pub max_shape_id: i64,
    /// OtherIDs are the N of the other ids of that form: those of shapes
    /// inside a group and of o:spid attributes, which name a shape whose
    /// id attribute is its name.
    pub other_ids: Vec<i64>,
    /// NoteType is true when a v:shapetype has id _x0000_t202 (the
    /// text-box type Excel's notes use); NoteTypeStart and NoteTypeEnd
    /// are the first such element's span.
    pub note_type: bool,
    pub note_type_start: i64,
    pub note_type_end: i64,
    /// Shapes are the root's other children, in order.
    pub shapes: Vec<VMLShape>,
}

impl VML {
    /// Note returns the index of the note shape on cell (row, col)
    /// (1-based), or -1; n counts the note shapes on it.
    pub fn note(&self, row: i64, col: i64) -> (i64, i64) {
        let mut found = (-1, 0);
        for (k, s) in self.shapes.iter().enumerate() {
            if s.note && s.cell_ok && s.row == row && s.col == col {
                if found.0 < 0 {
                    found.0 = k as i64;
                }
                found.1 += 1;
            }
        }
        found
    }
}

/// ReadVML reads xml, a VML drawing. Errors: xml that is not well-formed
/// XML, a root other than an unprefixed xml element (or a self-closing
/// one), an o:idmap whose data is not a list of numbers, or a note shape
/// whose x:Row or x:Column is not a number.
pub fn read_vml(xml: &str) -> std::result::Result<VML, gostd::Error> {
    let mut v = VmlVisitor::default();
    ooxml_tree::scan_borrowed(xml, &mut v)?;
    if let Some(err) = v.err {
        return Err(err);
    }
    if !v.root {
        return Err(new_error("sheet: the VML drawing has no xml root"));
    }
    Ok(v.m)
}

/// vmlVisitor is ReadVML's scan.
#[derive(Clone, Debug, Default)]
pub(crate) struct VmlVisitor<'a> {
    pub(crate) ns: ScanStack<'a>,
    pub(crate) depth: i64,
    pub(crate) root: bool,
    pub(crate) m: VML,
    /// cur is the top-level shape being read; client the depth of its
    /// note ClientData (0 outside one); field the x:Row or x:Column being
    /// read.
    pub(crate) cur: VMLShape,
    pub(crate) client: i64,
    pub(crate) field: &'a str,
    pub(crate) text: String,
    pub(crate) row: String,
    pub(crate) col: String,
    /// noteType is set from the note type's start to its end.
    pub(crate) note_type: bool,
    pub(crate) err: Option<gostd::Error>,
}

impl<'a> ScanVisitor<'a> for VmlVisitor<'a> {
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.end(n)
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.leaf(n)
    }
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.start(n)
    }
}

impl<'a> VmlVisitor<'a> {
    /// Start reads the root's declarations, idmap, shapetypes and shapes.
    pub fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        self.depth += 1;
        self.other_ids(n);
        let space = self.ns.space(n);
        let local = n.local();
        if self.depth == 1 {
            if !n.prefix().is_empty() || local != "xml" {
                self.err = Some(new_error(
                    "sheet: the VML drawing's root is not an xml element",
                ));
                return Ok(());
            }
            self.root = true;
            for (prefix, uri) in n.declarations() {
                match &*uri {
                    NSVML => self.m.v = prefix.to_string(),
                    NSVML_OFFICE => self.m.o = prefix.to_string(),
                    NSVML_EXCEL => self.m.x = prefix.to_string(),
                    _ => {}
                }
            }
        } else if space == NSVML_OFFICE && local == "idmap" {
            let data = attr_in(&self.ns, n, NSVML, "data").unwrap_or_default();
            for f in strings::fields_func(&data, |r| r == ',' || r == ' ') {
                match strconv::atoi(f) {
                    Ok(k) if k >= 0 => self.m.id_map.push(k),
                    _ => {
                        self.err = Some(errorf!("sheet: VML idmap data {}", q(&data)));
                        return Ok(());
                    }
                }
            }
        } else if self.depth == 2 && space == NSVML && local == "shapetype" {
            if attr(n, "id") == "_x0000_t202" && !self.m.note_type {
                (self.m.note_type, self.note_type) = (true, true);
            }
        } else if self.depth == 2 && !(space == NSVML_OFFICE && local == "shapelayout") {
            self.cur = VMLShape {
                type_: attr(n, "type").into_owned(),
                ..Default::default()
            };
            self.row.clear();
            self.col.clear();
            if let Some(k) = shape_number(&attr(n, "id")) {
                self.m.max_shape_id = self.m.max_shape_id.max(k);
            }
        } else if self.depth > 2 && space == NSVML_EXCEL && local == "ClientData" {
            if attr(n, "ObjectType") == "Note" {
                (self.cur.note, self.client) = (true, self.depth);
            }
        } else if self.client > 0
            && self.depth == self.client + 1
            && space == NSVML_EXCEL
            && (local == "Row" || local == "Column")
        {
            self.field = local;
            self.text.clear();
        }
        Ok(())
    }
}

/// shape_number returns the N of a shape id _x0000_sN.
fn shape_number(id: &str) -> Option<i64> {
    strconv::atoi(id.strip_prefix("_x0000_s")?).ok()
}

/// attrIn returns the attribute local of n in namespace uri, or an
/// unprefixed one of that name.
pub(crate) fn attr_in(ns: &ScanStack, n: ScanNode, uri: &str, local: &str) -> Option<String> {
    ns.attr_ns(n, uri, local)
        .or_else(|| n.attr(local))
        .map(|v| v.into_owned())
}

impl<'a> VmlVisitor<'a> {
    /// other_ids records the shape numbers of n that start's shape case does
    /// not: its o:spid, and its id when it is inside a shape or group.
    fn other_ids(&mut self, n: ScanNode<'a>) {
        let spid = self.ns.attr_ns(n, NSVML_OFFICE, "spid");
        self.m
            .other_ids
            .extend(spid.and_then(|id| shape_number(&id)));
        if self.depth > 2 {
            self.m.other_ids.extend(shape_number(&attr(n, "id")));
        }
    }

    /// End records a shape and a note's row and column.
    pub fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        if !self.field.is_empty() && self.depth == self.client + 1 {
            let text = strings::trim_space(&self.text).to_string();
            if self.field == "Row" {
                self.row = text;
            } else {
                self.col = text;
            }
            self.field = "";
        } else if self.depth == self.client {
            self.client = 0;
        } else if self.depth == 2 && self.root {
            self.end_top(n);
        } else if self.depth == 1 {
            let end = n.span().1;
            let et = n.end_tag();
            if et.is_empty() {
                self.err = Some(new_error("sheet: the VML drawing's root is self-closing"));
            }
            self.m.content_end = end - et.len() as i64;
        }
        self.depth -= 1;
        self.ns.pop();
        Ok(())
    }

    /// end_top closes a child of the root: the note type or a shape.
    fn end_top(&mut self, n: ScanNode<'a>) {
        let local = n.local();
        let space = self.ns.space(n);
        let (start, end) = n.span();
        if space == NSVML && local == "shapetype" {
            if self.note_type {
                (self.m.note_type_start, self.m.note_type_end) = (start, end);
                self.note_type = false;
            }
            return;
        }
        if space == NSVML_OFFICE && local == "shapelayout" {
            return;
        }
        (self.cur.start, self.cur.end) = (start, end);
        if self.cur.note {
            match (strconv::atoi(&self.row), strconv::atoi(&self.col)) {
                (Ok(r), Ok(c)) if r >= 0 && c >= 0 => {
                    (self.cur.row, self.cur.col, self.cur.cell_ok) =
                        (r.wrapping_add(1), c.wrapping_add(1), true);
                }
                _ => {
                    self.err = Some(errorf!(
                        "sheet: a VML note's row {} or column {} is not a number",
                        q(&self.row),
                        q(&self.col)
                    ));
                }
            }
        }
        self.m.shapes.push(self.cur.clone());
    }

    /// Leaf collects x:Row and x:Column text.
    pub fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        if !self.field.is_empty() && is_text(n) {
            self.text.push_str(&n.data());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawing as Excel writes one for a note beside a form button.
    const DRAWING: &str = r##"<xml xmlns:v="urn:schemas-microsoft-com:vml"
 xmlns:o="urn:schemas-microsoft-com:office:office"
 xmlns:x="urn:schemas-microsoft-com:office:excel">
 <o:shapelayout v:ext="edit">
  <o:idmap v:ext="edit" data="1"/>
 </o:shapelayout><v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202"
  path="m,l,21600r21600,l21600,xe">
  <v:stroke joinstyle="miter"/>
 </v:shapetype><v:shape id="_x0000_s1025" type="#_x0000_t202">
  <x:ClientData ObjectType="Note">
   <x:MoveWithCells/>
   <x:Anchor>
    1, 15, 0, 2, 3, 15, 4, 5</x:Anchor>
   <x:Row>0</x:Row>
   <x:Column>0</x:Column>
  </x:ClientData>
 </v:shape><v:shape id="_x0000_s1026" type="#_x0000_t201">
  <x:ClientData ObjectType="Button">
   <x:Anchor>
    0, 37, 0, 14, 1, 24, 2, 0</x:Anchor>
  </x:ClientData>
 </v:shape></xml>"##;

    #[test]
    fn read() {
        let m = read_vml(DRAWING).unwrap();
        assert_eq!((m.v.as_str(), m.o.as_str(), m.x.as_str()), ("v", "o", "x"));
        assert_eq!(m.id_map, [1]);
        assert_eq!(m.max_shape_id, 1026);
        assert!(m.note_type);
        let span = &DRAWING[m.note_type_start as usize..m.note_type_end as usize];
        assert!(span.starts_with("<v:shapetype ") && span.ends_with("</v:shapetype>"));
        assert_eq!(m.shapes.len(), 2);
        assert!(m.shapes[0].note && !m.shapes[1].note);
        assert_eq!((m.shapes[0].row, m.shapes[0].col), (1, 1));
        assert_eq!(&DRAWING[m.content_end as usize..], "</xml>");
        assert_eq!(m.note(1, 1), (0, 1));
        assert_eq!(m.note(2, 2), (-1, 0));
    }

    #[test]
    fn refused() {
        for x in [
            DRAWING.replacen("<x:MoveWithCells/>", "<br>", 1),
            DRAWING.replacen(r#"data="1""#, r#"data="one""#, 1),
            DRAWING.replacen("<x:Row>0</x:Row>", "<x:Row>r</x:Row>", 1),
            "<xml/>".to_string(),
            r#"<v:xml xmlns:v="urn:schemas-microsoft-com:vml"></v:xml>"#.to_string(),
        ] {
            assert!(read_vml(&x).is_err(), "read {x}");
        }
    }
}
