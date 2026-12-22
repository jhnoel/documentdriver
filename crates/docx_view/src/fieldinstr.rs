use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// fieldNoInstruction is the note a field with no instruction text gives
/// at its paragraph: read leaves its data-field out rather than show it
/// empty.
pub(crate) const FIELD_NO_INSTRUCTION: &str = "a field has no instruction text (neither w:instrText nor w:delInstrText), so its data-field is left out";

/// fieldInstructions maps each complex field's begin fldChar in the group to
/// its trimmed instruction: the concatenation, in document order, of the
/// instruction texts view v shows before the field's separate or end.
/// Those are its w:instrText (in the final view, only those not inside a
/// deletion) and, for a field whose begin is tracked-deleted, its
/// w:delInstrText: the markup and original views show such a field, the
/// final view never opens it. Nested fields attach text to the innermost
/// open field.
pub(crate) fn field_instructions(group: &[Node], v: View) -> std::collections::HashMap<Node, String> {
    todo!()
}

/// inDeletion reports whether n is inside a deletion wrapper (w:del or
/// w:moveFrom) of paragraph p. The walk goes up at most to p.
pub(crate) fn in_deletion(n: Node, p: Node) -> bool {
    todo!()
}

impl PartCtx {
    /// fieldAttr is the data-field attribute of a field span whose instruction
    /// is instr, in paragraph p. A field with no instruction text has none:
    /// read leaves the fact out with a note at the paragraph rather than show
    /// an empty instruction.
    pub(crate) fn field_attr(&self, instr: &str, p: Node) -> String {
        todo!()
    }
}
