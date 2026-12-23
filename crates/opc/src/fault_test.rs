use crate::testdeck_test::minimal;
use crate::util_test::*;
use crate::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::rc::Rc;

const STAGES: [&str; 6] = [
    STAGE_CREATE,
    STAGE_WRITE,
    STAGE_CHMOD,
    STAGE_SYNC,
    STAGE_CLOSE,
    STAGE_RENAME,
];

#[test]
fn fault_at_each_stage() {
    for stage in STAGES {
        for closing in [false, true] {
            let path = minimal();
            age_file(&path);
            let s = snap(&path);
            let p = must_open(&path);
            set_off(&p, SLIDE1, "42");
            let _f = fail_at(stage);
            let err = if closing {
                p.save_and_close()
            } else {
                p.save()
            }
            .unwrap_err();
            assert_eq!(
                explained::<WriteError>(&err),
                format!("cannot write {path}: {}", reason_of(&err))
            );
            assert!(
                err.to_string().contains(&format!("injected at {stage}")),
                "{err}"
            );
            assert_untouched(&path, &s);
        }
    }
}

fn reason_of(err: &gostd::Error) -> String {
    err.with_as(|e: &WriteError| e.err.to_string()).unwrap()
}

/// A sealed commit fails at each stage before the rename with the file
/// untouched, and otherwise writes exactly the sealed bytes, which are
/// what Save writes.
#[test]
fn sealed_commit() {
    for stage in STAGES {
        let path = minimal();
        age_file(&path);
        let s = snap(&path);
        let p = must_open(&path);
        set_off(&p, SLIDE1, "42");
        let sealed = p.seal().unwrap();
        let _f = fail_at(stage);
        p.commit_sealed(&sealed, "").unwrap_err();
        assert_untouched(&path, &s);
    }
    let path = minimal();
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42");
    let mut want = Vec::new();
    p.write_zip(&mut want).unwrap();
    let sealed = p.seal().unwrap();
    assert!(sealed.changed() && sealed.bytes() == want);
    p.commit_sealed(&sealed, "").unwrap();
    assert!(
        fs::read(&path).unwrap() == want,
        "the commit did not write the sealed bytes"
    );
    // Unchanged: in place writes nothing.
    let path = minimal();
    age_file(&path);
    let s = snap(&path);
    let p = must_open(&path);
    let sealed = p.seal().unwrap();
    assert!(!sealed.changed() && sealed.bytes() == s.data);
    p.commit_sealed(&sealed, "").unwrap();
    assert_untouched(&path, &s);
}

#[test]
fn fault_after_rename_is_not_a_failure() {
    let path = minimal();
    let s = snap(&path);
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42");
    let _f = fail_at(STAGE_DIR_SYNC);
    p.save_and_close().unwrap();
    assert!(fs::read(&path).unwrap() != s.data, "not saved");
}

#[test]
fn reopen_failure_is_distinct() {
    let path = minimal();
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42");
    // Truncate the file after the rename so that reopening fails.
    let _f = Fault(set_fault_hook(Rc::new(|stage, file| {
        if stage == STAGE_DIR_SYNC {
            fs::write(file, "not a zip")?;
        }
        Ok(())
    })));
    let err = p.save().unwrap_err();
    assert!(err.is(&err_reopen()), "{err}");
}

#[test]
fn changed_parts() {
    let p = must_open(&minimal());
    assert!(p.changed_parts().unwrap().is_empty());
    set_off(&p, SLIDE1, "42");
    p.add_part("/ppt/media/x.bin", &[1], "").unwrap();
    assert_eq!(p.changed_parts().unwrap(), [SLIDE1, "/ppt/media/x.bin"]);
}

