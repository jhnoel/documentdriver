//! Stored properties as read shows them: an element's attributes and
//! children under the plans' form of their names, their values typed by
//! the schema.

use crate::local_name;
use gostd::json::Value;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// The complex type of a table's properties.
pub(crate) const TABLE_PROPERTIES: &str = "w:CT_TblPr";
/// The complex type of a row's properties.
pub(crate) const ROW_PROPERTIES: &str = "w:CT_TrPr";
/// The complex type of a cell's properties.
pub(crate) const CELL_PROPERTIES: &str = "w:CT_TcPr";
/// The complex type of a section's properties.
pub const SECTION_PROPERTIES: &str = "w:CT_SectPr";

/// child_type is the complex type of element n in a parent of type parent,
/// "" when the schema has none.
fn child_type(parent: &str, n: Node) -> &'static str {
    ooxml_schema::child_type(parent, &format!("w:{}", local_name(n))).unwrap_or("")
}

/// shown_value is a stored value of simple type typ as read shows it: an
/// enumerated one in snake_case, a colour as "#RRGGBB", any other (and one
/// its type does not have) as stored.
fn shown_value(typ: &str, value: &str) -> String {
    if typ == "w:ST_HexColor" {
        return cli::hex_color(value).unwrap_or_else(|| value.to_string());
    }
    if ooxml_schema::enum_(typ).contains(&value) {
        return cli::snake(value);
    }
    value.to_string()
}

/// attributes are the attributes of n, of complex type ctype, by local
/// name in snake_case (namespace declarations by their declared prefix; a
/// later duplicate wins), their values as shown_value gives them.
fn attributes(n: Node, ctype: &str) -> BTreeMap<String, Value> {
    n.attrs_seq()
        .map(|(name, value)| {
            let local = name.rsplit(':').next().unwrap_or(name);
            let typ = ooxml_schema::attr_type(ctype, local).unwrap_or("");
            (cli::snake(local), shown_value(typ, &value).into())
        })
        .collect()
}

/// stored_attributes are the attributes of n, a child of an element of
/// complex type parent, as read shows them.
pub fn stored_attributes(n: Node, parent: &str) -> BTreeMap<String, Value> {
    attributes(n, child_type(parent, n))
}

/// properties lists the child elements of the property container tag of n,
/// of complex type ctype (except tracked change records), by local name in
/// snake_case, each as property_value shows it.
pub(crate) fn properties(n: Node, tag: &str, ctype: &str) -> BTreeMap<String, Value> {
    let Some(p) = docx_model::child_w(n, tag) else {
        return BTreeMap::new();
    };
    children(p, ctype, 1)
        .filter(|(name, _)| !name.ends_with("_change"))
        .collect()
}

/// MAX_PROPERTY_DEPTH bounds how deep property_value shows a property's
/// child elements; table properties nest two levels (w:tblBorders/w:top).
const MAX_PROPERTY_DEPTH: usize = 8;

/// children are the child elements of n, of complex type ctype, at depth,
/// each with its name. Not the white space of pretty-printed XML.
fn children(n: Node, ctype: &str, depth: usize) -> impl Iterator<Item = (String, Value)> {
    n.children_seq()
        .filter(|&c| docx_model::is_element(c))
        .map(move |c| {
            let value = property_value(c, child_type(ctype, c), depth);
            (cli::snake(local_name(c)), value.into())
        })
}

/// property_value is property element n, of complex type ctype, as read
/// shows it: its attributes and its child elements, each shown the same
/// way, to MAX_PROPERTY_DEPTH levels.
fn property_value(n: Node, ctype: &str, depth: usize) -> BTreeMap<String, Value> {
    let mut v = attributes(n, ctype);
    if depth < MAX_PROPERTY_DEPTH {
        v.extend(children(n, ctype, depth + 1));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// shown is what read shows of the properties inside a tblPr.
    fn shown(inner: &str) -> String {
        let ns = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
        let xml = format!(r#"<w:tbl xmlns:w="{ns}"><w:tblPr>{inner}</w:tblPr></w:tbl>"#);
        let x = docx_model::parse_xml(xml.as_bytes()).unwrap();
        let v: Value = properties(x.root().unwrap(), "tblPr", TABLE_PROPERTIES).into();
        String::from_utf8(gostd::json::marshal(&v).unwrap()).unwrap()
    }

    #[test]
    fn values_by_their_types() {
        for (inner, want) in [
            // A style's id is no enumerated value.
            (
                r#"<w:tblStyle w:val="TableGrid"/>"#,
                r##"{"tbl_style":{"val":"TableGrid"}}"##,
            ),
            (
                r#"<w:tblBorders><w:top w:val="thinThickSmallGap" w:sz="4" w:color="ff0000"/><w:insideH w:val="odd" w:color="auto"/></w:tblBorders>"#,
                r##"{"tbl_borders":{"inside_h":{"color":"auto","val":"odd"},"top":{"color":"#FF0000","sz":"4","val":"thin_thick_small_gap"}}}"##,
            ),
            (
                r#"<w:shd w:val="clear" w:fill="ABCDEF" w:themeFill="accent1"/><w:tblPrChange w:id="1"/>"#,
                r##"{"shd":{"fill":"#ABCDEF","theme_fill":"accent1","val":"clear"}}"##,
            ),
        ] {
            assert_eq!(shown(inner), want);
        }
    }

    /// The shown form of every value means one stored value.
    #[test]
    fn shown_values_name_one_token() {
        for typ in [
            "w:ST_Border",
            "w:ST_ThemeColor",
            "w:ST_Shd",
            "w:ST_NumberFormat",
            "w:ST_SectionMark",
        ] {
            let names = ooxml_schema::enum_(typ);
            assert!(!names.is_empty(), "{typ}");
            for n in names {
                assert_eq!(cli::token(&cli::snake(n), names), Some(*n), "{typ}");
            }
        }
    }
}
