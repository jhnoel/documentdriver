use crate::*;
use gostd::html::entity;
use std::borrow::Cow;
use std::collections::{HashSet, VecDeque};

// The tokenizer is a port of xmloxide 0.4.3 src/html5/tokenizer.rs, the
// WHATWG tokenizer docxdriver 0.5.2 parses HTML input with. It keeps that
// implementation's error codes and byte offsets, because docxdriver fails on
// the first one and reports it. The script data states are not ported (the
// tree builder rejects <script> first), nor CDATA sections, which HTML
// allows only inside SVG and MathML, both rejected here. The text of a
// comment and the identifiers of a doctype are read but not kept: nothing
// uses them.

/// The kind of a token.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Doctype,
    StartTag,
    EndTag,
    Char,
    Text,
    Comment,
    #[default]
    Eof,
}

/// A token of the input.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    pub(crate) kind: TokenKind,
    /// The tag name or doctype name.
    pub(crate) name: Cow<'static, str>,
    pub(crate) attrs: Vec<Attr>,
    pub(crate) self_closing: bool,
    /// A tag's span in the input: the offset of its '<' and the offset just
    /// after its '>' (0 for other tokens).
    pub(crate) start: i64,
    pub(crate) end: i64,
    /// The character of a `Char`.
    pub(crate) r: char,
    /// The text of a `Text`.
    pub(crate) data: &'a str,
    pub(crate) force_quirks: bool,
}

/// A state of the tokenizer.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum State {
    #[default]
    Data,
    RcData,
    RawText,
    TagOpen,
    EndTagOpen,
    TagName,
    RcDataLessThan,
    RcDataEndTagOpen,
    RcDataEndTagName,
    RawTextLessThan,
    RawTextEndTagOpen,
    RawTextEndTagName,
    BeforeAttrName,
    AttrName,
    AfterAttrName,
    BeforeAttrValue,
    AttrValueDouble,
    AttrValueSingle,
    AttrValueUnquoted,
    AfterAttrValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentLessThan,
    CommentLessThanBang,
    CommentLessThanBangDash,
    CommentLessThanBangDashDash,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    AfterDoctypePublicKeyword,
    BeforeDoctypePublicId,
    DoctypePublicIdDouble,
    DoctypePublicIdSingle,
    AfterDoctypePublicId,
    BetweenDoctypePublicAndSystem,
    AfterDoctypeSystemKeyword,
    BeforeDoctypeSystemId,
    DoctypeSystemIdDouble,
    DoctypeSystemIdSingle,
    AfterDoctypeSystemId,
    BogusDoctype,
    CharRef,
    NamedCharRef,
    AmbiguousAmpersand,
    NumericCharRef,
    HexCharRefStart,
    DecimalCharRefStart,
    HexCharRef,
    DecimalCharRef,
    NumericCharRefEnd,
}

/// The first tokenizer parse error: its WHATWG code and the byte
/// offset (into the newline-normalised input) where it was raised.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct TokError {
    pub(crate) code: &'static str,
    pub(crate) span: usize,
}

/// The attributes of a tag up to which a repeated name is found by a scan
/// of them; a tag with more keeps a set of its names.
const SCANNED_ATTRS: usize = 16;

/// The tokenizer. `pos` is always at a character boundary of `input`.
#[derive(Default)]
pub(crate) struct Tokenizer<'a> {
    pub(crate) input: &'a str,
    pub(crate) pos: usize,
    /// The offset of the last '<' the data, RCDATA or raw-text
    /// state read: where the tag being read starts.
    lt: usize,
    pub(crate) state: State,
    return_state: State,

    tag_name: String,
    tag_attrs: Vec<Attr>,
    tag_self_closing: bool,
    tag_is_end: bool,
    attr_name: String,
    attr_value: TextBuf<'a>,

    pub(crate) doctype_name: String,
    pub(crate) doctype_force_quirks: bool,

    /// The characters of a character reference, or of a possible end tag
    /// in RCDATA or raw text.
    temp_buffer: String,
    pub(crate) pending: VecDeque<Token<'a>>,
    pub(crate) err: Option<TokError>,
    last_start_tag: String,
    has_last_start_tag: bool,
    char_ref_code: u32,
    /// The first attribute name repeated on a start tag.
    pub(crate) duplicate: Option<Cow<'static, str>>,
    /// The attribute names of the current tag, once it has more than
    /// `SCANNED_ATTRS`.
    attr_seen: HashSet<Cow<'static, str>>,
}

/// Returns a tokenizer over `input`, which `normalize_newlines` gave.
pub(crate) fn new_tokenizer(input: &str) -> Tokenizer<'_> {
    Tokenizer {
        input,
        ..Tokenizer::default()
    }
}

