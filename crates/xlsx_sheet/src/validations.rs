use crate::*;
use gostd::errors::new as new_error;
use gostd::{errorf, fmt::q, strings};
use ooxml_xmlscan as xmlscan;
use ooxml_xmlscan::{Kind, Token};

/// Validation is one <dataValidation> of a <dataValidations> element,
/// its attributes decoded (CT_DataValidation, ECMA-376 Part 1
/// §18.3.1.32). An absent or empty attribute is "" (false for the
/// booleans, whose schema default is false).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Validation {
    /// Start and End are the element's byte span in the xml read; Tag is
    /// its start tag.
    pub start: i64,
    pub end: i64,
    pub tag: ooxml_xmlscan::Token,
    /// Sqref is the sqref attribute as decoded; Areas is it parsed
    /// (formula.ParseSqref, each range's bounds, whole rows and columns
    /// as the grid's), AreasOK whether every item parsed.
    pub sqref: String,
    pub areas: Vec<SheetBox>,
    pub areas_ok: bool,
    /// Type, Operator and ErrorStyle are the enumerated attributes as
    /// stored.
    pub type_: String,
    pub operator: String,
    pub error_style: String,
    /// The boolean attributes (sml.IsTrue).
    pub allow_blank: bool,
    pub show_drop_down: bool,
    pub show_input_message: bool,
    pub show_error_message: bool,
    /// The text attributes.
    pub prompt_title: String,
    pub prompt: String,
    pub error_title: String,
    pub error: String,
    /// Formula1 and Formula2 are the formula1 and formula2 children's
    /// texts as stored (decoded, CDATA unwrapped); "" when absent or
    /// empty.
    pub formula1: String,
    pub formula2: String,
    /// Opaque is true when the element has a child other than formula1
    /// and formula2 (an mc:AlternateContent holding an x12ac:list, for
    /// one), or one of them twice or holding markup: content the tool
    /// does not model.
    pub opaque: bool,
}

/// Box is a rectangle of cells, 1-based and inclusive, R1 <= R2 and
/// C1 <= C2.
///
/// (Go: `Box`)
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetBox {
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
}

impl SheetBox {
    /// Meets reports whether b and o share a cell.
    pub fn meets(self, o: SheetBox) -> bool {
        self.r1 <= o.r2 && o.r1 <= self.r2 && self.c1 <= o.c2 && o.c1 <= self.c2
    }

    /// Inside reports whether every cell of b is in o.
    pub fn inside(self, o: SheetBox) -> bool {
        self.r1 >= o.r1 && self.r2 <= o.r2 && self.c1 >= o.c1 && self.c2 <= o.c2
    }
}

/// SqrefBoxes parses an ST_Sqref value (formula.ParseSqref) into the
/// bounds of its ranges, in order; false when an item does not parse or
/// the list is empty.
pub fn sqref_boxes(sqref: &str) -> Option<Vec<SheetBox>> {
    let rs = xlsx_formula::parse_sqref(sqref)?;
    Some(
        rs.into_iter()
            .map(|r| {
                let (r1, c1, r2, c2) = r.bounds();
                SheetBox { r1, c1, r2, c2 }
            })
            .collect(),
    )
}

/// ValidationList is a <dataValidations> element read by
/// ReadValidations: its root start tag, where its content ends (the
/// start of its end tag; Root.End for a self-closing one) and its
/// validations in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ValidationList {
    pub root: Token,
    pub content_end: i64,
    pub items: Vec<Validation>,
}

