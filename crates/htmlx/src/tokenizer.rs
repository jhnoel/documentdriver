use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum TokenKind {
    #[default]
    TokDoctype = 0,
    TokStartTag = 1,
    TokEndTag = 2,
    TokChar = 3,
    TokText = 4,
    TokComment = 5,
    TokEOF = 6,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    /// tag name or doctype name
    pub(crate) name: String,
    pub(crate) attrs: Vec<Attr>,
    pub(crate) self_closing: bool,
    /// start and end are a tag's span in the input: the offset of its
    /// '<' and the offset just after its '>' (0 for other tokens).
    pub(crate) start: i64,
    pub(crate) end: i64,
    /// tokChar
    pub(crate) r: char,
    /// tokComment, tokText
    pub(crate) data: String,
    pub(crate) has_name: bool,
    pub(crate) has_public: bool,
    pub(crate) has_system: bool,
    pub(crate) public_id: String,
    pub(crate) system_id: String,
    pub(crate) force_quirks: bool,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum State {
    #[default]
    SData = 0,
    SRCData = 1,
    SRawText = 2,
    SPlaintext = 3,
    STagOpen = 4,
    SEndTagOpen = 5,
    STagName = 6,
    SRCDataLessThan = 7,
    SRCDataEndTagOpen = 8,
    SRCDataEndTagName = 9,
    SRawTextLessThan = 10,
    SRawTextEndTagOpen = 11,
    SRawTextEndTagName = 12,
    SBeforeAttrName = 13,
    SAttrName = 14,
    SAfterAttrName = 15,
    SBeforeAttrValue = 16,
    SAttrValueDouble = 17,
    SAttrValueSingle = 18,
    SAttrValueUnquoted = 19,
    SAfterAttrValueQuoted = 20,
    SSelfClosingStartTag = 21,
    SBogusComment = 22,
    SMarkupDeclarationOpen = 23,
    SCommentStart = 24,
    SCommentStartDash = 25,
    SComment = 26,
    SCommentLessThan = 27,
    SCommentLessThanBang = 28,
    SCommentLessThanBangDash = 29,
    SCommentLessThanBangDashDash = 30,
    SCommentEndDash = 31,
    SCommentEnd = 32,
    SCommentEndBang = 33,
    SDoctype = 34,
    SBeforeDoctypeName = 35,
    SDoctypeName = 36,
    SAfterDoctypeName = 37,
    SAfterDoctypePublicKeyword = 38,
    SBeforeDoctypePublicID = 39,
    SDoctypePublicIDDouble = 40,
    SDoctypePublicIDSingle = 41,
    SAfterDoctypePublicID = 42,
    SBetweenDoctypePublicAndSystem = 43,
    SAfterDoctypeSystemKeyword = 44,
    SBeforeDoctypeSystemID = 45,
    SDoctypeSystemIDDouble = 46,
    SDoctypeSystemIDSingle = 47,
    SAfterDoctypeSystemID = 48,
    SBogusDoctype = 49,
    SCharRef = 50,
    SNamedCharRef = 51,
    SAmbiguousAmpersand = 52,
    SNumericCharRef = 53,
    SHexCharRefStart = 54,
    SDecimalCharRefStart = 55,
    SHexCharRef = 56,
    SDecimalCharRef = 57,
    SNumericCharRefEnd = 58,
}

/// tokError is the first tokenizer parse error: its WHATWG code and the byte
/// offset (into the newline-normalised input) where it was raised.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TokError {
    pub(crate) code: String,
    pub(crate) span: i64,
}