/// A hook scoped to one target fails that target's saves only, and sees
/// none of the stages of saves to other files.
#[test]
fn scoped_hook_sees_its_target() {
    let failing = minimal();
    age_file(&failing);
    let before = snap(&failing);
    let seen: Rc<RefCell<HashMap<String, i32>>> = Rc::default();
    let seen2 = seen.clone();
    // Named by another spelling of the path: hooks go by the cleaned one.
    let target = failing.replacen('/', "/./", 1);
    let f = Fault(set_fault_hook_for(
        &target,
        Rc::new(move |st, _| {
            *seen2.borrow_mut().entry(st.to_string()).or_default() += 1;
            if st == STAGE_RENAME {
                Err(gostd::errorf!("injected at {st}"))
            } else {
                Ok(())
            }
        }),
    ));
    for _ in 0..8 {
        let p = must_open(&minimal());
        set_off(&p, SLIDE1, "43");
        p.save_and_close().unwrap();
    }
    assert!(seen.borrow().is_empty());
    let p = must_open(&failing);
    set_off(&p, SLIDE1, "42");
    p.save().unwrap_err();
    assert_untouched(&failing, &before);
    assert_eq!(
        (seen.borrow()[STAGE_CREATE], seen.borrow()[STAGE_RENAME]),
        (1, 1)
    );
    drop(f);
    p.save().unwrap();
}

/// A scoped hook also sees a save of the document's package to another
/// file, as a hook for every save does.
#[test]
fn scoped_hook_sees_snapshots() {
    let src = minimal();
    let _f = Fault(set_fault_hook_for(&src, fail_hook(STAGE_CREATE)));
    let p = must_open(&src);
    set_off(&p, SLIDE1, "42");
    p.save_as(&(temp_dir() + "/snapshot.pptx")).unwrap_err();
    let other = must_open(&minimal());
    set_off(&other, SLIDE1, "42");
    other.save_as(&(temp_dir() + "/other.pptx")).unwrap();
}

/// A save that cannot write its target is a WriteError for the target:
/// the file system's cause is still in its chain, and its explanation
/// names the target and the reason, never the temporary file.
#[test]
fn write_error_explain() {
    let missing = temp_dir() + "/missing/out.bin";
    let err = write_file(&missing, b"x", 0o600).unwrap_err();
    let kind = err.with_as(|e: &gostd::errors::PathError| e.err.kind());
    assert_eq!(kind, Some(io::ErrorKind::NotFound), "{err}");
    assert_eq!(
        explained::<WriteError>(&err),
        format!("cannot write {missing}: no such file or directory")
    );

    let dir = temp_dir();
    let dst = format!("{dir}/out.bin");
    let boom = gostd::errors::new("injected");
    let hook = boom.clone();
    let f = Fault(set_fault_hook_for(
        &dst,
        Rc::new(move |stage, _| {
            if stage == STAGE_RENAME {
                Err(hook.clone())
            } else {
                Ok(())
            }
        }),
    ));
    let err = write_file(&dst, b"x", 0o600).unwrap_err();
    drop(f);
    assert!(err.is(&boom));
    assert_eq!(
        explained::<WriteError>(&err),
        format!("cannot write {dst}: injected")
    );
    assert!(dir_entries(&dir).is_empty(), "a failed write left files");

    // A failed write keeps the hook's own error in the chain too.
    let hook = boom.clone();
    let f = Fault(set_fault_hook_for(
        &dst,
        Rc::new(move |stage, _| {
            if stage == STAGE_WRITE {
                Err(hook.clone())
            } else {
                Ok(())
            }
        }),
    ));
    assert!(write_file(&dst, b"x", 0o600).unwrap_err().is(&boom));
    drop(f);

    write_file(&dst, b"whole", 0o600).unwrap();
    assert_eq!(fs::read(&dst).unwrap(), b"whole");

    // The target is a directory.
    let sub = format!("{dir}/sub");
    fs::create_dir(&sub).unwrap();
    let err = write_file(&sub, b"x", 0o600).unwrap_err();
    assert_eq!(
        explained::<WriteError>(&err),
        format!("cannot write {sub}: file exists")
    );
    assert_eq!(dir_entries(&dir).len(), 2);
}

/// The saved file has the permissions of the one it replaces.
#[cfg(unix)]
#[test]
fn save_keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let path = minimal();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    let p = must_open(&path);
    set_off(&p, SLIDE1, "42");
    p.save().unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