/// ReadValidations reads xml, one <dataValidations> element (any
/// prefix) as edit.Sheet.Element gives it. Spans are offsets into xml.
/// Errors: xml that is not one element xmlscan can lex, a root other
/// than dataValidations, a child other than dataValidation, text other
/// than whitespace, a dataValidation without sqref. A child of a
/// dataValidation the tool does not model is not an error (Opaque).
pub fn read_validations(xml: &str) -> std::result::Result<ValidationList, gostd::Error> {
    if xml.is_empty() {
        return Err(new_error("sheet: empty dataValidations element"));
    }
    let root = xmlscan::next(xml, 0)?;
    if !root.is_element() || root.local(xml) != "dataValidations" {
        return Err(new_error("sheet: not a dataValidations element"));
    }
    let len = xml.len() as i64;
    let mut list = ValidationList {
        root,
        content_end: root.end,
        items: Vec::new(),
    };
    if root.kind == Kind::EmptyTag {
        if root.end != len {
            return Err(new_error("sheet: trailing content after dataValidations"));
        }
        return Ok(list);
    }
    let mut i = root.end;
    loop {
        if i >= len {
            return Err(new_error("sheet: unclosed dataValidations element"));
        }
        let t = xmlscan::next(xml, i)?;
        match t.kind {
            Kind::Comment | Kind::PI => i = t.end,
            Kind::Text => {
                if !strings::trim_space(sub(xml, t.start, t.end)).is_empty() {
                    return Err(new_error("sheet: unexpected dataValidations content"));
                }
                i = t.end;
            }
            Kind::EndTag => {
                if t.name(xml) != root.name(xml) || t.end != len {
                    return Err(new_error(
                        "sheet: mismatched or trailing dataValidations end",
                    ));
                }
                list.content_end = t.start;
                return Ok(list);
            }
            Kind::StartTag | Kind::EmptyTag => {
                if t.local(xml) != "dataValidation" {
                    return Err(errorf!(
                        "sheet: unexpected dataValidations child {}",
                        q(t.name(xml))
                    ));
                }
                let v = validation_of(xml, t)?;
                i = v.end;
                list.items.push(v);
            }
            _ => return Err(new_error("sheet: unexpected dataValidations content")),
        }
    }
}

/// validationOf reads the dataValidation element whose start tag is t:
/// its attributes and its formula children. It is part of
/// ReadValidations.
pub(crate) fn validation_of(xml: &str, t: Token) -> std::result::Result<Validation, gostd::Error> {
    let mut v = Validation {
        start: t.start,
        end: t.end,
        tag: t,
        ..Default::default()
    };
    let Some(sq) = xmlscan::find_attr(xml, t, "sqref") else {
        return Err(new_error("sheet: dataValidation without sqref"));
    };
    v.sqref = sq.value(xml).into_owned();
    if let Some(areas) = sqref_boxes(&v.sqref) {
        (v.areas, v.areas_ok) = (areas, true);
    }
    for a in xmlscan::attrs(xml, t) {
        let val = a.value(xml);
        match a.name(xml) {
            "type" => v.type_ = val.into_owned(),
            "operator" => v.operator = val.into_owned(),
            "errorStyle" => v.error_style = val.into_owned(),
            "allowBlank" => v.allow_blank = xlsx_sml::is_true(&val),
            "showDropDown" => v.show_drop_down = xlsx_sml::is_true(&val),
            "showInputMessage" => v.show_input_message = xlsx_sml::is_true(&val),
            "showErrorMessage" => v.show_error_message = xlsx_sml::is_true(&val),
            "promptTitle" => v.prompt_title = val.into_owned(),
            "prompt" => v.prompt = val.into_owned(),
            "errorTitle" => v.error_title = val.into_owned(),
            "error" => v.error = val.into_owned(),
            _ => {}
        }
    }
    if t.kind == Kind::EmptyTag {
        return Ok(v);
    }
    let (_, end) = xmlscan::element_end(xml, t)?;
    v.end = end;
    let (mut seen1, mut seen2) = (false, false);
    let mut i = t.end;
    while i < end {
        let c = xmlscan::next(xml, i)?;
        i = c.end;
        match c.kind {
            Kind::StartTag | Kind::EmptyTag => {
                let cend = tag_element_end(xml, c)?;
                i = cend;
                match (c.local(xml), element_text(xml, c, cend)) {
                    ("formula1", Some(text)) if !seen1 => (v.formula1, seen1) = (text, true),
                    ("formula2", Some(text)) if !seen2 => (v.formula2, seen2) = (text, true),
                    _ => v.opaque = true,
                }
            }
            Kind::Text if !strings::trim_space(sub(xml, c.start, c.end)).is_empty() => {
                v.opaque = true;
            }
            // The dataValidation's own end tag, comments and the like.
            _ => {}
        }
    }
    Ok(v)
}

