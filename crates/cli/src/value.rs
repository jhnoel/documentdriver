use crate::*;
use gostd::strconv::quote;
use std::collections::HashSet;
use std::rc::Rc;

/// A JSON value's kind.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Kind {
    #[default]
    Null,
    Bool,
    Number,
    String,
    Array,
    Object,
}

/// Names the kind as error messages do.
impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(match self {
            Kind::Null => "null",
            Kind::Bool => "a boolean",
            Kind::Number => "a number",
            Kind::String => "a string",
            Kind::Array => "a list",
            Kind::Object => "an object",
        })
    }
}

/// One parsed JSON value with its place in the text.
#[derive(Clone, Default, Debug)]
pub struct Value {
    pub kind: Kind,
    /// The value of a Bool.
    pub bool: bool,
    /// The value of a String.
    pub str: String,
    /// The text of a Number as written.
    pub num: String,
    /// An Array's elements.
    pub items: Vec<Rc<Value>>,
    /// An Object's members, in text order.
    pub members: Vec<Member>,
    /// Where the value starts in the text, in bytes.
    pub off: i64,
    /// Where it ends.
    pub end: i64,
}

/// One entry of an object.
#[derive(Clone, Default, Debug)]
pub struct Member {
    pub key: String,
    /// The byte offset of the key's opening quote.
    pub key_off: i64,
    pub value: Rc<Value>,
}

impl Value {
    /// Returns the member named key, or None.
    pub fn get(&self, key: &str) -> Option<&Rc<Value>> {
        self.members.iter().find(|m| m.key == key).map(|m| &m.value)
    }
}

/// The deepest nesting parse_json accepts.
pub const MAX_DEPTH: i64 = 128;

type Result<T> = std::result::Result<T, Error>;

/// Parses one JSON document strictly: RFC 8259 grammar, valid UTF-8, no
/// duplicate keys, at most MAX_DEPTH levels. The error is an invalid_json
/// Error with a span.
pub fn parse_json(text: &[u8]) -> Result<Rc<Value>> {
    if std::str::from_utf8(text).is_err() {
        return Err(Error::new(
            CODE_INVALID_JSON,
            "",
            "the plan is not valid UTF-8",
        ));
    }
    let mut p = JsonParser {
        s: text,
        i: 0,
        depth: 0,
    };
    p.space();
    let v = p.value()?;
    p.space();
    if p.i < p.s.len() {
        return Err(p.fail(p.i, "unexpected text after the JSON value"));
    }
    Ok(Rc::new(v))
}

struct JsonParser<'a> {
    s: &'a [u8],
    i: usize,
    depth: i64,
}