#[derive(Clone, Default)]
pub(crate) struct Tokenizer {
    pub(crate) input: String,
    pub(crate) pos: Cell<i64>,
    /// lt is the offset of the last '<' the data, RCDATA or raw-text
    /// state read: where the tag being read starts.
    pub(crate) lt: Cell<i64>,
    pub(crate) state: Cell<State>,
    pub(crate) return_state: Cell<State>,
    pub(crate) tag_name: RefCell<ByteBuf>,
    pub(crate) tag_attrs: RefCell<Vec<Attr>>,
    pub(crate) tag_self_closing: Cell<bool>,
    pub(crate) tag_is_end: Cell<bool>,
    pub(crate) attr_name: RefCell<ByteBuf>,
    pub(crate) attr_value: RefCell<TextBuf>,
    pub(crate) comment: RefCell<String>,
    pub(crate) doctype_name: RefCell<String>,
    pub(crate) has_doctype_name: Cell<bool>,
    pub(crate) doctype_public: RefCell<String>,
    pub(crate) has_doctype_public: Cell<bool>,
    pub(crate) doctype_system: RefCell<String>,
    pub(crate) has_doctype_system: Cell<bool>,
    pub(crate) doctype_force_quirks: Cell<bool>,
    pub(crate) temp_buffer: RefCell<ByteBuf>,
    pub(crate) pending: RefCell<Vec<Token>>,
    pub(crate) head: Cell<i64>,
    pub(crate) err: RefCell<Option<Rc<TokError>>>,
    pub(crate) last_start_tag: RefCell<String>,
    pub(crate) has_last_start_tag: Cell<bool>,
    pub(crate) char_ref_code: Cell<u32>,
    /// first attribute name repeated on a start tag
    pub(crate) duplicate: RefCell<String>,
    /// attribute names of the current tag
    pub(crate) attr_seen: RefCell<std::collections::BTreeMap<String, bool>>,
    /// named references looked up, by name
    pub(crate) entities: RefCell<std::collections::BTreeMap<String, EntityMemo>>,
    /// the attributes of the start tags emitted
    pub(crate) attr_slab: RefCell<Slab<Attr>>,
}

/// newTokenizer returns a tokenizer over input with CR and CRLF normalised to LF.
pub(crate) fn new_tokenizer(input: &str) -> Rc<Tokenizer> {
    todo!()
}

/// NormalizeNewlines returns s with CR and CRLF replaced by LF, as the
/// parser reads its input: Node offsets index this string (s itself when
/// it has no CR).
pub fn normalize_newlines(s: &str) -> String {
    todo!()
}

impl Tokenizer {
    /// setState sets the tokenizer state to s.
    pub(crate) fn set_state(&self, s: State) {
        todo!()
    }

    /// setLastStartTag records name as the last start tag seen.
    pub(crate) fn set_last_start_tag(&self, name: &str) {
        todo!()
    }

    /// next returns the next token. After the first parse error it returns EOF
    /// forever: the caller fails on that error, so nothing after it matters.
    pub(crate) fn next(&self) -> Token {
        todo!()
    }

    /// step advances the tokenizer by one state, dispatching to that state's handler.
    pub(crate) fn step(&self) {
        todo!()
    }

    /// stepDoctypeOrRef dispatches doctype and character-reference states to their handlers.
    pub(crate) fn step_doctype_or_ref(&self) {
        todo!()
    }
}

/// eof is the sentinel consume and peek return at the end of input.
pub(crate) const EOF: i32 = -1;

impl Tokenizer {
    /// peek returns the next rune without consuming it, or eof at end of input.
    pub(crate) fn peek(&self) -> char {
        todo!()
    }

    /// consume returns and advances past the next rune, or eof at end of input.
    pub(crate) fn consume(&self) -> char {
        todo!()
    }

    /// reconsume steps the position back over rune r.
    pub(crate) fn reconsume(&self, r: char) {
        todo!()
    }

    /// nextCharsASCIIFold reports whether the next bytes equal needle case-insensitively.
    pub(crate) fn next_chars_ascii_fold(&self, needle: &str) -> bool {
        todo!()
    }

    /// error records the first tokenizer error code at the current position, if none exists.
    pub(crate) fn error(&self, code: &str) {
        todo!()
    }

    /// emit appends tok to the pending token queue.
    pub(crate) fn emit(&self, tok: &Token) {
        todo!()
    }

    /// emitText queues a text token for s, a run of data-state characters
    /// with no NUL, '&' or '<': one token stands for the character tokens of
    /// each of its runes, so a long run costs one token, not one per character.
    pub(crate) fn emit_text(&self, s: &str) {
        todo!()
    }

