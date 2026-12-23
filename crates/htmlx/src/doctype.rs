use crate::*;

// DOCTYPE states of the tokenizer (WHATWG 13.2.5.53 to 13.2.5.68), ported
// from xmloxide 0.4.3. Only an error-free <!DOCTYPE html> reaches the tree
// builder in practice, but the states decide which inputs are errors.

/// The error words and next state for a public or system doctype keyword.
struct KeywordNames {
    missing_ws: &'static str,
    missing_id: &'static str,
    missing_quote: &'static str,
    before: State,
}

/// Returns the error words and next state for a public or system doctype keyword.
fn keyword_names(public: bool) -> KeywordNames {
    if public {
        return KeywordNames {
            missing_ws: "missing-whitespace-after-doctype-public-keyword",
            missing_id: "missing-doctype-public-identifier",
            missing_quote: "missing-quote-before-doctype-public-identifier",
            before: State::BeforeDoctypePublicId,
        };
    }
    KeywordNames {
        missing_ws: "missing-whitespace-after-doctype-system-keyword",
        missing_id: "missing-doctype-system-identifier",
        missing_quote: "missing-quote-before-doctype-system-identifier",
        before: State::BeforeDoctypeSystemId,
    }
}

impl Tokenizer<'_> {
    /// Records an eof-in-doctype error, forces quirks, and emits the doctype then the end of input.
    fn doctype_eof(&mut self) {
        self.error("eof-in-doctype");
        self.doctype_force_quirks = true;
        self.emit_doctype();
        self.emit_eof();
    }

    /// Emits the doctype its > ended.
    fn end_doctype(&mut self) {
        self.state = State::Data;
        self.emit_doctype();
    }

    /// Records an error that forces quirks and skips the rest of the doctype.
    fn bogus_doctype(&mut self, code: &'static str) {
        self.error(code);
        self.doctype_force_quirks = true;
        self.state = State::BogusDoctype;
    }

    /// Consumes the character after <!DOCTYPE and advances toward the name or end of input.
    pub(crate) fn state_doctype(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = State::BeforeDoctypeName,
            Some('>') => {
                self.reconsume('>');
                self.state = State::BeforeDoctypeName;
            }
            None => {
                self.create_doctype();
                self.doctype_eof();
            }
            Some(c) => {
                self.error("missing-whitespace-before-doctype-name");
                self.reconsume(c);
                self.state = State::BeforeDoctypeName;
            }
        }
    }

    /// Skips whitespace and starts the doctype name, handling missing or absent names.
    pub(crate) fn state_before_doctype_name(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some('\0') => {
                self.error("unexpected-null-character");
                self.create_doctype();
                self.doctype_name.push('\u{fffd}');
                self.state = State::DoctypeName;
            }
            Some('>') => {
                self.error("missing-doctype-name");
                self.create_doctype();
                self.doctype_force_quirks = true;
                self.end_doctype();
            }
            None => {
                self.create_doctype();
                self.doctype_eof();
            }
            Some(c) => {
                self.create_doctype();
                self.doctype_name.push(ascii::lower_rune(c));
                self.state = State::DoctypeName;
            }
        }
    }

    /// Accumulates the lowercased doctype name until whitespace, >, or end of input.
    pub(crate) fn state_doctype_name(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = State::AfterDoctypeName,
            Some('>') => self.end_doctype(),
            Some('\0') => {
                self.error("unexpected-null-character");
                self.doctype_name.push('\u{fffd}');
            }
            None => self.doctype_eof(),
            Some(c) => self.doctype_name.push(ascii::lower_rune(c)),
        }
    }

    /// Dispatches after the doctype name to PUBLIC, SYSTEM, or bogus-doctype handling.
    pub(crate) fn state_after_doctype_name(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some('>') => self.end_doctype(),
            None => self.doctype_eof(),
            Some(c) => {
                self.reconsume(c);
                if self.next_chars_ascii_fold("PUBLIC") {
                    self.pos += 6;
                    self.state = State::AfterDoctypePublicKeyword;
                } else if self.next_chars_ascii_fold("SYSTEM") {
                    self.pos += 6;
                    self.state = State::AfterDoctypeSystemKeyword;
                } else {
                    self.consume();
                    self.bogus_doctype("invalid-character-sequence-after-doctype-name");
                }
            }
        }
    }

    /// Begins a public (or system) identifier quoted by `quote`.
    fn start_doctype_id(&mut self, public: bool, quote: char) {
        self.state = match (public, quote) {
            (true, '\'') => State::DoctypePublicIdSingle,
            (true, _) => State::DoctypePublicIdDouble,
            (false, '\'') => State::DoctypeSystemIdSingle,
            (false, _) => State::DoctypeSystemIdDouble,
        };
    }

    /// Handles the character after PUBLIC or SYSTEM, starting the identifier or marking quirks.
    pub(crate) fn state_after_doctype_keyword(&mut self, public: bool) {
        let names = keyword_names(public);
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = names.before,
            Some(c @ ('"' | '\'')) => {
                self.error(names.missing_ws);
                self.start_doctype_id(public, c);
            }
            c => self.no_doctype_id(c, &names),
        }
    }

    /// Skips whitespace and starts a public or system identifier, forcing quirks on bad input.
    pub(crate) fn state_before_doctype_id(&mut self, public: bool) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some(c @ ('"' | '\'')) => self.start_doctype_id(public, c),
            c => self.no_doctype_id(c, &keyword_names(public)),
        }
    }

    /// Handles `c`, read where a quoted identifier had to start.
    fn no_doctype_id(&mut self, c: Option<char>, names: &KeywordNames) {
        match c {
            Some('>') => {
                self.error(names.missing_id);
                self.doctype_force_quirks = true;
                self.end_doctype();
            }
            None => self.doctype_eof(),
            Some(_) => self.bogus_doctype(names.missing_quote),
        }
    }

    /// Skips identifier characters until its quote, >, or end of input forces quirks.
    pub(crate) fn state_doctype_id(&mut self, public: bool, quote: char) {
        let (after, abrupt) = if public {
            (
                State::AfterDoctypePublicId,
                "abrupt-doctype-public-identifier",
            )
        } else {
            (
                State::AfterDoctypeSystemId,
                "abrupt-doctype-system-identifier",
            )
        };
        match self.consume() {
            Some(c) if c == quote => self.state = after,
            Some('\0') => self.error("unexpected-null-character"),
            Some('>') => {
                self.error(abrupt);
                self.doctype_force_quirks = true;
                self.end_doctype();
            }
            None => self.doctype_eof(),
            Some(_) => {}
        }
    }

    /// Handles the character after a public identifier, expecting whitespace, >, or the system identifier.
    pub(crate) fn state_after_doctype_public_id(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = State::BetweenDoctypePublicAndSystem,
            Some('>') => self.end_doctype(),
            Some(c @ ('"' | '\'')) => {
                self.error("missing-whitespace-between-doctype-public-and-system-identifiers");
                self.start_doctype_id(false, c);
            }
            None => self.doctype_eof(),
            Some(_) => self.bogus_doctype("missing-quote-before-doctype-system-identifier"),
        }
    }

    /// Skips whitespace between identifiers and starts the system identifier or emits the doctype.
    pub(crate) fn state_between_doctype_public_and_system(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some('>') => self.end_doctype(),
            Some(c @ ('"' | '\'')) => self.start_doctype_id(false, c),
            None => self.doctype_eof(),
            Some(_) => self.bogus_doctype("missing-quote-before-doctype-system-identifier"),
        }
    }

    /// Handles input after the system identifier, emitting the doctype on > or end of input.
    pub(crate) fn state_after_doctype_system_id(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some('>') => self.end_doctype(),
            None => self.doctype_eof(),
            Some(_) => {
                self.error("unexpected-character-after-doctype-system-identifier");
                self.state = State::BogusDoctype;
            }
        }
    }

    /// Discards input until >, emitting the doctype and the end of input at its end.
    pub(crate) fn state_bogus_doctype(&mut self) {
        match self.consume() {
            Some('>') => self.end_doctype(),
            Some('\0') => self.error("unexpected-null-character"),
            None => {
                self.emit_doctype();
                self.emit_eof();
            }
            Some(_) => {}
        }
    }
}
