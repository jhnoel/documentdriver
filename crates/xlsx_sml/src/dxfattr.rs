use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// IsDxfAttr reports whether attribute attr (unprefixed) of a
/// SpreadsheetML element named elem is typed ST_DxfId by the pinned
/// sml.xsd: an index into the styles part's dxfs list. The list is the
/// schema's, derived from the generated table (schema.RootType and
/// schema.ContentModel over every SpreadsheetML root);
/// TestDxfAttrsFromSchema in internal/xlsx/edit derives it again and
/// fails on a difference. The dxf append guard (internal/xlsx/edit) and
/// the integrity check's worksheet scan both read it.
pub fn is_dxf_attr(elem: &str, attr: &str) -> bool {
    todo!()
}
