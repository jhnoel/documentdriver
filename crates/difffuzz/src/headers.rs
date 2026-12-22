//! Damage to the headers of a zip archive and to nothing else: the local
//! header of a member, its entry in the central directory, and the end
//! record.

use crate::mutate::Rng;
use gostd::zip::Reader;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A header field: where it starts and how many bytes it has.
type Field = (usize, usize);

/// The fields of a local header: signature, version, flags, method, time,
/// date, checksum, both sizes, and the lengths of the name and the extra
/// field.
const LOCAL: &[Field] = &[
    (0, 4),
    (4, 2),
    (6, 2),
    (8, 2),
    (10, 2),
    (12, 2),
    (14, 4),
    (18, 4),
    (22, 4),
    (26, 2),
    (28, 2),
];

/// The fields of a central directory entry: those of the local header after
/// the version of the writer, then the length of the comment, the disk, the
/// attributes and the offset of the local header.
const CENTRAL: &[Field] = &[
    (0, 4),
    (4, 2),
    (6, 2),
    (8, 2),
    (10, 2),
    (12, 2),
    (14, 2),
    (16, 4),
    (20, 4),
    (24, 4),
    (28, 2),
    (30, 2),
    (32, 2),
    (34, 2),
    (36, 2),
    (38, 4),
    (42, 4),
];

/// The fields of the end record: the disks, the numbers of entries, the size
/// and the offset of the directory, and the length of the comment.
const END: &[Field] = &[(4, 2), (6, 2), (8, 2), (10, 2), (12, 4), (16, 4), (20, 2)];

/// The number of `n` bytes at `at`, or None past the end.
fn get(b: &[u8], (at, n): Field) -> Option<usize> {
    let bytes = b.get(at..at.checked_add(n)?)?;
    Some(
        bytes
            .iter()
            .rev()
            .fold(0, |v, &x| (v << 8) | usize::from(x)),
    )
}

/// Writes the low bytes of `v` into a field, if the archive has it.
fn set(b: &mut [u8], (at, n): Field, v: usize) {
    if let Some(bytes) = at.checked_add(n).and_then(|end| b.get_mut(at..end)) {
        bytes.copy_from_slice(&(v as u64).to_le_bytes()[..n]);
    }
}

/// Where the headers of an archive are.
struct Places {
    /// The local header and the directory entry of every member.
    members: Vec<(usize, usize)>,
    end: usize,
}

/// Finds the headers of an undamaged archive, or None.
fn places(b: &[u8]) -> Option<Places> {
    let end = b.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let mut at = get(b, (end + 16, 4))?;
    let mut members = Vec::new();
    while b.get(at..at + 4)? == b"PK\x01\x02" {
        let local = get(b, (at + 42, 4))?;
        if b.get(local..local.checked_add(4)?)? != b"PK\x03\x04" {
            return None;
        }
        members.push((local, at));
        let [name, extra, comment] = [28, 30, 32].map(|f| get(b, (at + f, 2)));
        at += 46 + name? + extra? + comment?;
    }
    (!members.is_empty()).then_some(Places { members, end })
}

/// Adds an extra field to one header of member `i`, with every length and
/// offset right, so that the archive stays valid unless the field is one
/// that readers interpret.
fn grow(r: &mut Rng, b: &mut Vec<u8>, i: usize) -> Option<()> {
    let p = places(b)?;
    let (local, central) = p.members[i % p.members.len()];
    let in_local = r.below(2) == 0;
    let (header, fixed, lengths) = if in_local {
        (local, 30, 26)
    } else {
        (central, 46, 28)
    };
    let name = get(b, (header + lengths, 2))?;
    let extra = get(b, (header + lengths + 2, 2))?;
    // Zip64, a time stamp, the Office padding field, and an unknown one.
    let id: u16 = *r.pick(&[1, 0x5455, 0xa220, 0x7777]);
    let body = *r.pick(&[0, 4, 8, 16, 24, 28]);
    let mut field = id.to_le_bytes().to_vec();
    field.extend((body as u16).to_le_bytes());
    field.extend((0..body).map(|_| if r.below(4) == 0 { r.next() as u8 } else { 0 }));
    let at = header + fixed + name + extra;
    if at > b.len() {
        return None;
    }
    set(b, (header + lengths + 2, 2), extra + field.len());
    if in_local {
        for &(l, c) in p.members.iter().filter(|m| m.0 > local) {
            set(b, (c + 42, 4), l + field.len());
        }
        let directory = get(b, (p.end + 16, 4))?;
        set(b, (p.end + 16, 4), directory + field.len());
    } else {
        let size = get(b, (p.end + 12, 4))?;
        set(b, (p.end + 12, 4), size + field.len());
    }
    b.splice(at..at, field);
    Some(())
}