    /// emitChar queues a character token for rune r.
    pub(crate) fn emit_char(&self, r: char) {
        todo!()
    }

    /// emitEOF queues an EOF token.
    pub(crate) fn emit_eof(&self) {
        todo!()
    }

    /// emitComment queues the buffered comment token and clears the buffer.
    pub(crate) fn emit_comment(&self) {
        todo!()
    }

    /// emitCurrentTag finishes the pending attribute and queues the start or end tag token.
    pub(crate) fn emit_current_tag(&self) {
        todo!()
    }

    /// emitDoctype queues the buffered doctype token and clears doctype buffers.
    pub(crate) fn emit_doctype(&self) {
        todo!()
    }

    /// createTag resets tag buffers and starts a new start or end tag.
    pub(crate) fn create_tag(&self, end: bool) {
        todo!()
    }

    /// startNewAttr finishes the current attribute and starts a blank one.
    pub(crate) fn start_new_attr(&self) {
        todo!()
    }

    /// finishAttr appends the current attribute unless its name is empty or
    /// already present. xmloxide keeps the first of duplicate attributes
    /// silently; the duplicate is recorded so the builder can reject it.
    pub(crate) fn finish_attr(&self) {
        todo!()
    }

    /// createDoctype clears the doctype name, identifiers, and quirks flag.
    pub(crate) fn create_doctype(&self) {
        todo!()
    }

    /// isAppropriateEndTag reports whether the tag name matches the last start tag.
    pub(crate) fn is_appropriate_end_tag(&self) -> bool {
        todo!()
    }
}

/// isAttrValueState reports whether s is a quoted or unquoted attribute-value state.
pub(crate) fn is_attr_value_state(s: State) -> bool {
    todo!()
}

impl Tokenizer {
    /// flushCharRef moves the buffered reference to the attribute value or emits its characters.
    pub(crate) fn flush_char_ref(&self) {
        todo!()
    }

    /// emitTempBufferChars emits any characters buffered in tempBuffer and clears it.
    pub(crate) fn emit_temp_buffer_chars(&self) {
        todo!()
    }

    /// stateData emits a run of data characters as one text token and
    /// dispatches on &, <, null, and EOF.
    pub(crate) fn state_data(&self) {
        todo!()
    }

    /// stateRCData emits RCDATA characters and dispatches on &, <, null, and EOF.
    pub(crate) fn state_rc_data(&self) {
        todo!()
    }

    /// stateRawText emits raw-text characters and dispatches on <, null, and EOF.
    pub(crate) fn state_raw_text(&self) {
        todo!()
    }

    /// statePlaintext emits plaintext characters, replacing null with U+FFFD.
    pub(crate) fn state_plaintext(&self) {
        todo!()
    }

    /// stateTagOpen dispatches the character after < to tag, markup, or bogus-comment handling.
    pub(crate) fn state_tag_open(&self) {
        todo!()
    }

    /// stateEndTagOpen dispatches the character after </ to an end tag or bogus comment.
    pub(crate) fn state_end_tag_open(&self) {
        todo!()
    }

    /// stateTagName accumulates the lowercased tag name until whitespace, /, >, null, or EOF.
    pub(crate) fn state_tag_name(&self) {
        todo!()
    }

    /// stateTextLessThan checks for </ in RCDATA or raw text, otherwise emitting <.
    pub(crate) fn state_text_less_than(&self, end_tag_open: State, text: State) {
        todo!()
    }

    /// stateTextEndTagOpen checks for an end tag in RCDATA or raw text, otherwise emitting </.
    pub(crate) fn state_text_end_tag_open(&self, end_tag_name: State, text: State) {
        todo!()
    }

    /// stateTextEndTagName matches an end tag against the last start tag in RCDATA or raw text.
    pub(crate) fn state_text_end_tag_name(&self, text: State) {
        todo!()
    }

