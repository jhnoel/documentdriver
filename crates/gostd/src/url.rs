//! Port of the parts of Go's `net/url` the program uses. Percent-decoded
//! parts that are not UTF-8 hold U+FFFD for each invalid byte;
//! `path_unescape_bytes` keeps the bytes.
use crate::strconv::quote;
use crate::unicode::utf8;
use crate::{Error as GoError, ErrorValue, Result, errorf, errors};

/// `*url.Error`: a failed operation on a URL.
pub struct Error {
    /// The operation: "parse".
    pub op: String,
    /// The URL.
    pub url: String,
    /// The cause.
    pub err: GoError,
}
impl ErrorValue for Error {
    fn message(&self) -> String {
        format!("{} {}: {}", self.op, quote(&self.url), self.err)
    }
    fn unwrap_errors(&self) -> Vec<GoError> {
        vec![self.err.clone()]
    }
}

/// `url.EscapeError`: a malformed percent escape, held quoted (its bytes may not be UTF-8).
pub struct EscapeError(pub String);
impl ErrorValue for EscapeError {
    fn message(&self) -> String {
        format!("invalid URL escape {}", self.0)
    }
}

/// `url.InvalidHostError`: a character a host cannot have.
pub struct InvalidHostError(pub String);
impl ErrorValue for InvalidHostError {
    fn message(&self) -> String {
        format!("invalid character {} in host name", quote(&self.0))
    }
}

/// `url.Userinfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Userinfo {
    /// The user name.
    pub username: String,
    /// The password, if one is set.
    pub password: Option<String>,
}

/// `url.URL`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct URL {
    /// The scheme, in lower case.
    pub scheme: String,
    /// What follows the scheme when it does not start with a slash.
    pub opaque: String,
    /// The user name and password.
    pub user: Option<Userinfo>,
    /// "host" or "host:port".
    pub host: String,
    /// The path, decoded.
    pub path: String,
    /// The fragment, decoded, without '#'.
    pub fragment: String,
    /// The query as written, without '?'.
    pub raw_query: String,
    /// The path as written, when it is not the default encoding of `path`.
    pub raw_path: String,
    /// The fragment as written, when it is not the default encoding.
    pub raw_fragment: String,
    /// A '?' with an empty query.
    pub force_query: bool,
    /// An empty host written without "//".
    pub omit_host: bool,
}

/// What a text is escaped for.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Path,
    PathSegment,
    Host,
    Zone,
    UserPassword,
    QueryComponent,
    Fragment,
}

/// Go's encoding table: whether `c` is written as `%XX`.
fn should_escape(c: u8, mode: Mode) -> bool {
    if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') {
        return false;
    }
    let plain: &[u8] = match mode {
        Mode::Path => b"$&+,/:;=@",
        Mode::PathSegment => b"$&+:=@",
        Mode::Host | Mode::Zone => b"!\"$&'()*+,:;<=>[]",
        Mode::UserPassword => b"$&+,;=",
        Mode::QueryComponent => b"",
        Mode::Fragment => b"!$&()*+,/:;=?@",
    };
    !plain.contains(&c)
}

fn hex2(s: &[u8]) -> Option<u8> {
    let digit = |i: usize| (*s.get(i)? as char).to_digit(16);
    Some((digit(1)? << 4 | digit(2)?) as u8)
}

fn unescape(s: &[u8], mode: Mode) -> Result<Vec<u8>> {
    // The text shown is cut at a byte, so quote the bytes.
    let bad = |i: usize| {
        GoError::of(EscapeError(crate::strconv::quote_bytes(
            &s[i..s.len().min(i + 3)],
        )))
    };
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'%' => {
                let v = hex2(&s[i..]).ok_or_else(|| bad(i))?;
                let percent = v == b'%';
                // A host has only %25 (a zone) and bytes past ASCII escaped.
                if mode == Mode::Host && v < 0x80 && !percent {
                    return Err(bad(i));
                }
                if mode == Mode::Zone && !percent && v != b' ' && should_escape(v, Mode::Host) {
                    return Err(bad(i));
                }
                out.push(v);
                i += 3;
                continue;
            }
            b'+' if mode == Mode::QueryComponent => out.push(b' '),
            c => {
                if matches!(mode, Mode::Host | Mode::Zone) && c < 0x80 && should_escape(c, mode) {
                    return Err(GoError::of(InvalidHostError((c as char).to_string())));
                }
                out.push(c);
            }
        }
        i += 1;
    }
    Ok(out)
}

