use crate::*;

/// Ops is the operation table: the xlsx v1 operations of the draft
/// contract (docs/xlsx-contract-draft.md, §3), in its order. Each entry
/// is defined in its own run_<name>.go.
pub fn ops() -> &'static [OpDef] {
    OPS.with(|t| *t)
}

thread_local! {
    /// The table lives as long as the process: entries are handed out by
    /// reference.
    static OPS: &'static [OpDef] = Box::leak(Box::new([
        op_cell_set(),
        op_range_set(),
        op_range_clear(),
        op_text_replace(),
        op_row_insert(),
        op_row_delete(),
        op_column_insert(),
        op_column_delete(),
        op_row_format(),
        op_column_format(),
        op_range_format(),
        op_range_set_hyperlink(),
        op_range_delete_hyperlink(),
        op_range_set_validation(),
        op_range_delete_validation(),
        op_range_set_conditional_format(),
        op_range_delete_conditional_format(),
        op_range_set_auto_filter(),
        op_range_delete_auto_filter(),
        op_cell_merge(),
        op_cell_split(),
        op_sheet_add(),
        op_sheet_duplicate(),
        op_sheet_rename(),
        op_sheet_set(),
        op_sheet_reorder(),
        op_sheet_delete(),
        op_name_add(),
        op_name_set(),
        op_name_delete(),
        op_comment_add(),
        op_comment_set(),
        op_comment_delete(),
        op_table_add(),
        op_table_delete(),
        op_document_set_properties(),
    ]));
}
