//! Checks the files this crate embeds against the ones they are copied
//! from.
#![forbid(unsafe_code)]

use std::path::Path;

/// Every file under fragments equals the file of the same name under internal/pptx/ops/fragments, for as
/// long as that directory exists.
#[test]
fn copies_equal_their_source() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join("../../internal/pptx/ops/fragments");
    if !source.exists() {
        return;
    }
    let mut n = 0;
    for entry in std::fs::read_dir(root.join("fragments")).expect("the copies") {
        let name = entry.expect("an entry").file_name();
        let copy = std::fs::read(root.join("fragments").join(&name)).expect("the copy");
        let from =
            std::fs::read(source.join(&name)).unwrap_or_else(|e| panic!("{}: {e}", name.display()));
        assert!(copy == from, "{} differs from its source", name.display());
        n += 1;
    }
    assert!(n > 0, "no copies");
}