/// Returns `s` with CR and CRLF replaced by LF, as the parser reads its
/// input: Node offsets index this string (`s` itself when it has no CR).
pub fn normalize_newlines(s: &str) -> Cow<'_, str> {
    if !s.contains('\r') {
        return Cow::Borrowed(s);
    }
    let mut b = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('\r') {
        b.push_str(&rest[..i]);
        b.push('\n');
        rest = &rest[i + 1..];
        rest = rest.strip_prefix('\n').unwrap_or(rest);
    }
    b.push_str(rest);
    Cow::Owned(b)
}

impl<'a> Tokenizer<'a> {
    /// Records `name` as the last start tag seen.
    pub(crate) fn set_last_start_tag(&mut self, name: &str) {
        self.last_start_tag.clear();
        self.last_start_tag.push_str(name);
        self.has_last_start_tag = true;
    }

    /// Returns the next token. After the first parse error it returns `Eof`
    /// forever: the caller fails on that error, so nothing after it matters.
    pub(crate) fn next_token(&mut self) -> Token<'a> {
        loop {
            if self.err.is_some() {
                return Token::default();
            }
            if let Some(tok) = self.pending.pop_front() {
                return tok;
            }
            self.step();
        }
    }

    /// Advances the tokenizer by one state, dispatching to that state's handler.
    pub(crate) fn step(&mut self) {
        match self.state {
            State::Data => self.state_data(),
            State::RcData => self.state_rc_data(),
            State::RawText => self.state_raw_text(),
            State::TagOpen => self.state_tag_open(),
            State::EndTagOpen => self.state_end_tag_open(),
            State::TagName => self.state_tag_name(),
            State::RcDataLessThan => {
                self.state_text_less_than(State::RcDataEndTagOpen, State::RcData)
            }
            State::RcDataEndTagOpen => {
                self.state_text_end_tag_open(State::RcDataEndTagName, State::RcData)
            }
            State::RcDataEndTagName => self.state_text_end_tag_name(State::RcData),
            State::RawTextLessThan => {
                self.state_text_less_than(State::RawTextEndTagOpen, State::RawText)
            }
            State::RawTextEndTagOpen => {
                self.state_text_end_tag_open(State::RawTextEndTagName, State::RawText)
            }
            State::RawTextEndTagName => self.state_text_end_tag_name(State::RawText),
            State::BeforeAttrName => self.state_before_attr_name(),
            State::AttrName => self.state_attr_name(),
            State::AfterAttrName => self.state_after_attr_name(),
            State::BeforeAttrValue => self.state_before_attr_value(),
            State::AttrValueDouble => self.state_attr_value_quoted('"', State::AttrValueDouble),
            State::AttrValueSingle => self.state_attr_value_quoted('\'', State::AttrValueSingle),
            State::AttrValueUnquoted => self.state_attr_value_unquoted(),
            State::AfterAttrValueQuoted => self.state_after_attr_value_quoted(),
            State::SelfClosingStartTag => self.state_self_closing_start_tag(),
            State::BogusComment => self.state_bogus_comment(),
            State::MarkupDeclarationOpen => self.state_markup_declaration_open(),
            State::CommentStart => self.state_comment_start(),
            State::CommentStartDash => self.state_comment_start_dash(),
            State::Comment => self.state_comment(),
            State::CommentLessThan => self.state_comment_less_than(),
            State::CommentLessThanBang => self.state_comment_less_than_bang(),
            State::CommentLessThanBangDash => self.state_comment_less_than_bang_dash(),
            State::CommentLessThanBangDashDash => self.state_comment_less_than_bang_dash_dash(),
            State::CommentEndDash => self.state_comment_end_dash(),
            State::CommentEnd => self.state_comment_end(),
            State::CommentEndBang => self.state_comment_end_bang(),
            State::Doctype => self.state_doctype(),
            State::BeforeDoctypeName => self.state_before_doctype_name(),
            State::DoctypeName => self.state_doctype_name(),
            State::AfterDoctypeName => self.state_after_doctype_name(),
            State::AfterDoctypePublicKeyword => self.state_after_doctype_keyword(true),
            State::BeforeDoctypePublicId => self.state_before_doctype_id(true),
            State::DoctypePublicIdDouble => self.state_doctype_id(true, '"'),
            State::DoctypePublicIdSingle => self.state_doctype_id(true, '\''),
            State::AfterDoctypePublicId => self.state_after_doctype_public_id(),
            State::BetweenDoctypePublicAndSystem => self.state_between_doctype_public_and_system(),
            State::AfterDoctypeSystemKeyword => self.state_after_doctype_keyword(false),
            State::BeforeDoctypeSystemId => self.state_before_doctype_id(false),
            State::DoctypeSystemIdDouble => self.state_doctype_id(false, '"'),
            State::DoctypeSystemIdSingle => self.state_doctype_id(false, '\''),
            State::AfterDoctypeSystemId => self.state_after_doctype_system_id(),
            State::BogusDoctype => self.state_bogus_doctype(),
            State::CharRef => self.state_char_ref(),
            State::NamedCharRef => self.state_named_char_ref(),
            State::AmbiguousAmpersand => self.state_ambiguous_ampersand(),
            State::NumericCharRef => self.state_numeric_char_ref(),
            State::HexCharRefStart => self.state_numeric_char_ref_start(16),
            State::DecimalCharRefStart => self.state_numeric_char_ref_start(10),
            State::HexCharRef => self.state_digits_char_ref(16),
            State::DecimalCharRef => self.state_digits_char_ref(10),
            State::NumericCharRefEnd => self.state_numeric_char_ref_end(),
        }
    }

    /// Returns the next character without consuming it, or `None` at the end of input.
    pub(crate) fn peek(&self) -> Option<char> {
        match self.input.as_bytes().get(self.pos) {
            Some(&b) if b < 0x80 => Some(b as char),
            Some(_) => self.input.get(self.pos..)?.chars().next(),
            None => None,
        }
    }

    /// Returns and advances past the next character, or `None` at the end of input.
    pub(crate) fn consume(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Steps the position back over `c`, the character just consumed.
    pub(crate) fn reconsume(&mut self, c: char) {
        self.pos -= c.len_utf8();
    }

    /// Reports whether the next bytes equal `needle` case-insensitively.
    pub(crate) fn next_chars_ascii_fold(&self, needle: &str) -> bool {
        let next = self.input.as_bytes().get(self.pos..self.pos + needle.len());
        next.is_some_and(|b| b.eq_ignore_ascii_case(needle.as_bytes()))
    }

    /// Consumes the longest run of bytes that `stop` does not hold for and
    /// returns it. `stop` holds for ASCII bytes or for every other byte, so
    /// the run ends at a character boundary.
    fn take_until(&mut self, stop: impl Fn(u8) -> bool) -> &'a str {
        let rest = self.input.get(self.pos..).unwrap_or("");
        let n = rest.bytes().position(stop).unwrap_or(rest.len());
        self.pos += n;
        &rest[..n]
    }

    /// Records the first tokenizer error code at the current position, if none exists.
    pub(crate) fn error(&mut self, code: &'static str) {
        if self.err.is_none() {
            self.err = Some(TokError {
                code,
                span: self.pos,
            });
        }
    }

    /// Appends `tok` to the pending token queue.
    pub(crate) fn emit(&mut self, tok: Token<'a>) {
        self.pending.push_back(tok);
    }

    /// Queues a text token for `s`, a run of data-state characters
    /// with no NUL, '&' or '<': one token stands for the character tokens of
    /// each of its characters, so a long run costs one token, not one per character.
    fn emit_text(&mut self, s: &'a str) {
        self.emit(Token {
            kind: TokenKind::Text,
            data: s,
            ..Token::default()
        });
    }

    /// Queues a character token for `r`.
    pub(crate) fn emit_char(&mut self, r: char) {
        self.emit(Token {
            kind: TokenKind::Char,
            r,
            ..Token::default()
        });
    }

    /// Queues an `Eof` token.
    pub(crate) fn emit_eof(&mut self) {
        self.emit(Token::default());
    }

    /// Queues a comment token.
    fn emit_comment(&mut self) {
        self.emit(Token {
            kind: TokenKind::Comment,
            ..Token::default()
        });
    }

    /// Finishes the pending attribute and queues the start or end tag token.
    fn emit_current_tag(&mut self) {
        self.finish_attr();
        let name = shared_name(&self.tag_name);
        self.tag_name.clear();
        let (start, end) = (self.lt as i64, self.pos as i64);
        if self.tag_is_end {
            self.emit(Token {
                kind: TokenKind::EndTag,
                name,
                start,
                end,
                ..Token::default()
            });
        } else {
            self.set_last_start_tag(&name);
            let attrs = std::mem::take(&mut self.tag_attrs);
            let self_closing = self.tag_self_closing;
            self.emit(Token {
                kind: TokenKind::StartTag,
                name,
                attrs,
                self_closing,
                start,
                end,
                ..Token::default()
            });
        }
        self.tag_self_closing = false;
    }

    /// Queues the buffered doctype token and clears doctype buffers.
    pub(crate) fn emit_doctype(&mut self) {
        let name = Cow::Owned(std::mem::take(&mut self.doctype_name));
        let force_quirks = self.doctype_force_quirks;
        self.emit(Token {
            kind: TokenKind::Doctype,
            name,
            force_quirks,
            ..Token::default()
        });
        self.create_doctype();
    }

    /// Resets tag buffers and starts a new start or end tag.
    fn create_tag(&mut self, end: bool) {
        self.attr_seen.clear();
        self.tag_name.clear();
        self.tag_attrs.clear();
        self.tag_self_closing = false;
        self.tag_is_end = end;
        self.attr_name.clear();
        self.attr_value.reset();
    }

    /// Finishes the current attribute and starts a blank one.
    fn start_new_attr(&mut self) {
        self.finish_attr();
        self.attr_name.clear();
        self.attr_value.reset();
    }

    /// Appends the current attribute unless its name is empty or
    /// already present. xmloxide keeps the first of duplicate attributes
    /// silently; the duplicate is recorded so the builder can reject it.
    fn finish_attr(&mut self) {
        if self.attr_name.is_empty() {
            return;
        }
        let name = shared_name(&self.attr_name);
        let seen = if self.tag_attrs.len() <= SCANNED_ATTRS {
            self.tag_attrs.iter().any(|a| a.name == name)
        } else {
            if self.attr_seen.is_empty() {
                self.attr_seen
                    .extend(self.tag_attrs.iter().map(|a| a.name.clone()));
            }
            !self.attr_seen.insert(name.clone())
        };
        if !seen {
            self.tag_attrs.push(Attr {
                name,
                value: self.attr_value.as_str().to_string(),
            });
        } else if !self.tag_is_end && self.duplicate.is_none() {
            self.duplicate = Some(name);
        }
        self.attr_name.clear();
        self.attr_value.reset();
    }

    /// Clears the doctype name and quirks flag.
    pub(crate) fn create_doctype(&mut self) {
        self.doctype_name.clear();
        self.doctype_force_quirks = false;
    }

    /// Reports whether the tag name matches the last start tag.
    fn is_appropriate_end_tag(&self) -> bool {
        self.has_last_start_tag && self.tag_name == self.last_start_tag
    }

    /// Moves the buffered reference to the attribute value or emits its characters.
    fn flush_char_ref(&mut self) {
        if is_attr_value_state(self.return_state) {
            self.attr_value.append_copy(&self.temp_buffer);
            self.temp_buffer.clear();
        } else {
            self.emit_temp_buffer_chars();
        }
    }

    /// Emits any characters buffered in `temp_buffer` and clears it.
    fn emit_temp_buffer_chars(&mut self) {
        let buf = std::mem::take(&mut self.temp_buffer);
        for r in buf.chars() {
            self.emit_char(r);
        }
        self.temp_buffer = buf;
        self.temp_buffer.clear();
    }

    /// Emits a run of data characters as one text token and
    /// dispatches on &, <, null, and end of input.
    fn state_data(&mut self) {
        let run = self.take_until(|b| matches!(b, b'<' | b'&' | 0));
        if !run.is_empty() {
            self.emit_text(run);
            return;
        }
        match self.consume() {
            Some('&') => {
                self.return_state = State::Data;
                self.state = State::CharRef;
            }
            Some('<') => {
                self.lt = self.pos - 1;
                self.state = State::TagOpen;
            }
            Some('\0') => {
                self.error("unexpected-null-character");
                self.emit_char('\0');
            }
            None => self.emit_eof(),
            Some(c) => self.emit_char(c),
        }
    }

    /// Emits RCDATA characters and dispatches on &, <, null, and end of input.
    fn state_rc_data(&mut self) {
        match self.consume() {
            Some('&') => {
                self.return_state = State::RcData;
                self.state = State::CharRef;
            }
            Some('<') => {
                self.lt = self.pos - 1;
                self.state = State::RcDataLessThan;
            }
            c => self.text_char(c),
        }
    }

    /// Emits raw-text characters and dispatches on <, null, and end of input.
    fn state_raw_text(&mut self) {
        match self.consume() {
            Some('<') => {
                self.lt = self.pos - 1;
                self.state = State::RawTextLessThan;
            }
            c => self.text_char(c),
        }
    }

    /// Emits a character of RCDATA or raw text, null as U+FFFD, or the end of input.
    fn text_char(&mut self, c: Option<char>) {
        match c {
            Some('\0') => {
                self.error("unexpected-null-character");
                self.emit_char('\u{fffd}');
            }
            None => self.emit_eof(),
            Some(c) => self.emit_char(c),
        }
    }

    /// Dispatches the character after < to tag, markup, or bogus-comment handling.
    fn state_tag_open(&mut self) {
        match self.consume() {
            Some('!') => self.state = State::MarkupDeclarationOpen,
            Some('/') => self.state = State::EndTagOpen,
            Some(c) if ascii::is_alpha(c) => {
                self.create_tag(false);
                self.reconsume(c);
                self.state = State::TagName;
            }
            Some('?') => {
                self.error("unexpected-question-mark-instead-of-tag-name");
                self.reconsume('?');
                self.state = State::BogusComment;
            }
            None => {
                self.error("eof-before-tag-name");
                self.emit_char('<');
                self.emit_eof();
            }
            Some(c) => {
                self.error("invalid-first-character-of-tag-name");
                self.reconsume(c);
                self.state = State::Data;
                self.emit_char('<');
            }
        }
    }

    /// Dispatches the character after </ to an end tag or bogus comment.
    fn state_end_tag_open(&mut self) {
        match self.consume() {
            Some(c) if ascii::is_alpha(c) => {
                self.create_tag(true);
                self.reconsume(c);
                self.state = State::TagName;
            }
            Some('>') => {
                self.error("missing-end-tag-name");
                self.state = State::Data;
            }
            None => {
                self.error("eof-before-tag-name");
                self.emit_char('<');
                self.emit_char('/');
                self.emit_eof();
            }
            Some(c) => {
                self.error("invalid-first-character-of-tag-name");
                self.reconsume(c);
                self.state = State::BogusComment;
            }
        }
    }

    /// Accumulates the lowercased tag name until whitespace, /, >, null, or end of input.
    fn state_tag_name(&mut self) {
        let run = self
            .take_until(|b| matches!(b, b'\t' | b'\n' | b'\x0c' | b' ' | b'/' | b'>' | 0 | 0x80..));
        push_lower(&mut self.tag_name, run);
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = State::BeforeAttrName,
            Some('/') => self.state = State::SelfClosingStartTag,
            Some('>') => {
                self.state = State::Data;
                self.emit_current_tag();
            }
            Some('\0') => {
                self.error("unexpected-null-character");
                self.tag_name.push('\u{fffd}');
            }
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
            Some(c) => self.tag_name.push(ascii::lower_rune(c)),
        }
    }

    /// Checks for </ in RCDATA or raw text, otherwise emitting <.
    fn state_text_less_than(&mut self, end_tag_open: State, text: State) {
        if self.peek() == Some('/') {
            self.consume();
            self.temp_buffer.clear();
            self.state = end_tag_open;
            return;
        }
        self.state = text;
        self.emit_char('<');
    }

    /// Checks for an end tag in RCDATA or raw text, otherwise emitting </.
    fn state_text_end_tag_open(&mut self, end_tag_name: State, text: State) {
        if self.peek().is_some_and(ascii::is_alpha) {
            self.create_tag(true);
            self.state = end_tag_name;
            return;
        }
        self.state = text;
        self.emit_char('<');
        self.emit_char('/');
    }

    /// Matches an end tag against the last start tag in RCDATA or raw text.
    fn state_text_end_tag_name(&mut self, text: State) {
        let c = self.consume();
        match c {
            Some('\t' | '\n' | '\x0c' | ' ') if self.is_appropriate_end_tag() => {
                self.state = State::BeforeAttrName;
            }
            Some('/') if self.is_appropriate_end_tag() => self.state = State::SelfClosingStartTag,
            Some('>') if self.is_appropriate_end_tag() => {
                self.state = State::Data;
                self.emit_current_tag();
            }
            Some(c) if ascii::is_alpha(c) => {
                self.tag_name.push(ascii::lower_rune(c));
                self.temp_buffer.push(c);
            }
            _ => {
                self.emit_char('<');
                self.emit_char('/');
                self.emit_temp_buffer_chars();
                if let Some(c) = c {
                    self.reconsume(c);
                }
                self.state = text;
            }
        }
    }

    /// Skips whitespace before an attribute name and starts the attribute.
    fn state_before_attr_name(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some(c @ ('/' | '>')) => {
                self.reconsume(c);
                self.state = State::AfterAttrName;
            }
            None => self.state = State::AfterAttrName,
            Some('=') => {
                self.error("unexpected-equals-sign-before-attribute-name");
                self.start_new_attr();
                self.attr_name.push('=');
                self.state = State::AttrName;
            }
            Some(c) => {
                self.start_new_attr();
                self.reconsume(c);
                self.state = State::AttrName;
            }
        }
    }

    /// Accumulates the lowercased attribute name until a delimiter or end of input.
    fn state_attr_name(&mut self) {
        let run = self.take_until(|b| {
            matches!(
                b,
                b'\t'
                    | b'\n'
                    | b'\x0c'
                    | b' '
                    | b'/'
                    | b'>'
                    | b'='
                    | 0
                    | b'"'
                    | b'\''
                    | b'<'
                    | 0x80..
            )
        });
        push_lower(&mut self.attr_name, run);
        match self.consume() {
            Some(c @ ('\t' | '\n' | '\x0c' | ' ' | '/' | '>')) => {
                self.reconsume(c);
                self.state = State::AfterAttrName;
            }
            Some('=') => self.state = State::BeforeAttrValue,
            Some('\0') => {
                self.error("unexpected-null-character");
                self.attr_name.push('\u{fffd}');
            }
            Some(c @ ('"' | '\'' | '<')) => {
                self.error("unexpected-character-in-attribute-name");
                self.attr_name.push(c);
            }
            None => self.state = State::AfterAttrName,
            Some(c) => self.attr_name.push(ascii::lower_rune(c)),
        }
    }

    /// Handles whitespace and =, /, >, or the next attribute after an attribute name.
    fn state_after_attr_name(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some('/') => self.state = State::SelfClosingStartTag,
            Some('=') => self.state = State::BeforeAttrValue,
            Some('>') => {
                self.state = State::Data;
                self.emit_current_tag();
            }
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
            Some(c) => {
                self.start_new_attr();
                self.reconsume(c);
                self.state = State::AttrName;
            }
        }
    }

    /// Skips whitespace and selects quoted or unquoted attribute-value parsing.
    fn state_before_attr_value(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => {}
            Some('"') => self.state = State::AttrValueDouble,
            Some('\'') => self.state = State::AttrValueSingle,
            Some('>') => {
                self.error("missing-attribute-value");
                self.state = State::Data;
                self.emit_current_tag();
            }
            None => self.state = State::AttrValueUnquoted,
            Some(c) => {
                self.reconsume(c);
                self.state = State::AttrValueUnquoted;
            }
        }
    }

    /// Accumulates a quoted attribute value until its quote, &, null, or end of input.
    fn state_attr_value_quoted(&mut self, quote: char, self_: State) {
        let run = self.take_until(|b| b == quote as u8 || b == b'&' || b == 0);
        if !run.is_empty() {
            self.attr_value.append_string(run);
        }
        match self.consume() {
            Some(c) if c == quote => self.state = State::AfterAttrValueQuoted,
            Some('&') => {
                self.return_state = self_;
                self.state = State::CharRef;
            }
            Some('\0') => {
                self.error("unexpected-null-character");
                self.attr_value.append_rune('\u{fffd}');
            }
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
            Some(c) => self.attr_value.append_rune(c),
        }
    }

    /// Accumulates an unquoted attribute value until whitespace, >, &, or end of input.
    fn state_attr_value_unquoted(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = State::BeforeAttrName,
            Some('&') => {
                self.return_state = State::AttrValueUnquoted;
                self.state = State::CharRef;
            }
            Some('>') => {
                self.state = State::Data;
                self.emit_current_tag();
            }
            Some('\0') => {
                self.error("unexpected-null-character");
                self.attr_value.append_rune('\u{fffd}');
            }
            Some(c @ ('"' | '\'' | '<' | '=' | '`')) => {
                self.error("unexpected-character-in-unquoted-attribute-value");
                self.attr_value.append_rune(c);
            }
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
            Some(c) => self.attr_value.append_rune(c),
        }
    }

    /// Expects whitespace, /, >, or a new attribute after a quoted value.
    fn state_after_attr_value_quoted(&mut self) {
        match self.consume() {
            Some('\t' | '\n' | '\x0c' | ' ') => self.state = State::BeforeAttrName,
            Some('/') => self.state = State::SelfClosingStartTag,
            Some('>') => {
                self.state = State::Data;
                self.emit_current_tag();
            }
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
            Some(c) => {
                self.error("missing-whitespace-between-attributes");
                self.reconsume(c);
                self.state = State::BeforeAttrName;
            }
        }
    }

    /// Handles > after / as self-closing, otherwise returning to attribute parsing.
    fn state_self_closing_start_tag(&mut self) {
        match self.consume() {
            Some('>') => {
                self.tag_self_closing = true;
                self.state = State::Data;
                self.emit_current_tag();
            }
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
            Some(c) => {
                self.error("unexpected-solidus-in-tag");
                self.reconsume(c);
                self.state = State::BeforeAttrName;
            }
        }
    }

    /// Skips a bogus comment until > or end of input and emits it.
    fn state_bogus_comment(&mut self) {
        match self.consume() {
            Some('>') => {
                self.state = State::Data;
                self.emit_comment();
            }
            None => {
                self.emit_comment();
                self.emit_eof();
            }
            Some('\0') => self.error("unexpected-null-character"),
            Some(_) => {}
        }
    }

    /// Dispatches <! input to comment, doctype, or bogus-comment handling.
    fn state_markup_declaration_open(&mut self) {
        if self.next_chars_ascii_fold("--") {
            self.pos += 2;
            self.state = State::CommentStart;
        } else if self.next_chars_ascii_fold("DOCTYPE") {
            self.pos += 7;
            self.state = State::Doctype;
        } else if self.next_chars_ascii_fold("[CDATA[") {
            self.pos += 7;
            self.error("cdata-in-html-content");
            self.state = State::BogusComment;
        } else {
            self.error("incorrectly-opened-comment");
            self.state = State::BogusComment;
        }
    }

    /// Handles the first character after <!--, covering empty and unended comments.
    fn state_comment_start(&mut self) {
        match self.consume() {
            Some('-') => self.state = State::CommentStartDash,
            Some('>') => {
                self.error("abrupt-closing-of-empty-comment");
                self.state = State::Data;
                self.emit_comment();
            }
            None => self.state = State::Comment,
            Some(c) => {
                self.reconsume(c);
                self.state = State::Comment;
            }
        }
    }

    /// Handles the character after <!---, covering abrupt comment ends.
    fn state_comment_start_dash(&mut self) {
        match self.consume() {
            Some('-') => self.state = State::CommentEnd,
            Some('>') => {
                self.error("abrupt-closing-of-empty-comment");
                self.state = State::Data;
                self.emit_comment();
            }
            None => self.comment_eof(),
            Some(c) => {
                self.reconsume(c);
                self.state = State::Comment;
            }
        }
    }

    /// Records an eof-in-comment error and emits the comment and the end of input.
    fn comment_eof(&mut self) {
        self.error("eof-in-comment");
        self.emit_comment();
        self.emit_eof();
    }

    /// Skips comment characters until <, -, null, or end of input.
    fn state_comment(&mut self) {
        self.take_until(|b| matches!(b, b'<' | b'-' | 0));
        match self.consume() {
            Some('<') => self.state = State::CommentLessThan,
            Some('-') => self.state = State::CommentEndDash,
            Some('\0') => self.error("unexpected-null-character"),
            None => self.comment_eof(),
            Some(_) => {}
        }
    }

    /// Tracks < inside a comment toward a nested-comment sequence.
    fn state_comment_less_than(&mut self) {
        match self.consume() {
            Some('!') => self.state = State::CommentLessThanBang,
            Some('<') => {}
            None => self.state = State::Comment,
            Some(c) => {
                self.reconsume(c);
                self.state = State::Comment;
            }
        }
    }

    /// Checks for - after <! inside a comment.
    fn state_comment_less_than_bang(&mut self) {
        if self.peek() == Some('-') {
            self.consume();
            self.state = State::CommentLessThanBangDash;
            return;
        }
        self.state = State::Comment;
    }

    /// Checks for a second - after <!- inside a comment.
    fn state_comment_less_than_bang_dash(&mut self) {
        if self.peek() == Some('-') {
            self.consume();
            self.state = State::CommentLessThanBangDashDash;
            return;
        }
        self.state = State::CommentEndDash;
    }

    /// Records a nested comment unless > or end of input follows, then continues to comment end.
    fn state_comment_less_than_bang_dash_dash(&mut self) {
        if !matches!(self.peek(), Some('>') | None) {
            self.error("nested-comment");
        }
        self.state = State::CommentEnd;
    }

    /// Handles - inside a comment, entering comment end on another -.
    fn state_comment_end_dash(&mut self) {
        match self.consume() {
            Some('-') => self.state = State::CommentEnd,
            None => self.comment_eof(),
            Some(c) => {
                self.reconsume(c);
                self.state = State::Comment;
            }
        }
    }

    /// Handles >, !, -, or other input after -- inside a comment.
    fn state_comment_end(&mut self) {
        match self.consume() {
            Some('>') => {
                self.state = State::Data;
                self.emit_comment();
            }
            Some('!') => self.state = State::CommentEndBang,
            Some('-') => {}
            None => self.comment_eof(),
            Some(c) => {
                self.reconsume(c);
                self.state = State::Comment;
            }
        }
    }

    /// Handles input after --! inside a comment, emitting on > or end of input.
    fn state_comment_end_bang(&mut self) {
        match self.consume() {
            Some('-') => self.state = State::CommentEndDash,
            Some('>') => {
                self.error("incorrectly-closed-comment");
                self.state = State::Data;
                self.emit_comment();
            }
            None => self.comment_eof(),
            Some(c) => {
                self.reconsume(c);
                self.state = State::Comment;
            }
        }
    }

    /// Starts a character reference, dispatching to named or numeric handling.
    fn state_char_ref(&mut self) {
        self.temp_buffer.clear();
        self.temp_buffer.push('&');
        match self.peek() {
            Some(c) if ascii::is_alnum(c) => self.state = State::NamedCharRef,
            Some('#') => {
                self.consume();
                self.temp_buffer.push('#');
                self.state = State::NumericCharRef;
            }
            _ => {
                self.flush_char_ref();
                self.state = self.return_state;
            }
        }
    }

    /// Keeps xmloxide's matching rule: consume alphanumerics
    /// greedily; a name in the table immediately followed by ';' wins at once,
    /// otherwise the longest legacy (semicolon-optional) name seen is used.
    /// No name is longer than `MAX_ENTITY_NAME`, so the scan stops there: past it
    /// no prefix can match, and the position is reset to a match or the start
    /// either way. Scanning on looked up every longer prefix, quadratic in a
    /// long run of letters after an ampersand.
    fn state_named_char_ref(&mut self) {
        let start = self.pos;
        // The text, the position after it, and whether a semicolon ended it.
        let mut found: Option<(&'static str, usize, bool)> = None;
        while self.pos - start < MAX_ENTITY_NAME && self.peek().is_some_and(ascii::is_alnum) {
            self.consume();
            let name = &self.input[start..self.pos];
            if let Some((text, legacy)) = entity(name) {
                if self.peek() == Some(';') {
                    self.consume();
                    found = Some((text, self.pos, true));
                    break;
                }
                if legacy {
                    found = Some((text, self.pos, false));
                }
            }
        }
        let Some((text, end, had_semi)) = found else {
            self.pos = start;
            self.flush_char_ref();
            self.state = State::AmbiguousAmpersand;
            return;
        };
        self.pos = end;
        if !had_semi {
            if is_attr_value_state(self.return_state)
                && self.peek().is_some_and(|c| c == '=' || ascii::is_alnum(c))
            {
                self.pos = start;
                self.flush_char_ref();
                self.state = self.return_state;
                return;
            }
            self.error("missing-semicolon-after-character-reference");
        }
        self.temp_buffer.clear();
        self.temp_buffer.push_str(text);
        self.flush_char_ref();
        self.state = self.return_state;
    }

    /// Emits text after an unmatched & and reports an unknown reference before ;.
    fn state_ambiguous_ampersand(&mut self) {
        match self.consume() {
            Some(c) if ascii::is_alnum(c) => {
                if is_attr_value_state(self.return_state) {
                    self.attr_value.append_rune(c);
                } else {
                    self.emit_char(c);
                }
            }
            Some(c) => {
                if c == ';' {
                    self.error("unknown-named-character-reference");
                }
                self.reconsume(c);
                self.state = self.return_state;
            }
            None => self.state = self.return_state,
        }
    }

    /// Starts a numeric reference, selecting hex or decimal digit parsing.
    fn state_numeric_char_ref(&mut self) {
        self.char_ref_code = 0;
        if let Some(c @ ('x' | 'X')) = self.peek() {
            self.consume();
            self.temp_buffer.push(c);
            self.state = State::HexCharRefStart;
            return;
        }
        self.state = State::DecimalCharRefStart;
    }

    /// Selects hex or decimal digit parsing when a digit follows, otherwise flushing literally.
    fn state_numeric_char_ref_start(&mut self, base: u32) {
        if self.peek().is_some_and(|c| c.is_digit(base)) {
            self.state = if base == 16 {
                State::HexCharRef
            } else {
                State::DecimalCharRef
            };
            return;
        }
        self.error("absence-of-digits-in-numeric-character-reference");
        self.flush_char_ref();
        self.state = self.return_state;
    }

    /// Accumulates digits for a numeric reference in the given base.
    fn state_digits_char_ref(&mut self, base: u32) {
        let c = self.consume();
        if let Some(d) = c.and_then(|c| c.to_digit(base)) {
            self.char_ref_code = self.char_ref_code.saturating_mul(base).saturating_add(d);
            return;
        }
        if c != Some(';') {
            self.error("missing-semicolon-after-character-reference");
            if let Some(c) = c {
                self.reconsume(c);
            }
        }
        self.state = State::NumericCharRefEnd;
    }

    /// Validates the numeric reference and emits its replacement character.
    fn state_numeric_char_ref_end(&mut self) {
        let code = self.char_ref_code;
        let mut r = char::from_u32(code).unwrap_or('\u{fffd}');
        if code == 0 {
            self.error("null-character-reference");
            r = '\u{fffd}';
        } else if code > 0x10FFFF {
            self.error("character-reference-outside-unicode-range");
        } else if (0xD800..=0xDFFF).contains(&code) {
            self.error("surrogate-character-reference");
        } else if is_noncharacter(code) {
            self.error("noncharacter-character-reference");
        } else if code == 0x0D || (is_control(code) && !is_ascii_whitespace_code(code)) {
            // HTML reads a C1 code as its Windows-1252 character; the error
            // ends the parse, so no one sees the character.
            self.error("control-character-reference");
        }
        self.temp_buffer.clear();
        self.temp_buffer.push(r);
        self.flush_char_ref();
        self.state = self.return_state;
    }
}

/// Appends the ASCII text `s` in lower case to `b`.
fn push_lower(b: &mut String, s: &str) {
    b.extend(s.bytes().map(|c| ascii::lower_byte(c) as char));
}

/// Reports whether `s` is a quoted or unquoted attribute-value state.
fn is_attr_value_state(s: State) -> bool {
    matches!(
        s,
        State::AttrValueDouble | State::AttrValueSingle | State::AttrValueUnquoted
    )
}

/// Reports whether `code` is a Unicode noncharacter.
fn is_noncharacter(code: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&code) || (code <= 0x10FFFF && (code & 0xFFFE) == 0xFFFE)
}

/// Reports whether `code` is a C0 or DEL/C1 control code.
fn is_control(code: u32) -> bool {
    code <= 0x1F || (0x7F..=0x9F).contains(&code)
}

/// Reports whether `code` is ASCII whitespace.
fn is_ascii_whitespace_code(code: u32) -> bool {
    matches!(code, 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

/// The length of the longest name of a named character
/// reference, CounterClockwiseContourIntegral (the WHATWG list is closed:
/// it never changes).
const MAX_ENTITY_NAME: usize = "CounterClockwiseContourIntegral".len();