/// elementText returns the character data of the element whose start tag
/// is t and which ends at end (text decoded, CDATA unwrapped, comments
/// skipped), and whether it holds nothing but character data.
pub(crate) fn element_text(xml: &str, t: Token, end: i64) -> Option<String> {
    let mut b = String::new();
    if t.kind == Kind::EmptyTag {
        return Some(b);
    }
    let mut i = t.end;
    while i < end {
        let c = xmlscan::next(xml, i).ok()?;
        match c.kind {
            Kind::Text => b.push_str(&xmlscan::decode_text(sub(xml, c.start, c.end))),
            Kind::CData => b.push_str(cdata_body(xml, c)),
            Kind::Comment | Kind::PI => {}
            Kind::EndTag if c.end == end => return Some(b),
            _ => return None,
        }
        i = c.end;
    }
    Some(b)
}

/// X14ValidationSqrefs returns the sqref texts (decoded, as stored) of
/// the data validations of a worksheet's extension list xml (an extLst
/// element as edit.Sheet.Element gives it): each dataValidation inside a
/// dataValidations element of an ext, its sqref child's text (Excel 2010
/// stores cross-sheet list sources there, x14:dataValidation with
/// xm:sqref). Names are matched by local name. A validation without a
/// sqref child is "". Errors: bytes xmlscan cannot lex.
pub fn x14_validation_sqrefs(xml: &str) -> std::result::Result<Vec<String>, gostd::Error> {
    x14_sqrefs(xml, "dataValidations", "dataValidation")
}

/// x14Sqrefs returns the sqref texts (decoded, as stored) of each member
/// element inside a container element of an ext of extension list xml:
/// the text of the member's sqref child ("" when it has none). Names are
/// matched by local name. Errors: bytes xmlscan cannot lex.
pub(crate) fn x14_sqrefs(
    xml: &str,
    container: &str,
    member: &str,
) -> std::result::Result<Vec<String>, gostd::Error> {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<&str> = Vec::new();
    let mut text = String::new();
    let mut in_sqref = false;
    let mut i = 0;
    while i < xml.len() as i64 {
        let t = xmlscan::next(xml, i)?;
        i = t.end;
        match t.kind {
            Kind::StartTag | Kind::EmptyTag => {
                let local = t.local(xml);
                if local == member
                    && matches!(stack[..], [.., ext, last] if last == container && ext == "ext")
                {
                    out.push(String::new());
                }
                if t.kind == Kind::StartTag {
                    if local == "sqref" && stack.last() == Some(&member) && !out.is_empty() {
                        in_sqref = true;
                        text.clear();
                    }
                    stack.push(local);
                }
            }
            Kind::EndTag => {
                if stack.last() != Some(&t.local(xml)) {
                    return Err(new_error("sheet: mismatched extLst end tag"));
                }
                if in_sqref && stack.last() == Some(&"sqref") {
                    if let Some(last) = out.last_mut() {
                        *last = text.clone();
                    }
                    in_sqref = false;
                }
                stack.pop();
            }
            Kind::Text if in_sqref => {
                text.push_str(&xmlscan::decode_text(sub(xml, t.start, t.end)));
            }
            Kind::CData if in_sqref => {
                text.push_str(cdata_body(xml, t));
            }
            _ => {}
        }
    }
    Ok(out)
}

