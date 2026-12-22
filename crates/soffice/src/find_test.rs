use crate::*;

/// The Go test sets PATH; a test here cannot, so the tool found on PATH is
/// one every system has.
#[test]
fn test_find() {
    let dir = gostd::os::mkdir_temp("find-").unwrap();
    let extra = gostd::path::join(&[dir.path(), "extra"]);
    std::fs::write(&extra, "test").unwrap();
    assert_eq!(find("override", "sh", &[]), "override");
    #[cfg(unix)]
    {
        let sh = find("", "sh", &[&extra]);
        assert!(sh.ends_with("/sh") && sh != extra, "{sh}");
    }
    assert_eq!(find("", "missing-tool", &[dir.path(), &extra]), extra);
    assert_eq!(find("", "missing-tool", &[]), "");
}
