use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Ops is the operation table: the 43 operations of the agent contract
/// (docs/contract.md, section 3), in its order. Each entry is defined in
/// its own file, run_<name>.go, with the operation's Spec and Run, so that
/// a change to an operation touches that file only.
pub fn ops() -> &'static [OpDef] {
    thread_local!(static OPS: &'static [OpDef] = Vec::leak(vec![
        op_text_replace(),
        op_text_revise(),
        op_text_insert(),
        op_text_format(),
        op_paragraph_insert(),
        op_paragraph_replace(),
        op_paragraph_delete(),
        op_paragraph_format(),
        op_list_set(),
        op_equation_replace(),
        op_equation_delete(),
        op_table_insert(),
        op_table_delete(),
        op_table_format(),
        op_row_insert(),
        op_row_delete(),
        op_row_format(),
        op_column_insert(),
        op_column_delete(),
        op_cell_merge(),
        op_cell_split(),
        op_cell_format(),
        op_section_set_margins(),
        op_section_set_layout(),
        op_section_set_boundary(),
        op_section_set_first_page(),
        op_document_set_even_odd_headers(),
        op_document_set_properties(),
        op_header_set(),
        op_header_delete(),
        op_footer_set(),
        op_footer_delete(),
        op_comment_add(),
        op_comment_reply(),
        op_comment_set_status(),
        op_comment_delete(),
        op_bookmark_add(),
        op_bookmark_rename(),
        op_bookmark_move(),
        op_bookmark_delete(),
        op_revision_accept(),
        op_revision_reject(),
        op_revision_convert_to_formatting(),
    ]));
    OPS.with(|o| *o)
}

impl OpDef {
    /// Description is the operation's description.
    pub fn description(&self) -> String {
        OP_DOCS.get(self.name.as_str()).copied().unwrap_or_default().to_string()
    }
}
