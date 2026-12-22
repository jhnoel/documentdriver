//! The badtext target: recorded applies on packages whose XML holds bytes
//! that are not UTF-8. Both programs must do the same, and a part the port
//! does not say it changed must be in its output byte for byte.

use crate::mutate::Rng;
use crate::program::{Inputs, unbind};
use gostd::json;
use gostd::zip::{FileHeader, Reader, Writer};
use parity::{Case, Store};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::rc::Rc;

/// Bytes that are not UTF-8: a byte of none, the start of a character, a
/// surrogate, the end of a character, an overlong form.
const BAD: &[&[u8]] = &[b"\xff", b"\xc3", b"\xed\xa0\x80", b"\x80", b"\xc0\xaf"];

/// The members of a package, by name.
type Parts = Vec<(Vec<u8>, Vec<u8>)>;

/// Reports whether a case is one the target starts from.
pub fn starts(c: &Case) -> bool {
    c.args.iter().any(|a| a == "apply")
}

/// A recorded apply, with bad bytes in many XML parts of its packages or in
/// one, and its plan as it was but for its base.
pub fn case(r: &mut Rng, cases: &[Case], store: &Store) -> io::Result<(Case, Inputs)> {
    let c = r.pick(cases).clone();
    let mut inputs = BTreeMap::new();
    for (name, h) in &c.inputs {
        let mut b = store.blob(h)?;
        if b.starts_with(b"PK") {
            b = package(r, b);
        } else {
            unbind(&mut b);
        }
        inputs.insert(name.clone(), b);
    }
    let mut stdin = c.stdin.as_ref().map(|h| store.blob(h)).transpose()?;
    stdin.iter_mut().for_each(unbind);
    Ok((c, (inputs, stdin)))
}

/// The members of a package that opens; None for any other.
fn members(b: &[u8]) -> Option<Parts> {
    let z = Reader::new(Rc::new(b.to_vec())).ok()?;
    z.file
        .iter()
        .map(|f| Some((f.header.name.clone(), f.read_all().ok()?)))
        .collect()
}

/// Puts bad bytes into the package.
fn package(r: &mut Rng, b: Vec<u8>) -> Vec<u8> {
    let Some(mut parts) = members(&b) else {
        return b;
    };
    let xml: Vec<usize> = (0..parts.len())
        .filter(|&i| {
            parts[i].1.trim_ascii_start().starts_with(b"<")
                || parts[i].1.starts_with(b"\xef\xbb\xbf<")
        })
        .collect();
    if xml.is_empty() {
        return b;
    }
    let one = (r.below(2) == 0).then(|| *r.pick(&xml));
    for i in xml {
        // Most packages must still open: damage in the parts that lead to the
        // others hides everything behind it.
        let leads = [
            b".rels".as_slice(),
            b"[Content_Types].xml",
            b"/workbook.xml",
            b"/document.xml",
            b"/presentation.xml",
            b"/pages.xml",
        ];
        let often = if leads.iter().any(|l| parts[i].0.ends_with(l)) {
            1
        } else {
            12
        };
        if one.map_or(r.below(16) < often, |o| o == i) {
            spoil(r, &mut parts[i].1);
        }
    }
    let mut w = Writer::new(Vec::new());
    for (name, body) in &parts {
        let h = FileHeader {
            name: name.clone(),
            method: gostd::zip::DEFLATE,
            ..Default::default()
        };
        if w.create_header(h).is_err() || w.write_all(body).is_err() {
            return b;
        }
    }
    if w.close().is_err() {
        b
    } else {
        w.into_inner()
    }
}

/// Puts bad bytes into one to three attribute values or texts of a part.
fn spoil(r: &mut Rng, b: &mut Vec<u8>) {
    for _ in 0..1 + r.below(3) {
        let at = places(b);
        if at.is_empty() {
            return;
        }
        let (at, bad) = (*r.pick(&at), *r.pick(BAD));
        b.splice(at..at, bad.iter().copied());
    }
}

