use crate::*;
use gostd::Result;
use gostd::time::Time;
use std::collections::BTreeMap;
use std::rc::Rc;

/// stamp_modified sets the core property modified to now, in UTC to the
/// second, through w, the format's core workspace (docs/contract.md, 5.7).
/// A format calls it once the operations have run and only for a plan that
/// changed the document: a plan that changes nothing writes nothing. A
/// package without core properties gets none. Core properties, or a
/// modified, that cannot be read are left as they are: read says why.
pub fn stamp_modified(
    pkg: &Rc<opc::Package>,
    w: &Rc<ooxml_edit::Workspace>,
    now: Time,
) -> Result<()> {
    let Some(f) = FIELDS.iter().find(|f| f.key == "modified") else {
        gostd::bail!("coreprops: no field modified");
    };
    let Ok(name) = locate(pkg) else {
        return Ok(());
    };
    if name.is_empty() {
        return Ok(());
    }
    let root = part_tree(pkg, &name).and_then(|doc| root_of(doc, &name));
    let Ok((root, old)) = root.and_then(|root| Ok((root, find(root, f, &name)?))) else {
        return Ok(());
    };
    let now = now.utc().format(gostd::time::RFC3339);
    if let Some(old) = old {
        if old.text() != now.as_str() {
            w.part(&name)?.set_text(old, &now)?;
        }
        return Ok(());
    }
    // The value of xsi:type is a name with a prefix, so the element binds
    // both prefixes itself where the root binds them to something else.
    let mut own = String::new();
    for (prefix, space) in [(f.prefix, f.space), ("xsi", NSXSI)] {
        if root.lookup_prefix(prefix) != Some(space) {
            own.push_str(&format!(" xmlns:{prefix}=\"{space}\""));
        }
    }
    let frag = format!(
        "<{0}:{1}{own} xsi:type=\"{0}:W3CDTF\">{now}</{0}:{1}>",
        f.prefix, f.local
    );
    let nodes = w.parse(root, frag.as_bytes(), &BTreeMap::new())?;
    let [node] = nodes[..] else {
        gostd::bail!("coreprops: modified did not parse as one element");
    };
    w.insert(&name, ooxml_edit::into(root), node, &[])?;
    Ok(())
}