fn unescape_text(s: &str, mode: Mode) -> Result<String> {
    unescape(s.as_bytes(), mode).map(|b| utf8::lossy(&b))
}

fn escape(s: &str, mode: Mode) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in crate::os::bytes(s).iter() {
        if b == b' ' && mode == Mode::QueryComponent {
            out.push('+');
        } else if b.is_ascii() && !should_escape(b, mode) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

/// `url.PathUnescape`.
pub fn path_unescape(s: &str) -> Result<String> {
    unescape_text(s, Mode::PathSegment)
}
/// `url.PathUnescape` with bytes that may not be UTF-8.
pub fn path_unescape_bytes(s: &str) -> Result<Vec<u8>> {
    unescape(s.as_bytes(), Mode::PathSegment)
}
/// `url.PathEscape`.
pub fn path_escape(s: &str) -> String {
    escape(s, Mode::PathSegment)
}
/// `url.QueryUnescape`.
pub fn query_unescape(s: &str) -> Result<String> {
    unescape_text(s, Mode::QueryComponent)
}
/// `url.QueryEscape`.
pub fn query_escape(s: &str) -> String {
    escape(s, Mode::QueryComponent)
}

/// The scheme and what follows its colon; "" and the whole without one.
fn get_scheme(s: &str) -> Result<(&str, &str)> {
    for (i, c) in s.bytes().enumerate() {
        match c {
            b'a'..=b'z' | b'A'..=b'Z' => {}
            b'0'..=b'9' | b'+' | b'-' | b'.' if i > 0 => {}
            b':' if i == 0 => return Err(errors::new("missing protocol scheme")),
            b':' => return Ok((&s[..i], &s[i + 1..])),
            _ => break,
        }
    }
    Ok(("", s))
}

/// `url.Parse`; an error has value `url::Error`.
pub fn parse(raw: &str) -> Result<URL> {
    let failed = |url: &str, err| {
        GoError::of(Error {
            op: "parse".into(),
            url: url.into(),
            err,
        })
    };
    let (u, frag) = raw.split_once('#').unwrap_or((raw, ""));
    let mut url = parse_main(u).map_err(|e| failed(u, e))?;
    if !frag.is_empty() {
        url.fragment = unescape_text(frag, Mode::Fragment).map_err(|e| failed(raw, e))?;
        if escape(&url.fragment, Mode::Fragment) != frag {
            url.raw_fragment = frag.to_string();
        }
    }
    Ok(url)
}

/// Parses a URL without its fragment.
fn parse_main(raw: &str) -> Result<URL> {
    if raw.bytes().any(|c| c < b' ' || c == 0x7F) {
        return Err(errors::new("net/url: invalid control character in URL"));
    }
    let mut url = URL::default();
    if raw == "*" {
        url.path = "*".into();
        return Ok(url);
    }
    let (scheme, mut rest) = get_scheme(raw)?;
    url.scheme = scheme.to_ascii_lowercase();
    match rest.split_once('?') {
        Some((path, "")) => {
            url.force_query = true;
            rest = path;
        }
        Some((path, query)) => {
            url.raw_query = query.to_string();
            rest = path;
        }
        None => {}
    }
    if !rest.starts_with('/') {
        if !url.scheme.is_empty() {
            url.opaque = rest.to_string();
            return Ok(url);
        }
        if rest.split('/').next().is_some_and(|s| s.contains(':')) {
            return Err(errors::new(
                "first path segment in URL cannot contain colon",
            ));
        }
    }
    if rest.starts_with("//") && (!url.scheme.is_empty() || !rest.starts_with("///")) {
        let authority = &rest[2..];
        let (authority, path) = authority.split_at(authority.find('/').unwrap_or(authority.len()));
        (url.user, url.host) = parse_authority(&url.scheme, authority)?;
        rest = path;
    } else if !url.scheme.is_empty() && rest.starts_with('/') {
        url.omit_host = true;
    }
    url.path = unescape_text(rest, Mode::Path)?;
    if escape(&url.path, Mode::Path) != rest {
        url.raw_path = rest.to_string();
    }
    Ok(url)
}

fn parse_authority(scheme: &str, authority: &str) -> Result<(Option<Userinfo>, String)> {
    let Some((info, host)) = authority.rsplit_once('@') else {
        return Ok((None, parse_host(scheme, authority)?));
    };
    let host = parse_host(scheme, host)?;
    if !info
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-._:~!$&'()*+,;=%@".contains(c))
    {
        return Err(errors::new("net/url: invalid userinfo"));
    }
    let (name, password) = match info.split_once(':') {
        Some((n, p)) => (n, Some(p)),
        None => (info, None),
    };
    let username = unescape_text(name, Mode::UserPassword)?;
    let password = password
        .map(|p| unescape_text(p, Mode::UserPassword))
        .transpose()?;
    Ok((Some(Userinfo { username, password }), host))
}

/// Fails unless `port` is empty or a colon and digits.
fn check_port(port: &str) -> Result<()> {
    if port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Ok(());
    }
    Err(errorf!("invalid port {} after host", quote(port)))
}

