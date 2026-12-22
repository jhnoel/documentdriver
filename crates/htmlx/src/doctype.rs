use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Tokenizer {
    /// doctypeEOF records an eof-in-doctype error, forces quirks, and emits the doctype then EOF.
    pub(crate) fn doctype_eof(&self) {
        todo!()
    }

    /// stateDoctype consumes the character after <!DOCTYPE and advances toward the name or end-of-input.
    pub(crate) fn state_doctype(&self) {
        todo!()
    }

    /// stateBeforeDoctypeName skips whitespace and starts the doctype name, handling missing or absent names.
    pub(crate) fn state_before_doctype_name(&self) {
        todo!()
    }

    /// stateDoctypeName accumulates the lowercased doctype name until whitespace, >, or end-of-input.
    pub(crate) fn state_doctype_name(&self) {
        todo!()
    }

    /// stateAfterDoctypeName dispatches after the doctype name to PUBLIC, SYSTEM, or bogus-doctype handling.
    pub(crate) fn state_after_doctype_name(&self) {
        todo!()
    }

    /// startDoctypeID begins a public (or system) identifier quoted by quote.
    pub(crate) fn start_doctype_id(&self, public: bool, quote: char) {
        todo!()
    }
}

/// keywordNames returns the error words and next state for a public or system doctype keyword.
pub(crate) fn keyword_names(public: bool) -> (String, String, String, State) {
    todo!()
}

impl Tokenizer {
    /// stateAfterDoctypeKeyword handles the character after PUBLIC or SYSTEM, starting the identifier or marking quirks.
    pub(crate) fn state_after_doctype_keyword(&self, public: bool) {
        todo!()
    }

    /// stateBeforeDoctypeID skips whitespace and starts a public or system identifier, forcing quirks on bad input.
    pub(crate) fn state_before_doctype_id(&self, public: bool) {
        todo!()
    }

    /// stateDoctypeID accumulates identifier characters until its quote, >, or end-of-input forces quirks.
    pub(crate) fn state_doctype_id(&self, public: bool, quote: char) {
        todo!()
    }

    /// stateAfterDoctypePublicID handles the character after a public identifier, expecting whitespace, >, or the system identifier.
    pub(crate) fn state_after_doctype_public_id(&self) {
        todo!()
    }

    /// stateBetweenDoctypePublicAndSystem skips whitespace between identifiers and starts the system identifier or emits the doctype.
    pub(crate) fn state_between_doctype_public_and_system(&self) {
        todo!()
    }

    /// stateAfterDoctypeSystemID handles input after the system identifier, emitting the doctype on > or end-of-input.
    pub(crate) fn state_after_doctype_system_id(&self) {
        todo!()
    }

    /// stateBogusDoctype discards input until >, emitting the doctype and EOF on end-of-input.
    pub(crate) fn state_bogus_doctype(&self) {
        todo!()
    }
}