/// Where a part takes other text and stays well formed: in the values of
/// attributes that declare no namespace, and in text that is not only space.
fn places(b: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let end = b[i..]
                .iter()
                .position(|&c| c == b'<')
                .map_or(b.len(), |n| i + n);
            if end < b.len()
                && !b[i..end].trim_ascii().is_empty()
                && !b[i..end].starts_with(b"\xef\xbb\xbf")
            {
                // Not inside a character reference: before the text or after it.
                out.extend([i, end]);
            }
            i = end;
            continue;
        }
        let plain = b
            .get(i + 1)
            .is_some_and(|c| !matches!(c, b'?' | b'!' | b'/'));
        let start = i;
        let mut quote = None;
        i += 1;
        while i < b.len() && (quote.is_some() || b[i] != b'>') {
            match quote {
                None if matches!(b[i], b'"' | b'\'') => {
                    quote = Some(b[i]);
                    let name = b[start..i]
                        .rsplit(|c| c.is_ascii_whitespace())
                        .next()
                        .unwrap_or_default();
                    if plain && !name.starts_with(b"xmlns") {
                        out.push(i + 1);
                    }
                }
                Some(q) if b[i] == q => quote = None,
                _ => {}
            }
            i += 1;
        }
        i += 1;
    }
    out
}

/// What is wrong with the port's output: a part it did not name that is not
/// as it was in the input. Counts the parts it compared.
pub fn untouched(
    c: &Case,
    inputs: &BTreeMap<String, Vec<u8>>,
    stdout: &[u8],
    files: &BTreeMap<String, Vec<u8>>,
    compared: &mut u64,
) -> Option<String> {
    let v = json::parse(stdout).ok()?;
    let saved = v.get("saved")?.as_str()?;
    let output = files.get(saved)?;
    let input = c
        .args
        .iter()
        .find_map(|a| inputs.get(a).filter(|b| b.starts_with(b"PK")))?;
    if input == output {
        return None;
    }
    let changed: Vec<&str> = v
        .get("parts")?
        .as_array()?
        .iter()
        .filter_map(|p| p.as_str())
        .collect();
    let named = |n: &[u8]| {
        changed
            .iter()
            .any(|p| p.trim_start_matches('/').as_bytes().eq_ignore_ascii_case(n))
    };
    let (before, after) = (members(input)?, members(output));
    let Some(after) = after else {
        return Some("the output is no package".into());
    };
    let after: BTreeMap<_, _> = after.into_iter().collect();
    for (name, body) in before.iter().filter(|(n, _)| !named(n)) {
        *compared += 1;
        if after.get(name) != Some(body) {
            return Some(format!(
                "untouched part {} is not as it was",
                String::from_utf8_lossy(name)
            ));
        }
    }
    let new = after
        .keys()
        .find(|n| !named(n) && !before.iter().any(|(b, _)| b == *n))?;
    Some(format!(
        "new part {} is not named",
        String::from_utf8_lossy(new)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bad bytes go into values and text only: with them taken out, the part
    /// is what it was.
    #[test]
    fn places_are_in_values_and_text() {
        let xml =
            br#"<?xml version="1.0"?><!-- c --><a xmlns="u" b='1>'> <t>x&amp;y</t><c d=""/></a>"#;
        let at: Vec<&[u8]> = places(xml)
            .into_iter()
            .map(|i| &xml[i..(i + 3).min(xml.len())])
            .collect();
        assert_eq!(at, [&b"1>'"[..], b"x&a", b"</t", b"\"/>"]);
        assert!(places(b"<a").is_empty());
    }

    /// A part that changed and is not named is found, and one that is named
    /// is not looked at.
    #[test]
    fn finds_a_changed_part() {
        let zip = |body: &[u8]| {
            let mut w = Writer::new(Vec::new());
            for (n, b) in [("a.xml", b"<a/>".as_slice()), ("b.xml", body)] {
                w.create_header(FileHeader {
                    name: n.into(),
                    ..Default::default()
                })
                .unwrap();
                w.write_all(b).unwrap();
            }
            w.close().unwrap();
            w.into_inner()
        };
        let c = Case {
            args: ["xlsx", "apply", "in.xlsx"].map(String::from).to_vec(),
            ..Default::default()
        };
        let inputs = BTreeMap::from([("in.xlsx".to_string(), zip(b"<b>\xff</b>"))]);
        let files = BTreeMap::from([("in.xlsx".to_string(), zip("<b>\u{fffd}</b>".as_bytes()))]);
        let mut n = 0;
        let what = untouched(
            &c,
            &inputs,
            br#"{"saved":"in.xlsx","parts":["/a.xml"]}"#,
            &files,
            &mut n,
        );
        assert_eq!(what.unwrap(), "untouched part b.xml is not as it was");
        assert_eq!(
            untouched(
                &c,
                &inputs,
                br#"{"saved":"in.xlsx","parts":["/B.xml"]}"#,
                &files,
                &mut n
            ),
            None
        );
        assert_eq!(n, 2);
    }
}
