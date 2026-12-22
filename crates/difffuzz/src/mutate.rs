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
            5 => {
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