/// Damages one to three header fields of an archive. The content of its
/// members stays as it is.
pub fn damage(r: &mut Rng, mut b: Vec<u8>) -> Vec<u8> {
    if r.below(6) == 0 {
        let i = r.below(1 << 16);
        // None leaves the archive as it was.
        if grow(r, &mut b, i).is_none() || r.below(2) == 0 {
            return b;
        }
    }
    let Some(p) = places(&b) else { return b };
    for _ in 0..*r.pick(&[1, 1, 1, 2, 3]) {
        let (local, central) = *r.pick(&p.members);
        let (header, fields, name) = match r.below(20) {
            0 => (p.end, END, None),
            1..=11 => (local, LOCAL, Some((26, 30))),
            _ => (central, CENTRAL, Some((28, 46))),
        };
        if let Some((length, name)) = name.filter(|_| r.below(10) == 0) {
            // A byte of the name.
            let n = get(&b, (header + length, 2)).unwrap_or(0);
            let at = header + name + r.below(n);
            if let Some(c) = b.get_mut(at) {
                *c = *r.pick(&[b'/', b'\\', 0, b'X', 0xff, c.to_ascii_uppercase()]);
            }
            continue;
        }
        let (at, n) = *r.pick(fields);
        let field = (header + at, n);
        let old = get(&b, field).unwrap_or(0);
        let new = match r.below(6) {
            0 => old ^ (1 << r.below(8 * n)),
            1 => old.wrapping_add(1),
            2 => old.wrapping_sub(1),
            3 => old.wrapping_add(r.below(64)),
            4 => *r.pick(&[0, 1, 8, 9, 0x7fff, 0xffff, 0x7fff_ffff, 0xffff_ffff]),
            // The same field of another member.
            _ => {
                let (l, c) = *r.pick(&p.members);
                let other = if header == local { l } else { c };
                get(&b, (other + at, n)).unwrap_or(0)
            }
        };
        set(&mut b, field, new);
    }
    b
}

/// A member of a written package that does not open although the inputs hold
/// one of its name that does, and none that does not: a damaged one is copied
/// as it is, whatever an older output beside it holds. None when there is none.
pub fn lost(inputs: &BTreeMap<String, Vec<u8>>, written: &[u8]) -> Option<String> {
    let z = match Reader::new(Rc::new(written.to_vec())) {
        Ok(z) => z,
        Err(e) => return Some(format!("the package written is no archive: {e}")),
    };
    let packages: Vec<Reader> = inputs
        .values()
        .filter_map(|b| Reader::new(Rc::new(b.clone())).ok())
        .collect();
    let bad = z.file.iter().find(|f| {
        let mut before = packages
            .iter()
            .flat_map(|z| &z.file)
            .filter(|g| g.header.name == f.header.name)
            .peekable();
        f.read_all().is_err() && before.peek().is_some() && before.all(|g| g.read_all().is_ok())
    })?;
    Some(format!(
        "a member written does not open: {}",
        String::from_utf8_lossy(&bad.header.name)
    ))
}

#[cfg(test)]
mod headers_test {
    use super::*;
    use gostd::zip::{DEFLATE, FileHeader, Writer};
    use std::io::Write;

    /// An archive of three members.
    fn archive() -> Vec<u8> {
        let mut w = Writer::new(Vec::new());
        for name in ["a.xml", "b/c.xml", "d.bin"] {
            let h = FileHeader {
                name: name.into(),
                method: DEFLATE,
                ..Default::default()
            };
            w.create_header(h).unwrap();
            w.write_all(name.repeat(40).as_bytes()).unwrap();
        }
        w.close().unwrap();
        w.into_inner()
    }

    /// A member that was whole in every input is lost when it no longer
    /// opens; one that was damaged in an input is not.
    #[test]
    fn lost_members() {
        let whole = archive();
        let mut hurt = whole.clone();
        let (local, _) = places(&hurt).unwrap().members[0];
        hurt[local + 30 + "a.xml".len()] ^= 0xff;
        let of = |all: &[&Vec<u8>]| {
            let names = ["in", "out"].map(String::from);
            names
                .into_iter()
                .zip(all.iter().map(|b| (*b).clone()))
                .collect()
        };
        let what = Some("a member written does not open: a.xml".to_string());
        assert_eq!(lost(&of(&[&whole]), &hurt), what);
        assert_eq!(lost(&of(&[&hurt, &whole]), &hurt), None);
        assert_eq!(lost(&of(&[&whole]), &whole), None);
    }

    /// Every member still opens after an extra field was added.
    #[test]
    fn grown_archives_are_valid() {
        for n in 0..500 {
            let mut r = Rng::new(1, n);
            let mut b = archive();
            let before = b.len();
            grow(&mut r, &mut b, n as usize).unwrap();
            assert!(b.len() > before);
            assert_eq!(places(&b).unwrap().members.len(), 3, "case {n}");
        }
    }

    /// Damage changes headers only, and most of it changes something.
    #[test]
    fn damage_spares_the_content() {
        let whole = archive();
        let p = places(&whole).unwrap();
        let mut changed = 0;
        for n in 0..2000 {
            let b = damage(&mut Rng::new(2, n), whole.clone());
            changed += usize::from(b != whole);
            if b.len() != whole.len() {
                continue; // an extra field was added
            }
            for (i, &(local, _)) in p.members.iter().enumerate() {
                let body = local + 30 + ["a.xml", "b/c.xml", "d.bin"][i].len();
                let size = get(&whole, (p.members[i].1 + 20, 4)).unwrap();
                assert_eq!(b[body..body + size], whole[body..body + size], "case {n}");
            }
        }
        assert!(changed > 1600, "{changed} of 2000 changed");
        assert_eq!(Reader::new(Rc::new(whole)).unwrap().file.len(), 3);
    }
}