/// MaxListItems bounds the text of a typed list, its items joined by
/// commas, in UTF-16 units: Excel's source box takes at most 255
/// characters, and so does Validation.Add's Formula1 for a comma-delimited
/// list (Microsoft's reference of the object model). The stored text has
/// quotes around it, which are not counted; that Excel opens a stored list
/// of 254 or 255 without a repair is not confirmed. Apache POI's test file
/// DataValidationListTooLong.xlsx (corpus, 259 characters) is the over-long
/// case.
pub const MAX_LIST_ITEMS: usize = 255;

/// ListFormula returns items as the formula1 text Excel stores for a
/// list typed into the validation's source box: one string constant of
/// the items joined by commas, `"Male,Female"` (Excel's own form: corpus
/// apache-poi/test-data/spreadsheet/63934.xlsx, written by Microsoft
/// Excel 16, stores formula1 `"Male,Female"`). False when there is no
/// item, an item is empty or holds a comma, a double quote, a control
/// character or a character XML cannot hold, or the text passes
/// MaxListItems.
pub fn list_formula(items: &[String]) -> Option<String> {
    if items.is_empty() || !items.iter().all(|it| list_item(it)) {
        return None;
    }
    let s = items.join(",");
    if s.encode_utf16().count() > MAX_LIST_ITEMS {
        return None;
    }
    Some(format!("\"{s}\""))
}

/// ListItems is ListFormula's inverse: the items of a stored formula1
/// that ListFormula writes exactly, false for any other text.
pub fn list_items(stored: &str) -> Option<Vec<String>> {
    let body = stored.strip_prefix('"')?.strip_suffix('"')?;
    let items: Vec<String> = body.split(',').map(str::to_string).collect();
    if list_formula(&items)? != stored {
        return None;
    }
    Some(items)
}

/// listItem reports whether s can be an item of ListFormula: non-empty,
/// no comma or double quote, no control character, XML characters only.
pub(crate) fn list_item(s: &str) -> bool {
    if s.is_empty() || s.contains([',', '"']) || !xmlscan::valid_chars(s) {
        return false;
    }
    !s.chars()
        .any(|r| r < ' ' || ('\u{7f}'..'\u{a0}').contains(&r))
}

impl Index {
    /// ValidationSpans returns the byte spans in the scanned text of the
    /// worksheet's top-level dataValidations elements (one in a valid
    /// sheet) and of its extLst elements, in document order (all of them
    /// with SkimAfterBand too).
    pub fn validation_spans(&self) -> (Vec<[i64; 2]>, Vec<[i64; 2]>) {
        (
            self.validations.borrow().clone(),
            self.ext_lsts.borrow().clone(),
        )
    }
}

/// The schema types of a dataValidation's enumerated attributes.
pub const TYPE_ENUM: &str = "x:ST_DataValidationType";

pub const OPERATOR_ENUM: &str = "x:ST_DataValidationOperator";

pub const ERROR_STYLE_ENUM: &str = "x:ST_DataValidationErrorStyle";

/// ShownEnum returns stored, a value of schema enumeration typ, as read
/// shows it and a plan writes it (cli.Snake: "textLength" is
/// "text_length"); false when stored is not one of typ's values.
pub fn shown_enum(typ: &str, stored: &str) -> Option<String> {
    if ooxml_schema::enum_(typ).contains(&stored) {
        return Some(cli::snake(stored));
    }
    None
}

/// StoredEnum is ShownEnum's inverse: the value of typ whose shown form
/// is shown; false when none is.
pub fn stored_enum(typ: &str, shown: &str) -> Option<String> {
    ooxml_schema::enum_(typ)
        .iter()
        .find(|v| cli::snake(v) == shown)
        .map(|v| v.to_string())
}

/// ShownEnums returns every value of typ as ShownEnum shows it, in the
/// schema's order.
pub fn shown_enums(typ: &str) -> Vec<String> {
    ooxml_schema::enum_(typ)
        .iter()
        .map(|v| cli::snake(v))
        .collect()
}

