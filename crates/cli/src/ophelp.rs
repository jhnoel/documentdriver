use crate::*;

/// Returns op_help of the entry of docs named name, and None when none is.
pub fn find_op_help(docs: &[OpDoc], name: &str) -> Option<String> {
    docs.iter().find(|d| d.name == name).map(op_help)
}
