use crate::Scope::{Cell, Row, Table};
use crate::*;

/// refusedProperty refuses CSS property name in the style of a table, row
/// or cell that does not store it, naming the element, property or
/// operation that does what it asks.
pub(crate) fn refused_property(name: &str, sc: Scope) -> gostd::Error {
    let element = match sc {
        Table => "",
        Row => " row",
        Cell => " cell",
    };
    style_err(format!(
        "{name} is not stored on a table{element}: {}",
        property_instead(name, sc)
    ))
}

/// propertyInstead says what to write for property name, which the style
/// of an element of scope sc does not take.
fn property_instead(name: &str, sc: Scope) -> &'static str {
    match name {
        "background" if sc != Row => "write background-color:#RRGGBB",
        "background" | "background-color" => {
            "write background-color on each <td> or <th> (cell.format fill)"
        }
        _ if name == "border" || border_part(name) => match sc {
            Row => "write border on each <td> or <th> (cell.format borders)",
            Cell => {
                "write border or border-top, -right, -bottom, -left as 0.5pt solid #000000 (cell.format borders)"
            }
            Table => {
                "write border or border-top, -right, -bottom, -left as 0.5pt solid #000000 (table.format borders)"
            }
        },
        "border-collapse" | "border-spacing" => {
            "write it on the <table> (table.format cell_spacing)"
        }
        _ if name.starts_with("padding") => match sc {
            Row => "write padding on each <td> or <th> (cell.format padding)",
            _ => "write padding or padding-top, -right, -bottom, -left",
        },
        "min-width" | "max-width" | "width" => match sc {
            Row => {
                "write width on the <table> (table.format width) or on each <td> or <th> (cell.format width)"
            }
            _ => "write width",
        },
        "min-height" | "max-height" | "height" => "write height on the <tr> (row.format height)",
        "break-inside" | "page-break-inside" => {
            "write break-inside:avoid on the <tr> (row.format allow_split)"
        }
        "table-layout" => "write it on the <table> (table.format layout)",
        "vertical-align" => "write it on each <td> or <th> (cell.format vertical_alignment)",
        "text-align" => "write it on each <td> or <th> (paragraph.format alignment)",
        "margin-top" | "margin-bottom" => "write it on a paragraph (paragraph.format)",
        _ if name.starts_with("margin") => match sc {
            Cell => "write padding (cell.format padding)",
            _ => {
                "write margin-left and margin-right on the <table>: auto auto (center), auto 0 (right) or 0 auto (left) (table.format alignment)"
            }
        },
        "line-height" | "text-indent" => "write it on the cell's <p> (paragraph.format)",
        _ if name == "color" || name.starts_with("font") || name.starts_with("text-decoration") => {
            "write it on the cell's <p> or on a <span> around the text (text.format)"
        }
        _ => "no table, row or cell operation does it; leave it out",
    }
}

/// borderPart reports whether CSS property name is a side of the border or
/// a part of one or all of its sides (border-width, border-top-color).
fn border_part(name: &str) -> bool {
    let part = |s: &str| ["width", "style", "color"].contains(&s);
    let side = |s: &str| SIDES.contains(&s);
    match name.strip_prefix("border-") {
        None => false,
        Some(rest) => match rest.split_once('-') {
            None => side(rest) || part(rest),
            Some((s, p)) => side(s) && part(p),
        },
    }
}