fn parse_host(scheme: &str, host: &str) -> Result<String> {
    match host.rfind('[') {
        Some(0) => {
            let Some(end) = host.rfind(']') else {
                return Err(errors::new("missing ']' in host"));
            };
            let port = &host[end + 1..];
            check_port(port)?;
            let name = &host[1..end];
            let name = match name.find("%25") {
                Some(i) => {
                    let mut b = unescape(&name.as_bytes()[..i], Mode::Host)?;
                    b.extend(unescape(&name.as_bytes()[i..], Mode::Zone)?);
                    b
                }
                None => unescape(name.as_bytes(), Mode::Host)?,
            };
            match addr::parse(&name) {
                Err(e) => return Err(errorf!(wrap e; "invalid host: {e}")),
                Ok(addr::Kind::V4) => return Err(errors::new("invalid IP-literal")),
                Ok(addr::Kind::V6) => {}
            }
            return Ok(format!("[{}]{port}", utf8::lossy(&name)));
        }
        Some(_) => return Err(errors::new("invalid IP-literal")),
        None => {}
    }
    if let (Some(first), Some(last)) = (host.find(':'), host.rfind(':')) {
        // http and https allow one colon; others keep Go's old leniency.
        check_port(
            &host[if matches!(scheme, "http" | "https") {
                first
            } else {
                last
            }..],
        )?;
    }
    unescape_text(host, Mode::Host)
}

/// `netip.ParseAddr`, as far as a URL needs it.
mod addr {
    use super::*;
    use crate::strconv::quote_bytes;

    /// The family of an address.
    pub enum Kind {
        V4,
        V6,
    }

    /// `netip.ParseAddr`'s error: the input, what is wrong, and where.
    struct ParseAddrError {
        input: Vec<u8>,
        msg: &'static str,
        at: Vec<u8>,
    }
    impl ErrorValue for ParseAddrError {
        fn message(&self) -> String {
            let at = if self.at.is_empty() {
                String::new()
            } else {
                format!(" (at {})", quote_bytes(&self.at))
            };
            format!("ParseAddr({}): {}{at}", quote_bytes(&self.input), self.msg)
        }
    }

    fn fail<T>(input: &[u8], msg: &'static str, at: &[u8]) -> Result<T> {
        Err(GoError::of(ParseAddrError {
            input: input.to_vec(),
            msg,
            at: at.to_vec(),
        }))
    }

