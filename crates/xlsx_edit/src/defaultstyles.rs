use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DefaultStyles returns the minimal styles part in namespace ns: the
/// one xlsx create's blank workbook carries (internal/xlsx/create
/// Template, experiment E8's e8-blank.xlsx; provenance in
/// internal/xlsx/experiments_test.go). One font (Calibri 11), the two
/// fills every styles part needs (none, gray125), one empty border, one
/// cell style xf, one cellXfs entry (0: General, font 0, fill 0, border
/// 0) and the Normal cell style. Its cellXfs entry 0 is the format a
/// workbook without a styles part gives every cell, so adding the part
/// changes how no existing cell looks.
pub fn default_styles(ns: &str) -> String {
    todo!()
}

impl Workspace {
    /// addStylesPart adds DefaultStyles in namespace ns beside the workbook
    /// part (styles.xml, or stylesN.xml with the first free N when a part of
    /// that name exists without being the workbook's styles), its content
    /// type override and a workbook relationship, all declared in the write
    /// set, and returns the part's name. Styles.apply calls it when a plan
    /// first needs a style the workbook without a styles part does not have.
    pub(crate) fn add_styles_part(&self, ns: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}
