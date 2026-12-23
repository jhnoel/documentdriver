//! Seeded mutations of a corpus.

/// SplitMix64: a small generator whose sequence a seed fixes.
pub struct Rng(u64);

impl Rng {
    /// A generator for case `n` of `seed`, independent of the other cases.
    pub fn new(seed: u64, n: u64) -> Rng {
        let mut r = Rng(seed ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        r.next();
        r
    }
    /// The next 64 bits.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number below `n` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    /// One of `v`, which is not empty.
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

/// Changes `b` in one to six places: bit flips, bytes and words with edge
/// values, dictionary tokens, and spans deleted, repeated, moved in from
/// another seed or cut off. One case in 32 is left as it is.
pub fn mutate(r: &mut Rng, mut b: Vec<u8>, seeds: &[Vec<u8>], dict: &[&[u8]]) -> Vec<u8> {
    if r.below(32) == 0 {
        return b;
    }
    for _ in 0..1 + r.below(6) {
        let at = r.below(b.len() + 1);
        let span = |r: &mut Rng, len: usize| {
            let max = [4, 32, 512][r.below(3)];
            let s = r.below(len + 1);
            (s, (s + 1 + r.below(max)).min(len).max(s))
        };
        match r.below(10) {
            0 if at < b.len() => b[at] ^= 1 << r.below(8),
            1 if at < b.len() => {
                b[at] = *r.pick(&[
                    0, 1, 0x7f, 0x80, 0xff, b'<', b'>', b'&', b'"', b'\'', b'\r', b'\n', b' ',
                ])
            }
            2 if at + 4 <= b.len() => {
                let v: u32 = *r.pick(&[
                    0,
                    1,
                    0xffff,
                    0x7fff_ffff,
                    0x8000_0000,
                    0xffff_ffff,
                    0x0001_0000,
                ]);
                let n = *r.pick(&[2, 4]);
                b[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]);
            }
            3 => {
                let (s, e) = span(r, b.len());
                b.drain(s..e);
            }
            4 => {
                let (s, e) = span(r, b.len());
                let copy = b[s..e].repeat(1 + r.below(3));
                b.splice(at..at, copy);
            }
            5 if !seeds.is_empty() => {
                let other = r.pick(seeds);
                let (s, e) = span(r, other.len());
                b.splice(at..at, other[s..e].iter().copied());
            }
            6 if r.below(4) == 0 => b.truncate(at),
            _ if !dict.is_empty() => {
                let token = *r.pick(dict);
                let to = if r.below(2) == 0 {
                    at
                } else {
                    (at + token.len()).min(b.len())
                };
                b.splice(at..to, token.iter().copied());
            }
            _ => b.insert(at, r.next() as u8),
        }
    }
    b
}

/// Adds searches of made-up sheets: cells of the list in any style, their
/// text changed in places, and numbers with about as many digits as a double
/// holds; with a query of the list, a few digits or a piece of the cells.
pub fn searches(seed: u64, cells: &str, queries: &str, out: &mut Vec<Vec<u8>>) {
    let cells: Vec<_> = cells.lines().filter_map(|l| l.split_once('|')).collect();
    let queries: Vec<_> = queries.lines().collect();
    for n in 0..20_000 {
        let mut r = Rng::new(seed, n);
        let mut rows = String::new();
        for _ in 0..1 + r.below(4) {
            rows += "<row>";
            for _ in 0..1 + r.below(60) {
                let (attrs, content) = *r.pick(&cells);
                let mut content = content.to_string();
                for _ in 0..r.below(4) {
                    change_text(&mut r, &mut content);
                }
                let style = r.pick(&[
                    "", " s=\"0\"", " s=\"1\"", " s=\"2\"", " s=\"3\"", " s=\"4\"", " s=\"6\"",
                    " s=\"7\"", " s=\"9\"",
                ]);
                rows += &if r.below(2) == 0 {
                    format!("<c{style}{attrs}>{content}</c>")
                } else {
                    format!("<c><v>{}</v></c>", digits(&mut r))
                };
            }
            rows += "</row>";
        }
        let query = match r.below(4) {
            0 => r.pick(&queries).to_string(),
            1 => {
                let from = r.below(rows.len());
                let len = 1 + r.below(5);
                rows.chars().skip(from).take(len).collect()
            }
            _ => format!("{}{}", r.pick(&["", "", "0", ".", "-"]), r.below(1000)),
        };
        let flags = r.pick(&["", "", "", "i", "i", "f"]);
        out.push(format!("{flags}\n{query}\n{rows}").into_bytes());
    }
}

/// A number of 1 to 19 digits, most with a fraction, many ending in nines
/// or zeros.
fn digits(r: &mut Rng) -> String {
    let len = 1 + r.below(19);
    let same = r.below(len + 1);
    let end = *r.pick(b"09");
    let mut s: String = (0..len)
        .map(|i| {
            char::from(if i < same {
                b'0' + r.below(10) as u8
            } else {
                end
            })
        })
        .collect();
    if r.below(4) > 0 {
        s.insert(r.below(len + 1), '.');
    }
    if r.below(4) == 0 {
        s.insert(0, '-');
    }
    s
}

/// Changes a character of the text of cell content s, so that it stays
/// markup.
fn change_text(r: &mut Rng, s: &mut String) {
    let Some(start) = s.find("<v>").or_else(|| s.find("<t>")).map(|i| i + 3) else {
        return;
    };
    let len = s[start..].find('<').unwrap_or(0);
    let at = start + r.below(len + 1);
    // Not inside a reference or a character.
    if !s.is_char_boundary(at) || s[start..start + len].contains('&') {
        return;
    }
    let new = *r.pick(&[
        "", "0", "0", "1", "5", "9", "99999", ".", "-", "+", "e", "E", " ", "_x0030_", "É",
    ]);
    let old = if r.below(2) == 0 && at < start + len {
        s[at..].chars().next().map_or(0, char::len_utf8)
    } else {
        0
    };
    s.replace_range(at..at + old, new);
}

/// Tokens of cells.
pub const CELL: &[&[u8]] = &[
    b"0",
    b"00",
    b"1",
    b"9",
    b".",
    b"-",
    b"e",
    b"E",
    b"_x0041_",
    b"&#48;",
    b"&amp;",
    b"<v>1</v>",
    b"<c><v>12</v></c>",
    b" t=\"str\"",
    b" t=\"s\"",
    b" s=\"1\"",
    b"<!---->",
    b"</row><row>",
    b"\n",
    b" ",
    b"\xce\xa3",
];

/// Units of UTF-16 text in both byte orders: marks, halves of surrogate
/// pairs, a whole pair and markup.
pub const UTF16: &[&[u8]] = &[
    b"\xFF\xFE",
    b"\xFE\xFF",
    b"\x00\xD8",
    b"\xD8\x00",
    b"\x00\xDC",
    b"\xDC\x00",
    b"\x3D\xD8\x00\xDE",
    b"\xD8\x3D\xDE\x00",
    b"<\0a\0>\0",
    b"\0<\0/\0a\0>",
    b"\0",
];

/// Tokens of link targets.
pub const LINK: &[&[u8]] = &[
    b"http:",
    b"https:",
    b":",
    b" ",
    b"\t",
    b"\0",
    b"\x7f",
    b"//",
    b"\xc2\x85",
];

/// Characters that a name may hold, start with or not.
pub const NAME: &[&[u8]] = &[
    b":",
    b"-",
    b".",
    b"\xc2\xb7",
    b"\xcc\x80",
    b"\xc3\x97",
    b"\xf0\x90\x80\x80",
];

/// Tokens of XML.
pub const XML: &[&[u8]] = &[
    b"<a>",
    b"</a>",
    b"<a/>",
    b"<a b='1'/>",
    b" xmlns=\"u\"",
    b" xmlns:p=\"u\"",
    b" xmlns:p=\"\"",
    b"p:",
    b"xml:space=\"preserve\"",
    b"<!--",
    b"-->",
    b"<![CDATA[",
    b"]]>",
    b"<?p q?>",
    b"<?xml version=\"1.0\"?>",
    b"<!DOCTYPE a [<!ENTITY x \"y\">]>",
    b"&amp;",
    b"&lt;",
    b"&x;",
    b"&#0;",
    b"&#x41;",
    b"&#1114112;",
    b"&#xD800;",
    b"&#xFFFE;",
    b"&",
    b"\xc3\xa9",
    b"\xef\xbf\xbf",
    b"\xed\xa0\x80",
    b"\xf0\x9f\x98\x80",
    b"\xef\xbb\xbf",
    b"\xff\xfe",
    b"=",
    b"\r\n",
    b"\x0b",
];

/// Tokens of HTML.
pub const HTML: &[&[u8]] = &[
    b"<p>",
    b"</p>",
    b"<table>",
    b"</table>",
    b"<tr>",
    b"<td colspan=2>",
    b"</td>",
    b"<tbody>",
    b"<li>",
    b"<ul>",
    b"</ul>",
    b"<br/>",
    b"</br>",
    b"<b>",
    b"</b>",
    b"<i>",
    b"</i>",
    b"<a href=x>",
    b"</a>",
    b"<script>",
    b"</script>",
    b"<style>",
    b"<title>",
    b"<textarea>",
    b"<math><mi>x</mi></math>",
    b"<svg>",
    b"<img src=a>",
    b"<h1>",
    b"</h2>",
    b"<select>",
    b"<option>",
    b"<head>",
    b"<body>",
    b"</body>",
    b"</html>",
    b"<!doctype html>",
    b"<!--",
    b"--!>",
    b"&notit;",
    b"&amp",
    b"&#x80;",
    b"&nbsp;",
    b"&#xD800;",
    b"&copy=",
    b" a=1 A=2",
    b"\0",
    b"\r\n",
    b"\x0c",
    b"\xc3\xa9",
    b"\xf0\x9f\x98\x80",
    b"</",
    b"<?x>",
    b"<![CDATA[x]]>",
    b"<x-y>",
    b"<aside>",
    b"/>",
];

/// Tokens of zip files.
pub const ZIP: &[&[u8]] = &[
    b"PK\x01\x02",
    b"PK\x03\x04",
    b"PK\x05\x06",
    b"PK\x06\x06",
    b"PK\x06\x07",
    b"PK\x07\x08",
    b"\x01\x00\x10\x00",
    b"../",
    b"[Content_Types].xml",
    b".rels",
    b"/",
    b"\\",
];

/// Changes one to three fields of the local or central headers of zip b: a
/// name or extra length, a size, a checksum, the method, the flags or the
/// offset, to an edge value, to one near what it was, or to one that puts
/// the data at the end of the archive.
pub fn zip_headers(r: &mut Rng, mut b: Vec<u8>) -> Vec<u8> {
    let starts = |b: &[u8], sign: &[u8]| -> Vec<usize> {
        let at = b.windows(4).enumerate().filter(|(_, w)| *w == sign);
        at.map(|(i, _)| i).collect()
    };
    let (local, central) = (starts(&b, b"PK\x03\x04"), starts(&b, b"PK\x01\x02"));
    for _ in 0..1 + r.below(3) {
        // (offset, width): flags, method, crc, sizes, name and extra length.
        let (heads, fields): (_, &[(usize, usize)]) = if r.below(3) > 0 {
            let lengths = (26, 2);
            let extra = (28, 2);
            (
                &local,
                &[
                    (6, 2),
                    (8, 2),
                    (14, 4),
                    (18, 4),
                    (22, 4),
                    lengths,
                    lengths,
                    lengths,
                    extra,
                    extra,
                ],
            )
        } else {
            (
                &central,
                &[
                    (8, 2),
                    (10, 2),
                    (16, 4),
                    (20, 4),
                    (20, 4),
                    (24, 4),
                    (28, 2),
                    (30, 2),
                    (32, 2),
                    (42, 4),
                ],
            )
        };
        if heads.is_empty() {
            return b;
        }
        let head = *r.pick(heads);
        let (field, width) = *r.pick(fields);
        let at = head + field;
        if at + width > b.len() {
            continue;
        }
        let mut old = [0; 4];
        old[..width].copy_from_slice(&b[at..at + width]);
        let old = u32::from_le_bytes(old);
        let left = (b.len() - head) as u32;
        let new = match r.below(4) {
            0 => *r.pick(&[0, 1, 8, 9, 0x800, 0x7fff, 0xffff, 0x7fff_ffff, 0xffff_ffff]),
            1 => old.wrapping_add(1 + r.below(40) as u32),
            2 => old.wrapping_sub(1 + r.below(40) as u32),
            _ => left.wrapping_sub(30 + r.below(200) as u32),
        };
        b[at..at + width].copy_from_slice(&new.to_le_bytes()[..width]);
    }
    b
}

/// Tokens of plans.
pub const JSON: &[&[u8]] = &[
    b"{",
    b"}",
    b"[",
    b"]",
    b",",
    b":",
    b"\"",
    b"null",
    b"true",
    b"-1",
    b"1e400",
    b"0.5",
    b"9223372036854775808",
    b"\\u0000",
    b"\\ud800",
    b"\\ud83d\\ude00",
    b"\"op\":",
    b"\"at\":",
    b"\xc3\xa9",
    b"\xff",
    b"//",
    b"\xef\xbb\xbf",
];

/// Values at and past the edges of the types a document's numbers become.
const NUMBERS: &[&str] = &[
    "",
    "0",
    "-1",
    "1",
    "2",
    "-0",
    "+1",
    "01",
    " 1 ",
    "0.5",
    "1e3",
    "1e308",
    "-1e308",
    "1e400",
    "NaN",
    "Inf",
    "127",
    "128",
    "255",
    "256",
    "32767",
    "32768",
    "65535",
    "65536",
    "1048576",
    "1048577",
    "16384",
    "16385",
    "2147483647",
    "2147483648",
    "-2147483648",
    "-2147483649",
    "4294967295",
    "4294967296",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "18446744073709551615",
    "99999999999999999999999",
    "100%",
    "12pt",
    "0x10",
    "FFFFFFFF",
    "\u{661}",
];

/// Text whose characters take several bytes, change length with their case
/// or combine with their neighbours.
const TEXTS: &[&str] = &[
    "\u{e9}",
    "\u{130}",
    "\u{1e9e}\u{df}",
    "\u{1f600}",
    "\u{1f468}\u{200d}\u{1f469}",
    "a\u{301}",
    "\u{fb01}",
    "\u{a0}",
    "\u{2028}",
    "\u{fffd}",
    "\u{feff}",
    "\u{5d0}\u{5d1}",
    "\u{4e2d}\u{6587}",
    "_x000D_",
    "_x",
    "&amp;",
    "&#x10FFFF;",
    "&#13;",
    "  ",
    "\t",
    "$",
    "{",
    "}",
    "\\",
    "'",
    "%",
    "#",
    "!",
    ":",
    "/",
    "..",
    "A1",
    "XFD1048576",
    "Sheet1!A1:B2",
    "#REF!",
    "rId1",
    "rId999",
    "x\u{308}\u{308}",
];

/// The spans of `b` between a pair of double quotes that follow `before`.
fn quoted(b: &[u8], before: u8) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = b[at..].iter().position(|&c| c == b'"').map(|i| at + i) {
        let Some(e) = b[i + 1..]
            .iter()
            .position(|&c| c == b'"')
            .map(|e| i + 1 + e)
        else {
            break;
        };
        // Not a namespace or a relationship type: those end most cases early.
        if i > 0 && b[i - 1] == before && !b[i + 1..e].starts_with(b"http") {
            out.push((i + 1, e));
        }
        at = e + 1;
    }
    out
}