    /// stateBeforeAttrName skips whitespace before an attribute name and starts the attribute.
    pub(crate) fn state_before_attr_name(&self) {
        todo!()
    }

    /// stateAttrName accumulates the lowercased attribute name until a delimiter or EOF.
    pub(crate) fn state_attr_name(&self) {
        todo!()
    }

    /// stateAfterAttrName handles whitespace and =, /, >, or the next attribute after an attribute name.
    pub(crate) fn state_after_attr_name(&self) {
        todo!()
    }

    /// stateBeforeAttrValue skips whitespace and selects quoted or unquoted attribute-value parsing.
    pub(crate) fn state_before_attr_value(&self) {
        todo!()
    }

    /// stateAttrValueQuoted accumulates a quoted attribute value until its quote, &, null, or EOF.
    pub(crate) fn state_attr_value_quoted(&self, quote: u8, self_: State) {
        todo!()
    }

    /// stateAttrValueUnquoted accumulates an unquoted attribute value until whitespace, >, &, or EOF.
    pub(crate) fn state_attr_value_unquoted(&self) {
        todo!()
    }

    /// stateAfterAttrValueQuoted expects whitespace, /, >, or a new attribute after a quoted value.
    pub(crate) fn state_after_attr_value_quoted(&self) {
        todo!()
    }

    /// stateSelfClosingStartTag handles > after / as self-closing, otherwise returning to attribute parsing.
    pub(crate) fn state_self_closing_start_tag(&self) {
        todo!()
    }

    /// stateBogusComment accumulates a bogus comment until > or EOF and emits it.
    pub(crate) fn state_bogus_comment(&self) {
        todo!()
    }

    /// stateMarkupDeclarationOpen dispatches <! input to comment, doctype, or bogus-comment handling.
    pub(crate) fn state_markup_declaration_open(&self) {
        todo!()
    }

    /// stateCommentStart handles the first character after <!--, covering empty and EOF comments.
    pub(crate) fn state_comment_start(&self) {
        todo!()
    }

    /// stateCommentStartDash handles the character after <!---, covering abrupt comment ends.
    pub(crate) fn state_comment_start_dash(&self) {
        todo!()
    }

    /// stateComment accumulates comment characters until <, -, null, or EOF.
    pub(crate) fn state_comment(&self) {
        todo!()
    }

    /// stateCommentLessThan tracks < inside a comment toward a nested-comment sequence.
    pub(crate) fn state_comment_less_than(&self) {
        todo!()
    }

    /// stateCommentLessThanBang checks for - after <! inside a comment.
    pub(crate) fn state_comment_less_than_bang(&self) {
        todo!()
    }

    /// stateCommentLessThanBangDash checks for a second - after <!-- inside a comment.
    pub(crate) fn state_comment_less_than_bang_dash(&self) {
        todo!()
    }

    /// stateCommentLessThanBangDashDash records a nested comment unless > or EOF follows, then continues to comment end.
    pub(crate) fn state_comment_less_than_bang_dash_dash(&self) {
        todo!()
    }

    /// stateCommentEndDash handles - inside a comment, entering comment end on another -.
    pub(crate) fn state_comment_end_dash(&self) {
        todo!()
    }

    /// stateCommentEnd handles > , !, -, or other input after -- inside a comment.
    pub(crate) fn state_comment_end(&self) {
        todo!()
    }

    /// stateCommentEndBang handles input after --! inside a comment, emitting on > or EOF.
    pub(crate) fn state_comment_end_bang(&self) {
        todo!()
    }

    /// stateCharRef starts a character reference, dispatching to named or numeric handling.
    pub(crate) fn state_char_ref(&self) {
        todo!()
    }

    /// stateNamedCharRef keeps xmloxide's matching rule: consume alphanumerics
    /// greedily; a name in the table immediately followed by ';' wins at once,
    /// otherwise the longest legacy (semicolon-optional) name seen is used.
    /// No name is longer than maxEntityName, so the scan stops there: past it
    /// no prefix can match, and the position is reset to a match or the start
    /// either way. Scanning on looked up every longer prefix, quadratic in a
    /// long run of letters after an ampersand.
    pub(crate) fn state_named_char_ref(&self) {
        todo!()
    }

