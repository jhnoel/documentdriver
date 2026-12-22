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