/// The spans of tags (`<` to past `>`) of `b`, the XML declaration left out.
fn tags(b: &[u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = b[at..].iter().position(|&c| c == b'<').map(|i| at + i) {
        let Some(e) = b[i..].iter().position(|&c| c == b'>').map(|e| i + e + 1) else {
            break;
        };
        if b.get(i + 1) != Some(&b'?') {
            out.push((i, e));
        }
        at = e;
    }
    out
}

/// The end of the element whose start tag is `tags[i]`.
fn element_end(b: &[u8], tags: &[(usize, usize)], i: usize) -> usize {
    let mut depth = 0;
    for &(s, e) in &tags[i..] {
        match b.get(s + 1) {
            Some(b'/') => depth -= 1,
            Some(b'!' | b'?') => {}
            _ if b[e - 2] == b'/' => {}
            _ => depth += 1,
        }
        if depth <= 0 {
            return e;
        }
    }
    tags[i].1
}

/// A number or a text to put in place of a value.
fn value(r: &mut Rng) -> &'static [u8] {
    if r.below(32) == 0 {
        return r.pick(&[
            b"\xff" as &[u8],
            b"\xc3",
            b"\x01",
            b"\xed\xa0\x80",
            b"\xef\xbf\xbf",
        ]);
    }
    if r.below(3) == 0 {
        r.pick(TEXTS).as_bytes()
    } else {
        r.pick(NUMBERS).as_bytes()
    }
}