    /// stateAmbiguousAmpersand emits text after an unmatched & and reports an unknown reference before ;.
    pub(crate) fn state_ambiguous_ampersand(&self) {
        todo!()
    }

    /// stateNumericCharRef starts a numeric reference, selecting hex or decimal digit parsing.
    pub(crate) fn state_numeric_char_ref(&self) {
        todo!()
    }

    /// stateNumericCharRefStart selects hex or decimal digit parsing when a digit follows, otherwise flushing literally.
    pub(crate) fn state_numeric_char_ref_start(&self, digit: &mut dyn FnMut(char) -> bool) {
        todo!()
    }

    /// stateDigitsCharRef accumulates digits for a numeric reference in the given base.
    pub(crate) fn state_digits_char_ref(&self, base: u32) {
        todo!()
    }
}

/// saturatingMul returns the product of a and b clamped to MaxUint32.
pub(crate) fn saturating_mul(a: u32, b: u32) -> u32 {
    todo!()
}

/// saturatingAdd returns the sum of a and b clamped to MaxUint32.
pub(crate) fn saturating_add(a: u32, b: u32) -> u32 {
    todo!()
}

impl Tokenizer {
    /// stateNumericCharRefEnd validates the numeric reference and emits its replacement character.
    pub(crate) fn state_numeric_char_ref_end(&self) {
        todo!()
    }
}

/// isNoncharacter reports whether code is a Unicode noncharacter.
pub(crate) fn is_noncharacter(code: u32) -> bool {
    todo!()
}

/// isControl reports whether code is a C0 or DEL/C1 control code.
pub(crate) fn is_control(code: u32) -> bool {
    todo!()
}

/// isASCIIWhitespaceCode reports whether code is ASCII whitespace.
pub(crate) fn is_ascii_whitespace_code(code: u32) -> bool {
    todo!()
}

/// numericRefReplacement returns the Windows-1252 replacement for a C1 code, otherwise the code itself.
pub(crate) fn numeric_ref_replacement(code: u32) -> char {
    todo!()
}

/// entityMemo is what lookupEntity and isLegacyEntity give for one name;
/// legacy is 0 until isLegacyEntity has been asked, then 1 for false and
/// 2 for true.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct EntityMemo {
    pub(crate) repl: String,
    pub(crate) ok: bool,
    pub(crate) legacy: u8,
}

impl Tokenizer {
    /// entity is lookupEntity(name), remembered per tokenizer: a document
    /// names few references many times, and each lookup builds strings.
    pub(crate) fn entity(&self, name: &str) -> EntityMemo {
        todo!()
    }

    /// legacy is isLegacyEntity(name), remembered beside entity.
    pub(crate) fn legacy(&self, name: &str) -> bool {
        todo!()
    }
}

/// maxEntityName is the length of the longest name of a named character
/// reference, CounterClockwiseContourIntegral (the WHATWG list is closed:
/// it never changes).
pub(crate) const MAX_ENTITY_NAME: i64 = 31;

/// lookupEntity returns the replacement of a named character reference
/// (name without its semicolon), using the standard library's copy of the
/// WHATWG table. html.UnescapeString falls back to a legacy prefix when the
/// full name is unknown; that fallback leaves the semicolon in place, so a
/// result ending in ';' is not an exact match (except for &semi;).
pub(crate) fn lookup_entity(name: &str) -> Option<String> {
    todo!()
}

/// isLegacyEntity reports whether name is one of the references recognised
/// without a semicolon. Their replacements never end in an ASCII
/// alphanumeric, while the standard library's shorter-prefix fallback
/// leaves the rest of the name (alphanumerics) in place.
pub(crate) fn is_legacy_entity(name: &str) -> bool {
    todo!()
}

/// hexDigitValue returns the value of an ASCII hexadecimal digit, or zero otherwise.
pub(crate) fn hex_digit_value(r: char) -> u32 {
    todo!()
}