    pub fn parse(s: &[u8]) -> Result<Kind> {
        match s.iter().find(|c| b".:%".contains(c)) {
            Some(b'.') => v4(s, s).map(|_| Kind::V4),
            Some(b':') => v6(s).map(|_| Kind::V6),
            Some(_) => fail(s, "missing IPv6 address", b""),
            None => fail(s, "unable to parse IP", b""),
        }
    }

    /// Checks the dotted address `s`, a part of `input`.
    fn v4(input: &[u8], s: &[u8]) -> Result<()> {
        let (mut val, mut pos, mut digits) = (0u32, 0, 0);
        for (i, &c) in s.iter().enumerate() {
            match c {
                b'0'..=b'9' => {
                    if digits == 1 && val == 0 {
                        return fail(input, "IPv4 field has octet with leading zero", b"");
                    }
                    val = val * 10 + (c - b'0') as u32;
                    digits += 1;
                    if val > 255 {
                        return fail(input, "IPv4 field has value >255", b"");
                    }
                }
                b'.' => {
                    if i == 0 || i == s.len() - 1 || s[i - 1] == b'.' {
                        return fail(input, "IPv4 field must have at least one digit", &s[i..]);
                    }
                    if pos == 3 {
                        return fail(input, "IPv4 address too long", b"");
                    }
                    (val, digits) = (0, 0);
                    pos += 1;
                }
                _ => return fail(input, "unexpected character", &s[i..]),
            }
        }
        if pos < 3 {
            fail(input, "IPv4 address too short", b"")
        } else {
            Ok(())
        }
    }

    fn v6(input: &[u8]) -> Result<()> {
        let mut s = input;
        if let Some(i) = s.iter().position(|&c| c == b'%') {
            if i + 1 == s.len() {
                return fail(input, "zone must be a non-empty string", b"");
            }
            s = &s[..i];
        }
        let mut ellipsis = false;
        if let Some(rest) = s.strip_prefix(b"::") {
            ellipsis = true;
            s = rest;
            if s.is_empty() {
                return Ok(());
            }
        }
        let mut n = 0; // bytes of the address read
        while n < 16 {
            let off = s.iter().take_while(|c| c.is_ascii_hexdigit()).count();
            if off > 4 {
                return fail(input, "each group must have 4 or less digits", s);
            }
            if off == 0 {
                return fail(
                    input,
                    "each colon-separated field must have at least one digit",
                    s,
                );
            }
            if s.get(off) == Some(&b'.') {
                if !ellipsis && n != 12 {
                    return fail(
                        input,
                        "embedded IPv4 address must replace the final 2 fields of the address",
                        s,
                    );
                }
                if n + 4 > 16 {
                    return fail(
                        input,
                        "too many hex fields to fit an embedded IPv4 at the end of the address",
                        s,
                    );
                }
                v4(input, s)?;
                s = b"";
                n += 4;
                break;
            }
            n += 2;
            s = &s[off..];
            match s {
                [] => break,
                [b':'] => return fail(input, "colon must be followed by more characters", s),
                [b':', ..] => s = &s[1..],
                _ => return fail(input, "unexpected character, want colon", s),
            }
            if s[0] == b':' {
                if ellipsis {
                    return fail(input, "multiple :: in address", s);
                }
                ellipsis = true;
                s = &s[1..];
                if s.is_empty() {
                    break;
                }
            }
        }
        if !s.is_empty() {
            return fail(input, "trailing garbage after address", s);
        }
        match (n < 16, ellipsis) {
            (true, false) => fail(input, "address string too short", b""),
            (false, true) => fail(
                input,
                "the :: must expand to at least one field of zeros",
                b"",
            ),
            _ => Ok(()),
        }
    }
}

/// `raw` if it is a valid encoding of `decoded`, else the default one.
fn encoded(raw: &str, decoded: &str, mode: Mode) -> String {
    let valid = |c: u8| b"!$&'()*+,;=:@[]%".contains(&c) || !should_escape(c, mode);
    if !raw.is_empty()
        && raw.bytes().all(valid)
        && unescape_text(raw, mode).is_ok_and(|s| s == decoded)
    {
        return raw.to_string();
    }
    escape(decoded, mode)
}