/// cdataBody returns the content of CDATA section t of xml: the bytes
/// between its 9-byte opening and 3-byte closing delimiters, as
/// FormulaTexts reads them.
pub(crate) fn cdata_body(xml: &str, t: Token) -> &str {
    sub(xml, t.start + 9, t.end - 3)
}

/// SqrefText is areas as a sqref attribute stores them: space-separated,
/// without "$", a lone cell without ":" ("A1:A10 C1").
pub fn sqref_text(areas: &[SheetBox]) -> String {
    let mut b = String::new();
    for (i, a) in areas.iter().enumerate() {
        if i > 0 {
            b.push(' ');
        }
        b.push_str(&formula_cell(a.r1, a.c1));
        if a.r1 != a.r2 || a.c1 != a.c2 {
            b.push(':');
            b.push_str(&formula_cell(a.r2, a.c2));
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read() {
        let v1 = r#"<dataValidation type="list" allowBlank="1" showInputMessage="true" showErrorMessage="0" promptTitle="Pick" prompt="a &amp; b" sqref="A2:a10 C2" xr:uid="{X}"><formula1>"Male,Female"</formula1></dataValidation>"#;
        let v2 = r#"<x:dataValidation type="whole" operator="between" errorStyle="warning" errorTitle="T" error="E" showDropDown="1" sqref="B1"><x:formula1><![CDATA[1<2]]></x:formula1><x:formula2>E1&amp;"x"</x:formula2></x:dataValidation>"#;
        let v3 = r#"<dataValidation sqref="nope"/>"#;
        let v4 = r#"<dataValidation type="list" sqref="D1"><mc:AlternateContent><mc:Choice Requires="x12ac"><x12ac:list>1,"2,3"</x12ac:list></mc:Choice><mc:Fallback><formula1>"1,2,3"</formula1></mc:Fallback></mc:AlternateContent></dataValidation>"#;
        let xml =
            format!("<dataValidations count=\"4\"><!-- c -->{v1}\n{v2}{v3}{v4}</dataValidations>");
        let list = read_validations(&xml).unwrap();
        assert_eq!(&xml[list.content_end as usize..], "</dataValidations>");
        assert_eq!(
            sub(&xml, list.root.start, list.root.end),
            r#"<dataValidations count="4">"#
        );
        let spans: Vec<_> = list
            .items
            .iter()
            .map(|v| sub(&xml, v.start, v.end))
            .collect();
        assert_eq!(spans, [v1, v2, v3, v4]);
        let [a, b, c, d] = &list.items[..] else {
            panic!("{} items", list.items.len())
        };
        assert_eq!(
            (a.type_.as_str(), a.prompt_title.as_str(), a.prompt.as_str()),
            ("list", "Pick", "a & b")
        );
        assert!(
            a.allow_blank
                && a.show_input_message
                && !a.show_error_message
                && !a.opaque
                && a.areas_ok
        );
        assert_eq!(
            (a.formula1.as_str(), a.formula2.as_str()),
            (r#""Male,Female""#, "")
        );
        assert_eq!(
            a.areas,
            [
                SheetBox {
                    r1: 2,
                    c1: 1,
                    r2: 10,
                    c2: 1
                },
                SheetBox {
                    r1: 2,
                    c1: 3,
                    r2: 2,
                    c2: 3
                }
            ]
        );
        assert_eq!(
            (
                b.type_.as_str(),
                b.operator.as_str(),
                b.error_style.as_str()
            ),
            ("whole", "between", "warning")
        );
        assert_eq!((b.error_title.as_str(), b.error.as_str()), ("T", "E"));
        assert_eq!(
            (b.formula1.as_str(), b.formula2.as_str()),
            ("1<2", r#"E1&"x""#)
        );
        assert!(b.show_drop_down && !b.opaque);
        assert!(!c.areas_ok && c.sqref == "nope");
        assert!(d.opaque && d.formula1.is_empty());

        let empty = read_validations(r#"<dataValidations count="0"/>"#).unwrap();
        assert!(empty.items.is_empty() && empty.content_end == empty.root.end);
        for bad in [
            "",
            "<hyperlinks/>",
            "<dataValidations><hyperlink/></dataValidations>",
            r#"<dataValidations><dataValidation type="list"/></dataValidations>"#,
            "<dataValidations/><dataValidations/>",
            "<dataValidations>",
            "<dataValidations>x</dataValidations>",
        ] {
            assert!(read_validations(bad).is_err(), "{bad:?}: read");
        }
    }

    #[test]
    fn x14_sqrefs_of_validations() {
        let ext = concat!(
            r#"<extLst><ext uri="{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}" xmlns:x14="http://schemas.microsoft.com/office/spreadsheetml/2009/9/main">"#,
            r#"<x14:dataValidations count="2" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main">"#,
            r#"<x14:dataValidation type="list"><x14:formula1><xm:f>Other!$A$1:$A$4</xm:f></x14:formula1><xm:sqref>A2 B3:B4</xm:sqref></x14:dataValidation>"#,
            r#"<x14:dataValidation type="list"><x14:formula1><xm:f>Other!$A$1</xm:f></x14:formula1></x14:dataValidation>"#,
            r#"</x14:dataValidations></ext><ext uri="{05C60535-1F16-4fd2-B633-F4F36F0B64E0}"><x14:sparklineGroups><x14:sparklineGroup><xm:sqref>Z1</xm:sqref></x14:sparklineGroup></x14:sparklineGroups></ext></extLst>"#
        );
        assert_eq!(x14_validation_sqrefs(ext).unwrap(), ["A2 B3:B4", ""]);
        assert!(x14_validation_sqrefs("<extLst></ext>").is_err());
    }

    #[test]
    fn list_formulas() {
        let list =
            |items: &[&str]| list_formula(&items.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            list(&["Male", "Female"]).as_deref(),
            Some(r#""Male,Female""#)
        );
        assert_eq!(list(&["a b", "é"]).as_deref(), Some(r#""a b,é""#));
        assert_eq!(list(&[]), None);
        for bad in ["", "a,b", "a\"b", "a\nb", "\u{85}", &"\0".repeat(254)] {
            assert_eq!(list(&[bad]), None, "{bad:?}");
        }
        let long = "é".repeat(MAX_LIST_ITEMS);
        assert!(list(&[&long]).is_some());
        assert!(list(&[&(long + "x")]).is_none());
        assert_eq!(list_items(r#""Male,Female""#).unwrap(), ["Male", "Female"]);
        assert_eq!(list_items(r#""a""#).unwrap(), ["a"]);
        for stored in [
            r#""a,,b""#,
            r#""a""b""#,
            "$A$1:$A$3",
            "\"",
            r#""a" & "b""#,
            "",
        ] {
            assert_eq!(list_items(stored), None, "{stored}");
        }
    }

    #[test]
    fn shown_enums_both_ways() {
        assert_eq!(
            shown_enum(TYPE_ENUM, "textLength").as_deref(),
            Some("text_length")
        );
        assert_eq!(
            stored_enum(OPERATOR_ENUM, "greater_than_or_equal").as_deref(),
            Some("greaterThanOrEqual")
        );
        assert_eq!(shown_enum(TYPE_ENUM, "text_length"), None);
        assert_eq!(stored_enum(ERROR_STYLE_ENUM, "fatal"), None);
        assert_eq!(
            shown_enums(TYPE_ENUM),
            [
                "none",
                "whole",
                "decimal",
                "list",
                "date",
                "time",
                "text_length",
                "custom"
            ]
        );
    }

    #[test]
    fn sqref_texts() {
        let areas = [
            SheetBox {
                r1: 1,
                c1: 1,
                r2: 10,
                c2: 1,
            },
            SheetBox {
                r1: 2,
                c1: 3,
                r2: 2,
                c2: 3,
            },
        ];
        assert_eq!(sqref_text(&areas), "A1:A10 C2");
    }
}