impl JsonParser<'_> {
    /// Returns an invalid_json error at byte offset at with message msg.
    fn fail(&self, at: usize, msg: impl Into<String>) -> Error {
        let at = at.min(self.s.len());
        let mut e = Error::new(CODE_INVALID_JSON, "", msg);
        e.span = Some(span_of(
            self.s,
            at as i64,
            (at + 1).min(self.s.len()) as i64,
        ));
        e
    }

    /// The byte at the current position.
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    /// Skips JSON whitespace at the parser's current position.
    fn space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.i += 1;
        }
    }

    /// Parses the JSON value at the current position and returns it.
    fn value(&mut self) -> Result<Value> {
        let start = self.i;
        let Some(c) = self.peek() else {
            return Err(self.fail(self.i, "the JSON ends where a value should be"));
        };
        match c {
            b'{' => return self.nested(Self::object),
            b'[' => return self.nested(Self::array),
            b'"' => {
                let str = self.str()?;
                return Ok(Value {
                    kind: Kind::String,
                    str,
                    off: start as i64,
                    end: self.i as i64,
                    ..Value::default()
                });
            }
            b'-' | b'0'..=b'9' => return self.number(),
            _ => {}
        }
        for (text, kind, bool) in [
            ("true", Kind::Bool, true),
            ("false", Kind::Bool, false),
            ("null", Kind::Null, false),
        ] {
            if self.s[self.i..].starts_with(text.as_bytes()) {
                self.i += text.len();
                return Ok(Value {
                    kind,
                    bool,
                    off: start as i64,
                    end: self.i as i64,
                    ..Value::default()
                });
            }
        }
        Err(self.fail(self.i, "expected a JSON value"))
    }

    /// Parses a list or an object one nesting level down, failing when
    /// MAX_DEPTH is exceeded.
    fn nested(&mut self, f: fn(&mut Self) -> Result<Value>) -> Result<Value> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.fail(
                self.i,
                format!("the JSON is nested more than {MAX_DEPTH} levels deep"),
            ));
        }
        let v = f(self)?;
        self.depth -= 1;
        Ok(v)
    }

    /// Parses a JSON object at the current position and returns it.
    fn object(&mut self) -> Result<Value> {
        let mut v = Value {
            kind: Kind::Object,
            off: self.i as i64,
            ..Value::default()
        };
        self.i += 1;
        self.space();
        if self.peek() == Some(b'}') {
            self.i += 1;
            v.end = self.i as i64;
            return Ok(v);
        }
        let mut seen = HashSet::new();
        loop {
            self.space();
            if self.peek() != Some(b'"') {
                return Err(self.fail(self.i, "expected a key in double quotes"));
            }
            let key_off = self.i;
            let key = self.str()?;
            if !seen.insert(key.clone()) {
                let mut e = self.fail(key_off, format!("duplicate key {}", quote(&key)));
                e.span = Some(span_of(self.s, key_off as i64, self.i as i64));
                return Err(e);
            }
            self.space();
            if self.peek() != Some(b':') {
                return Err(self.fail(self.i, "expected : after the key"));
            }
            self.i += 1;
            self.space();
            let value = Rc::new(self.value()?);
            v.members.push(Member {
                key,
                key_off: key_off as i64,
                value,
            });
            self.space();
            match self.peek() {
                None => return Err(self.fail(self.i, "the JSON ends inside an object")),
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    v.end = self.i as i64;
                    return Ok(v);
                }
                _ => return Err(self.fail(self.i, "expected , or } in the object")),
            }
        }
    }

    /// Parses a JSON array at the current position and returns it.
    fn array(&mut self) -> Result<Value> {
        let mut v = Value {
            kind: Kind::Array,
            off: self.i as i64,
            ..Value::default()
        };
        self.i += 1;
        self.space();
        if self.peek() == Some(b']') {
            self.i += 1;
            v.end = self.i as i64;
            return Ok(v);
        }
        loop {
            self.space();
            v.items.push(Rc::new(self.value()?));
            self.space();
            match self.peek() {
                None => return Err(self.fail(self.i, "the JSON ends inside a list")),
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    v.end = self.i as i64;
                    return Ok(v);
                }
                _ => return Err(self.fail(self.i, "expected , or ] in the list")),
            }
        }
    }

    /// Skips decimal digits and returns how many there were.
    fn digits(&mut self) -> usize {
        let start = self.i;
        while let Some(b'0'..=b'9') = self.peek() {
            self.i += 1;
        }
        self.i - start
    }

    /// Parses a JSON number at the current position and returns it.
    fn number(&mut self) -> Result<Value> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        let int_start = self.i;
        let n = self.digits();
        if n == 0 {
            return Err(self.fail(start, "malformed number"));
        }
        if self.s[int_start] == b'0' && n > 1 {
            return Err(self.fail(start, "malformed number: leading zero"));
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            if self.digits() == 0 {
                return Err(self.fail(start, "malformed number"));
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.i += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.i += 1;
            }
            if self.digits() == 0 {
                return Err(self.fail(start, "malformed number"));
            }
        }
        let num = String::from_utf8_lossy(&self.s[start..self.i]).into_owned();
        Ok(Value {
            kind: Kind::Number,
            num,
            off: start as i64,
            end: self.i as i64,
            ..Value::default()
        })
    }

    /// Parses a JSON string at the current position and returns its value.
    fn str(&mut self) -> Result<String> {
        let start = self.i;
        self.i += 1;
        let mut b = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.fail(start, "the JSON ends inside a string")),
                Some(b'"') => {
                    self.i += 1;
                    // The text is UTF-8, and is cut at ASCII bytes only.
                    return Ok(String::from_utf8(b).unwrap_or_default());
                }
                Some(0..0x20) => {
                    return Err(self.fail(
                        self.i,
                        "control character in a string; write it as an escape",
                    ));
                }
                Some(b'\\') => {
                    let c = self.escape()?;
                    b.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                Some(c) => {
                    b.push(c);
                    self.i += 1;
                }
            }
        }
    }

    /// Decodes one escape sequence, returning an error when malformed.
    fn escape(&mut self) -> Result<char> {
        let at = self.i;
        self.i += 1;
        let Some(c) = self.peek() else {
            return Err(self.fail(at, "the JSON ends inside a string"));
        };
        self.i += 1;
        Ok(match c {
            b'"' | b'\\' | b'/' => c as char,
            b'b' => '\x08',
            b'f' => '\x0c',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let Some(mut r) = self.hex4() else {
                    return Err(self.fail(at, "malformed \\u escape"));
                };
                if (0xD800..0xDC00).contains(&r) && self.s[self.i..].starts_with(b"\\u") {
                    self.i += 2;
                    if let Some(lo @ 0xDC00..0xE000) = self.hex4() {
                        r = 0x10000 + ((r - 0xD800) << 10) + (lo - 0xDC00);
                    }
                }
                match char::from_u32(r) {
                    Some(c) => c,
                    None => return Err(self.fail(at, "unpaired surrogate in a \\u escape")),
                }
            }
            _ => return Err(self.fail(at, "unknown escape in a string")),
        })
    }

    /// Parses the next four hex digits.
    fn hex4(&mut self) -> Option<u32> {
        let h = self.s.get(self.i..self.i + 4)?;
        if !h.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        self.i += 4;
        Some(
            h.iter()
                .fold(0, |n, c| n * 16 + (*c as char).to_digit(16).unwrap_or(0)),
        )
    }
}

/// The span of the byte range [start, end) of text.
pub fn span_of(text: &[u8], start: i64, end: i64) -> Span {
    let lc = |at: i64| {
        let at = at.clamp(0, text.len() as i64) as usize;
        let head = &text[..at];
        let line = head.iter().filter(|c| **c == b'\n').count() as i64 + 1;
        let last = head.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
        // The end of an unknown field with escapes in its name can stand
        // inside a character: each byte of the cut one counts, as in Go.
        let runes = gostd::unicode::utf8::rune_count(&head[last..]) as i64;
        (line, runes + 1)
    };
    let (line, column) = lc(start);
    let (end_line, end_column) = lc(end);
    Span {
        line,
        column,
        end_line,
        end_column,
    }
}