impl URL {
    /// `URL.EscapedPath`.
    pub fn escaped_path(&self) -> String {
        if self.path == "*" && self.raw_path.is_empty() {
            return "*".into();
        }
        encoded(&self.raw_path, &self.path, Mode::Path)
    }
    /// `URL.EscapedFragment`.
    pub fn escaped_fragment(&self) -> String {
        encoded(&self.raw_fragment, &self.fragment, Mode::Fragment)
    }
}

/// `Userinfo.String`.
impl std::fmt::Display for Userinfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&escape(&self.username, Mode::UserPassword))?;
        match &self.password {
            Some(p) => write!(f, ":{}", escape(p, Mode::UserPassword)),
            None => Ok(()),
        }
    }
}

/// `URL.String`.
impl std::fmt::Display for URL {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = String::new();
        if !self.scheme.is_empty() {
            s = format!("{}:", self.scheme);
        }
        if !self.opaque.is_empty() {
            s += &self.opaque;
        } else {
            let no_host = self.host.is_empty() && self.user.is_none();
            if !(no_host && (self.scheme.is_empty() || self.omit_host)) {
                if !no_host || !self.path.is_empty() {
                    s += "//";
                }
                if let Some(u) = &self.user {
                    s += &format!("{u}@");
                }
                s += &escape(&self.host, Mode::Host);
            }
            let path = self.escaped_path();
            let mut path = path.as_str();
            if self.omit_host && no_host && path.starts_with("//") {
                s += "%2F";
                path = &path[1..];
            }
            if !path.is_empty() && !path.starts_with('/') && !self.host.is_empty() {
                s.push('/');
            }
            if s.is_empty() && path.split('/').next().is_some_and(|p| p.contains(':')) {
                s += "./";
            }
            s += path;
        }
        if self.force_query || !self.raw_query.is_empty() {
            s.push('?');
            s += &self.raw_query;
        }
        if !self.fragment.is_empty() {
            s.push('#');
            s += &self.escaped_fragment();
        }
        f.write_str(&s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        let u = parse("HTTPS://me:p%40@ex.com:80/a%20b/%2f?q=1#f g").unwrap();
        assert_eq!(
            (u.scheme.as_str(), u.host.as_str(), u.path.as_str()),
            ("https", "ex.com:80", "/a b//")
        );
        assert_eq!(
            u.to_string(),
            "https://me:p%40@ex.com:80/a%20b/%2f?q=1#f%20g"
        );
        assert_eq!(parse("mailto:a@b.c").unwrap().opaque, "a@b.c");
        for (s, want) in [
            (
                "http://a b/",
                "parse \"http://a b/\": invalid character \" \" in host name",
            ),
            (
                "http://h/%zz",
                "parse \"http://h/%zz\": invalid URL escape \"%zz\"",
            ),
            (
                "http://h:x/",
                "parse \"http://h:x/\": invalid port \":x\" after host",
            ),
            (":a", "parse \":a\": missing protocol scheme"),
            (
                "http://[::g]/",
                "parse \"http://[::g]/\": invalid host: ParseAddr(\"::g\"): each colon-separated field must have at least one digit (at \"g\")",
            ),
        ] {
            assert_eq!(parse(s).unwrap_err().to_string(), want);
        }
    }

    #[test]
    fn escaping() {
        assert_eq!(path_unescape("a%2Fb+c%C3%A9").unwrap(), "a/b+cé");
        assert_eq!(
            path_unescape("%é").unwrap_err().to_string(),
            "invalid URL escape \"%é\""
        );
        let u = URL {
            scheme: "file".into(),
            path: "/srv/a b;é".into(),
            ..URL::default()
        };
        assert_eq!(u.to_string(), "file:///srv/a%20b;%C3%A9");
    }
}
