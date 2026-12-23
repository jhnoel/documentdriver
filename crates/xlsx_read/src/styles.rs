use crate::*;
use gostd::Result;
use ooxml_tree::Document;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Styles is what read needs of styles.xml: the number format of each
/// cellXfs entry, classified. Its memory is O(cellXfs).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Styles {
    pub(crate) kinds: Vec<xlsx_numfmt::Kind>,
    pub(crate) codes: Vec<Rc<str>>,
    /// lists are the stored bytes cellfmt.Of reads, for --detail styles;
    /// formats caches its answer by cellXfs index.
    pub(crate) lists: xlsx_cellfmt::Lists,
    pub(crate) formats: RefCell<HashMap<i64, Rc<CellFormat>>>,
}

/// The format as results show it: colours as #RRGGBB, enumerated values
/// in snake_case.
pub(crate) fn shown_format(f: xlsx_cellfmt::Format) -> xlsx_cellfmt::Format {
    let hex = |c: Option<String>| c.map(|c| format!("#{c}"));
    let word = |w: Option<String>| w.map(|w| cli::snake(&w));
    xlsx_cellfmt::Format {
        color: hex(f.color),
        fill: hex(f.fill),
        border_color: hex(f.border_color),
        align: word(f.align),
        valign: word(f.valign),
        border: word(f.border),
        ..f
    }
}

/// cellFormat is one cellXfs entry's cellfmt.Of answer, with its
/// grouping key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CellFormat {
    pub(crate) format: xlsx_cellfmt::Format,
    pub(crate) key: String,
    pub(crate) reasons: Vec<String>,
}

impl Styles {
    /// format returns cellXfs entry xf's format in range.format's fields and
    /// the reasons for fields it leaves out (cellfmt.Of), computed once per
    /// entry. A nil s (no styles part) is the default format.
    pub(crate) fn format(&self, xf: i64) -> Rc<CellFormat> {
        if let Some(f) = self.formats.borrow().get(&xf) {
            return f.clone();
        }
        let (format, reasons) = xlsx_cellfmt::of(&self.lists, xf);
        let key = if format.empty() {
            String::new()
        } else {
            format.key()
        };
        let cf = Rc::new(CellFormat {
            format: shown_format(format),
            key,
            reasons,
        });
        self.formats.borrow_mut().insert(xf, cf.clone());
        cf
    }
}

/// parseStyles reads a parsed styles part: numFmts/numFmt (numFmtId,
/// formatCode; a custom id overrides a built-in one, as Excel does) and
/// cellXfs/xf@numFmtId in index order (sml.Entries: an
/// mc:AlternateContent entry is its Fallback's xf; absent is 0). Each xf's code is the
/// custom format of its id, else numfmt.BuiltIn(id), else "" (an id with
/// no format is General); its kind is numfmt.Classify(code), General for
/// "". Elements in other namespaces are ignored; both main namespaces
/// are read. It never fails on content: a numFmtId that does not parse is
/// treated as 0. It fails when root is not a <styleSheet>, and when a
/// list's entries cannot be indexed (cellfmt.Lists.Ambiguous): every
/// style index after it would be a guess.
pub(crate) fn parse_styles(doc: Document) -> Result<Rc<Styles>> {
    let root = match doc.root() {
        Some(root) if xlsx_sml::is_main(root.space()) && root.local() == "styleSheet" => root,
        _ => gostd::bail!("styles: the part has no styleSheet root"),
    };
    let mut custom: HashMap<u64, Rc<str>> = HashMap::new();
    if let Some(fmts) = xlsx_sml::main_child(root, "numFmts") {
        for n in fmts.elements_seq() {
            if !xlsx_sml::is_main(n.space()) || n.local() != "numFmt" {
                continue;
            }
            let id = format_id(&n.attr("numFmtId").unwrap_or_default());
            custom.insert(id, n.attr("formatCode").unwrap_or_default().into());
        }
    }
    let mut s = Styles {
        lists: xlsx_cellfmt::read_lists(root),
        ..Styles::default()
    };
    if !s.lists.ambiguous.is_empty() {
        gostd::bail!(
            "styles: {} holds an mc:AlternateContent whose branches differ in entries",
            s.lists.ambiguous
        );
    }
    if let Some(xfs) = xlsx_sml::main_child(root, "cellXfs") {
        let (entries, _) = xlsx_sml::entries(xfs, "xf"); // ok: Ambiguous is ""
        for n in entries {
            let id = format_id(&n.attr("numFmtId").unwrap_or_default());
            let code = match custom.get(&id) {
                Some(code) => code.clone(),
                None if id <= i32::MAX as u64 => {
                    xlsx_numfmt::built_in(id as i64).unwrap_or_default().into()
                }
                None => "".into(),
            };
            s.kinds.push(if code.is_empty() {
                xlsx_numfmt::Kind::General
            } else {
                xlsx_numfmt::classify(&code)
            });
            s.codes.push(code);
        }
    }
    Ok(Rc::new(s))
}