/// Changes markup in one place so that it mostly stays well formed: an
/// attribute's value, a run of digits or a text replaced, an attribute
/// dropped, an element removed, repeated, moved or unwrapped.
pub fn markup(r: &mut Rng, mut b: Vec<u8>) -> Vec<u8> {
    let tags = tags(&b);
    if tags.is_empty() {
        return mutate(r, b, &[], XML);
    }
    let i = r.below(tags.len());
    let (s, e) = tags[i];
    let opens = !matches!(b.get(s + 1), Some(b'/' | b'!' | b'?'));
    match r.below(12) {
        0..=4 => {
            let values = quoted(&b, b'=');
            if !values.is_empty() {
                let (s, e) = *r.pick(&values);
                let v = match r.below(6) {
                    0 => {
                        let (s, e) = *r.pick(&values);
                        b[s..e].to_vec()
                    }
                    1 => [&b[s..e], value(r)].concat(),
                    _ => value(r).to_vec(),
                };
                b.splice(s..e, v);
            }
        }
        5 | 6 => {
            // The text after a tag: replaced, or characters put into it.
            let end = tags.get(i + 1).map_or(b.len(), |t| t.0);
            let text = r.pick(TEXTS).as_bytes();
            match r.below(3) {
                0 => drop(b.splice(e..end, value(r).iter().copied())),
                1 => drop(b.splice(e..e, text.iter().copied())),
                _ => drop(b.splice(end..end, text.iter().copied())),
            }
        }
        7 => {
            let inside: Vec<_> = quoted(&b[s..e], b'=');
            if !inside.is_empty() {
                let (from, to) = *r.pick(&inside);
                let name = b[s..s + from]
                    .iter()
                    .rposition(|&c| matches!(c, b' ' | b'\n' | b'\t'))
                    .unwrap_or(from);
                b.drain(s + name..s + to + 1);
            }
        }
        8 if opens => drop(b.drain(s..element_end(&b, &tags, i))),
        9 | 10 if opens => {
            let copy = b[s..element_end(&b, &tags, i)].to_vec();
            let to = if r.below(2) == 0 { s } else { r.pick(&tags).0 };
            let times = [1, 1, 2, 40][r.below(4)];
            b.splice(to..to, copy.repeat(times));
        }
        _ if opens => {
            let end = element_end(&b, &tags, i);
            if end > e {
                let close = b[..end].iter().rposition(|&c| c == b'<').unwrap_or(e);
                b.drain(close..end);
            }
            b.drain(s..e);
        }
        _ => {}
    }
    b
}