/// A file write_file replaces takes away the permissions it did not have.
#[cfg(unix)]
#[test]
fn write_file_keeps_private() {
    use std::os::unix::fs::PermissionsExt;
    let path = minimal();
    let mode = |path: &str| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    for (old, want) in [(0o600, 0o600), (0o666, 0o644), (0o640, 0o640)] {
        fs::set_permissions(&path, fs::Permissions::from_mode(old)).unwrap();
        write_file(&path, b"x", 0o644).unwrap();
        assert_eq!(mode(&path), want, "over a file with mode {old:o}");
    }
    fs::remove_file(&path).unwrap();
    write_file(&path, b"x", 0o644).unwrap();
    assert_eq!(mode(&path), 0o644);
}

/// large_stored is a package with a part and a stored member of 1 MiB, in a
/// directory of its own.
fn large_stored() -> String {
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#;
    let large = vec![7; 1 << 20];
    let zip = plain_zip(&[
        ("[Content_Types].xml", types.as_bytes(), 0),
        ("a.xml", b"<a/>", 0),
        ("media/large.bin", &large, 0),
    ]);
    let path = testdeck::temp_file("large.zip", &zip);
    age_file(&path);
    path
}

/// must_open_changed opens the package at path and changes its part /a.xml.
fn must_open_changed(path: &str) -> Rc<Package> {
    let p = must_open(path);
    let part = p.part("/a.xml").unwrap();
    part.original().unwrap(); // read before the file changes
    part.set_bytes(b"<b/>");
    p
}

/// What another program does to the file at path, and the bytes it leaves.
type Change = fn(&str, &mut Vec<u8>);

/// A file that another program changes while it is being saved, at any
/// stage before the rename, is left as that program wrote it.
#[test]
fn save_keeps_file_changed_meanwhile() {
    let changes: [Change; 3] = [
        |path, b| {
            b.truncate(b.len() / 2);
            let f = fs::File::options().write(true).open(path).unwrap();
            f.set_len(b.len() as u64).unwrap();
        },
        |path, b| {
            let middle = b.len() / 2;
            b[middle] = 8;
            fs::write(path, b).unwrap();
        },
        |path, b| {
            fs::write(format!("{path}.new"), b).unwrap();
            fs::rename(format!("{path}.new"), path).unwrap();
        },
    ];
    let saves: [fn(&Package) -> gostd::Result<()>; 3] = [
        |p| p.save(),
        |p| p.save_and_close(),
        |p| p.commit_sealed(&p.seal()?, ""),
    ];
    for stage in STAGES {
        for (how, change) in changes.into_iter().enumerate() {
            for (n, save) in saves.into_iter().enumerate() {
                let path = large_stored();
                let p = must_open_changed(&path);
                let left = Rc::new(RefCell::new(None));
                let (at, out) = (path.clone(), left.clone());
                let _f = Fault(set_fault_hook(Rc::new(move |st, _| {
                    if st == stage && out.borrow().is_none() {
                        let mut b = fs::read(&at).unwrap();
                        change(&at, &mut b);
                        out.replace(Some(b));
                    }
                    Ok(())
                })));
                let err = save(&p).unwrap_err();
                assert!(err.is(&err_changed_on_disk()), "{stage}/{how}/{n}: {err}");
                assert!(
                    Some(fs::read(&path).unwrap()) == *left.borrow(),
                    "{stage}/{how}/{n}: the other program's file is gone"
                );
                assert_eq!(dir_entries(gostd::path::split(&path).0), ["large.zip"]);
            }
        }
    }
}

/// A save to another file, or into memory, fails when the source was
/// shortened, and writes nothing.
#[test]
fn shortened_source_is_not_copied() {
    for open in [must_open, must_open_changed] {
        for len in [500_000, 20] {
            let path = large_stored();
            let p = open(&path);
            let f = fs::File::options().write(true).open(&path).unwrap();
            f.set_len(len).unwrap();
            let dir = testdeck::temp_dir();
            let err = p.save_as(&format!("{dir}/out.zip")).unwrap_err();
            assert!(err.is(&err_changed_on_disk()), "{len}: {err}");
            assert!(dir_entries(&dir).is_empty());
            let err = p.seal().map(drop).unwrap_err();
            assert!(err.is(&err_changed_on_disk()), "{len}: {err}");
        }
    }
}
