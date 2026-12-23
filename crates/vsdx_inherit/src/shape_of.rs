use crate::{Resolver, Shape};
use gostd::strconv;
use ooxml_tree::Node;
use std::rc::Rc;

/// structureType returns the effective User.msvStructureType value of
/// shape when it is a structure type (Container, List or Callout), and
/// "" otherwise: Heading and 0 are not structured.
pub fn structure_type(r: &Resolver, shape: Option<&Shape>) -> String {
    match r.cell(
        shape,
        &vsdx_sheet::named_row_cell("User", "msvStructureType", "Value"),
    ) {
        Some((cell, _)) if matches!(&*cell.v, "Container" | "List" | "Callout") => {
            cell.v.into_owned()
        }
        _ => String::new(),
    }
}

/// textShapeOf builds the resolver shape of a shape node: its sheet,
/// its style attributes and its master, inherited from the nearest
/// enclosing shape that stores one (a group child's master).
pub fn text_shape_of(node: impl Into<Option<Node>>) -> Rc<Shape> {
    let sh = Shape::default();
    let Some(node) = node.into() else {
        return Rc::new(sh);
    };
    *sh.sheet.borrow_mut() = Some(vsdx_sheet::index(node).0);
    let set_style = |i: usize, u: u32| {
        let (mut styles, mut has) = (sh.styles.get(), sh.has_style.get());
        (styles[i], has[i]) = (u, true);
        sh.styles.set(styles);
        sh.has_style.set(has);
    };
    for (name, value) in node.attrs_seq() {
        if !matches!(
            name,
            "Master" | "MasterShape" | "LineStyle" | "FillStyle" | "TextStyle"
        ) {
            continue;
        }
        let Some(u) = parse_id(&value) else { continue };
        match name {
            "Master" => {
                sh.master.set(u);
                sh.has_master.set(true);
            }
            "MasterShape" => {
                sh.master_shape.set(u);
                sh.has_m_shape.set(true);
            }
            "LineStyle" => set_style(0, u),
            "FillStyle" => set_style(1, u),
            _ => set_style(2, u),
        }
    }
    if sh.has_master.get() {
        return Rc::new(sh);
    }
    let mut parent = node.parent();
    while let Some(p) = parent {
        parent = p.parent();
        if p.kind() != ooxml_tree::Kind::ElementNode || p.local() != vsdx_vsd::ELEM_SHAPE {
            continue;
        }
        if let Some(u) = p.attr("Master").and_then(|v| parse_id(&v)) {
            sh.master.set(u);
            sh.has_master.set(true);
            break;
        }
    }
    Rc::new(sh)
}

/// parseID parses a stored ID attribute: an unsigned 32-bit integer.
fn parse_id(v: &str) -> Option<u32> {
    strconv::parse_uint(v, 10, 32).ok().map(|u| u as u32)
}