impl Styles {
    /// Kind returns the classified number format of cellXfs entry xf, and its
    /// code (for a note's reason, cut to 64 bytes by the caller). ok is false
    /// when s is nil (no styles part, or unreadable) or xf is out of range;
    /// the caller then treats the cell as General (shows the number) and
    /// adds a note only when s is non-nil and xf is out of range ("style
    /// index N is not in cellXfs").
    pub fn kind(&self, xf: i64) -> Option<(xlsx_numfmt::Kind, Rc<str>)> {
        let i = usize::try_from(xf).ok()?;
        Some((*self.kinds.get(i)?, self.codes.get(i)?.clone()))
    }
}

impl Book {
    /// Styles returns the workbook's styles, parsed on first use (the
    /// workbook's RelStyles target, Part.Tree, parseStyles). It is nil when
    /// the workbook has no styles part, or when it is unreadable (a NotePart
    /// note: "dates are shown as numbers").
    pub fn styles(&self) -> Option<Rc<Styles>> {
        if self.styles_done.replace(true) {
            self.styles_note.tell(&self.notes);
            return self.styles.borrow().clone();
        }
        let part = self.target(ooxml_ctypes::REL_STYLES);
        if part.is_empty() {
            return None;
        }
        match self.part_tree(&part).and_then(parse_styles) {
            Ok(styles) => *self.styles.borrow_mut() = Some(styles),
            Err(err) => {
                self.record_limit(&err);
                self.styles_note.fail(
                    &self.notes,
                    &part,
                    "the styles part cannot be read; dates are shown as numbers",
                );
            }
        }
        self.styles.borrow().clone()
    }
}

/// formatID parses an unsigned numFmtId, treating an unreadable id as 0.
pub(crate) fn format_id(text: &str) -> u64 {
    gostd::strconv::parse_uint(text, 10, 32).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_numfmt::Kind;

    #[test]
    fn styles_part() {
        let s = parse_styles(
            ooxml_tree::parse_string(
                r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="3"><numFmt numFmtId="14" formatCode="yyyy-mm-dd"/><numFmt numFmtId="164" formatCode="[h]:mm"/><numFmt numFmtId="165" formatCode="yyyy-mm-dd hh:mm"/></numFmts><cellXfs count="8"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="22"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="9"/><xf numFmtId="49"/><xf numFmtId="9999"/></cellXfs></styleSheet>"#,
            )
            .unwrap(),
        )
        .unwrap();
        let want = [
            Kind::General,
            Kind::Date,
            Kind::DateTime,
            Kind::Duration,
            Kind::DateTime,
            Kind::Number,
            Kind::Text,
            Kind::General,
        ];
        for (xf, want) in (0..).zip(want) {
            assert_eq!(s.kind(xf).map(|(k, _)| k), Some(want), "xf {xf}");
        }
        assert_eq!(s.kind(3).map(|(_, code)| code).as_deref(), Some("[h]:mm"));
        assert!(s.kind(8).is_none() && s.kind(-1).is_none());
        assert!(parse_styles(ooxml_tree::parse_string("<other/>").unwrap()).is_err());
    }

    #[test]
    fn format_ids() {
        for (text, want) in [
            ("14", 14),
            ("4294967295", 4294967295),
            ("4294967296", 0),
            ("-1", 0),
            ("+1", 0),
            ("x", 0),
            ("", 0),
        ] {
            assert_eq!(format_id(text), want, "{text:?}");
        }
    }
}
