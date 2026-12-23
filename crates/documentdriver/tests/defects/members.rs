//! Zip members that are damaged, in the save path of every format.
use crate::files::*;

/// A member the plan does not touch is copied through as it was when only
/// its checksum is wrong. When its local header is broken too, so that it
/// cannot be copied, apply and its dry run are invalid_document naming it,
/// and write nothing.
#[test]
fn damaged_member_save() {
    for f in &FORMATS {
        let (src, plan, member) = (f.titled(), f.set_title("U"), f.untouched);
        for how in [Damage::Checksum, Damage::Header] {
            let (what, file, out) = (
                format!("{}: {how:?}", f.name),
                damaged(&src, member, how),
                f.out(),
            );
            for args in [
                &[f.name, "apply", &file, &plan, "--dry-run"][..],
                &[f.name, "apply", &file, &plan, "-o", &out],
            ] {
                if how == Damage::Checksum {
                    ok(&what, args);
                    continue;
                }
                let e = fails(&what, args);
                assert!(
                    e.code == "invalid_document" && e.message.contains(member),
                    "{what}: {e:?}"
                );
            }
            let wrote = std::fs::read(&out).ok();
            let Some(wrote) = wrote.filter(|_| how == Damage::Checksum) else {
                assert!(
                    how == Damage::Header && !std::path::Path::new(&out).exists(),
                    "{what}: the output"
                );
                continue;
            };
            let raw = raw_entry(&file, member);
            assert!(
                wrote.windows(raw.len()).any(|w| w == raw),
                "{what}: the output does not keep the damaged entry"
            );
        }
    }
}

/// A member whose data is cut off is refused at the save, whether none or
/// some of it is left: apply, its dry run and an apply in place are
/// invalid_document naming it, write nothing and leave the input as it was.
#[test]
fn a_member_whose_data_is_cut_off_is_refused_at_the_save() {
    for f in &FORMATS {
        let (src, plan, member) = (f.titled(), f.set_title("U"), f.untouched);
        for left in [0, 1, 10] {
            let how = Damage::Cut(left);
            let (what, file, out) = (
                format!("{}: {how:?}", f.name),
                damaged(&src, member, how),
                f.out(),
            );
            let before = std::fs::read(&file).unwrap();
            for args in [
                &[f.name, "apply", &file, &plan, "--dry-run"][..],
                &[f.name, "apply", &file, &plan, "-o", &out],
                &[f.name, "apply", &file, &plan],
            ] {
                let e = fails(&what, args);
                assert!(
                    e.code == "invalid_document" && e.message.contains(member),
                    "{what}: {args:?}: {e:?}"
                );
            }
            assert!(!std::path::Path::new(&out).exists(), "{what}: the output");
            assert!(std::fs::read(&file).unwrap() == before, "{what}: the input");
        }
    }
}

/// A member with data whose name ends in a slash is no part. Whatever a plan
/// makes of the document without it, a save keeps it, and a refusal leaves
/// no output.
#[test]
fn a_member_with_the_name_of_a_directory_is_kept() {
    for f in &FORMATS {
        let (src, plan, out) = (f.titled(), f.set_title("U"), f.out());
        let member = f.untouched;
        let renamed = format!("{}/", &member[..member.len() - 1]);
        let mut b = std::fs::read(&src).unwrap();
        let places: Vec<usize> = (0..b.len() - member.len())
            .filter(|&i| b[i..].starts_with(member.as_bytes()))
            .collect();
        assert_eq!(places.len(), 2, "{}: the headers of {member}", f.name);
        for i in places {
            b[i..i + member.len()].copy_from_slice(renamed.as_bytes());
        }
        std::fs::write(&src, b).unwrap();
        ok(f.name, &[f.name, "apply", &src, &plan, "-o", &out]);
        assert_eq!(raw_entry(&out, &renamed), raw_entry(&src, &renamed));
    }
}

/// raw_entry is the compressed bytes of the member of the zip at path.
fn raw_entry(path: &str, member: &str) -> Vec<u8> {
    let zip = gostd::zip::Reader::new(std::rc::Rc::new(std::fs::read(path).unwrap())).unwrap();
    let f = zip
        .file
        .iter()
        .find(|f| f.header.name_str() == member)
        .unwrap();
    f.open_raw().unwrap().to_vec()
}