/// Changes a plan in one place: a string or a number replaced by another of
/// its strings or by an edge value.
pub fn json_value(r: &mut Rng, mut b: Vec<u8>) -> Vec<u8> {
    let mut spots = quoted(&b, b' ');
    spots.extend(quoted(&b, b':'));
    spots.extend(quoted(&b, b'['));
    let digits: Vec<usize> = (1..b.len())
        .filter(|&i| b[i].is_ascii_digit() && !b[i - 1].is_ascii_digit())
        .collect();
    if !digits.is_empty() && r.below(2) == 0 {
        let s = *r.pick(&digits);
        let e = b[s..]
            .iter()
            .position(|c| !c.is_ascii_digit())
            .map_or(b.len(), |n| s + n);
        let v = *r.pick(&[
            "0",
            "1",
            "-1",
            "2",
            "7",
            "40",
            "1000",
            "0.5",
            "1e30",
            "2147483648",
            "4294967296",
            "9223372036854775807",
            "9223372036854775808",
            "\"x\"",
            "null",
        ]);
        b.splice(s..e, v.bytes());
    } else if !spots.is_empty() {
        let (s, e) = *r.pick(&spots);
        match r.below(4) {
            0 => {
                let (s2, e2) = *r.pick(&spots);
                let other = b[s2..e2].to_vec();
                b.splice(s..e, other);
            }
            1 => drop(b.splice(e..e, value(r).iter().copied())),
            _ => drop(b.splice(s..e, value(r).iter().copied())),
        }
    }
    b
}
