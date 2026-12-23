//! The drawings of testdata/vsdx, built as packages in memory.
use opc::{Limits, Package, ZipMember};
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

/// collect adds the files under dir to members at their paths below it.
fn collect(dir: &Path, prefix: &str, members: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{prefix}{name}/"), members);
        } else if name != "PROVENANCE.md" && name != "README.md" {
            members.insert(
                format!("{prefix}{name}"),
                std::fs::read_to_string(entry.path()).unwrap(),
            );
        }
    }
}

/// package builds the fixture called name: the common members, then its
/// own, then in each named member the first occurrence of a text
/// replaced (the whole of a member that is not there yet).
pub(crate) fn package(name: &str, edits: &[(&str, &str, &str)]) -> Rc<Package> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/vsdx");
    let mut members = BTreeMap::new();
    if name != "create/blank" {
        collect(&base.join("common"), "", &mut members);
        for (from, to) in [
            ("document.xml", "visio/document.xml"),
            ("app.xml", "docProps/app.xml"),
        ] {
            let body = members.remove(from).unwrap();
            members.insert(to.to_string(), body);
        }
    }
    collect(&base.join(name), "", &mut members);
    for (member, old, new) in edits {
        let body = members.entry(member.to_string()).or_default();
        assert!(body.contains(old), "{member} does not hold {old}");
        *body = body.replacen(old, new, 1);
    }
    let types = "[Content_Types].xml";
    let first = members.remove_entry(types).unwrap();
    let ordered: Vec<ZipMember> = [first]
        .into_iter()
        .chain(members)
        .map(|(name, body)| ZipMember { name, body })
        .collect();
    opc::open_bytes(&opc::build_zip(&ordered).unwrap(), Limits::default()).unwrap()
}
