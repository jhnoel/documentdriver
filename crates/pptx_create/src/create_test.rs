use crate::*;
use laws::TempDir;

/// options are those of a create of the file name in dir, with a fixed
/// clock and fixed ids.
fn options(dir: &TempDir, name: &str) -> Options {
    Options {
        out: dir.file(name),
        ids: Some(ids::fixed(1, gostd::time::Time::default())),
        ..Options::default()
    }
}

/// slides returns the number of the deck's slides.
fn slides(path: &str) -> usize {
    let (pkg, deck) = pptx_model::open(path).unwrap();
    let n = deck.list().unwrap().len();
    pkg.close().unwrap();
    n
}

#[test]
fn a_plan_makes_exactly_its_slides() {
    let dir = TempDir::new();
    let opt = options(&dir, "a.pptx");
    let plan = br#"{"ops":[
        {"op":"slide.add","layout":"slideLayout1","as":"a"},
        {"op":"slide.add","layout":"slideLayout7","as":"b"},
        {"op":"text.set","at":"$a/s2","html":"Title"},
        {"op":"slide.set_speaker_notes","at":"$b","html":"Notes"}]}"#;
    let res = run(Some(plan), &opt).unwrap().result;
    assert_eq!(res.base, "");
    assert_eq!(res.saved, opt.out);
    assert_eq!(res.new_base, pptx_apply::hash_file(&opt.out).unwrap());
    assert_eq!(res.aliases["b"], "slide2");
    // Each slide, the first with the title the plan wrote.
    let ids = [
        r#"{"id":"slide1","#,
        r#"{"id":"slide1/s2","#,
        r#"{"id":"slide2","#,
    ];
    assert_eq!(res.changed.len(), ids.len());
    for (entry, id) in res.changed.iter().zip(ids) {
        assert!(entry.as_str().starts_with(id), "{}", entry.as_str());
    }
    assert!(res.deleted.is_empty() && res.hazards.is_empty());
    assert_eq!(slides(&opt.out), 2);
}

#[test]
fn without_a_plan_there_is_one_title_slide() {
    let dir = TempDir::new();
    let opt = options(&dir, "a.pptx");
    let res = run(None, &opt).unwrap().result;
    assert_eq!(res.saved, opt.out);
    assert_eq!(slides(&opt.out), 1);
}

/// A plan that adds no slide writes the template, unchanged if the plan
/// changes nothing.
#[test]
fn a_plan_may_leave_the_deck_without_slides() {
    let dir = TempDir::new();
    let opt = options(&dir, "a.pptx");
    let res = run(Some(br#"{"ops":[{"op":"slide.add","layout":"slideLayout1","as":"a"},{"op":"slide.add","layout":"slideLayout1"},{"op":"slide.delete","at":"$a"}]}"#), &opt).unwrap().result;
    assert!(res.deleted.is_empty());
    assert_eq!(slides(&opt.out), 1);
    run(
        Some(br#"{"ops":[{"op":"document.set_properties","title":"T"}]}"#),
        &opt,
    )
    .unwrap();
    assert_eq!(slides(&opt.out), 0);
}

#[test]
fn equal_inputs_give_equal_bytes() {
    let dir = TempDir::new();
    let plan = br#"{"ops":[{"op":"slide.add","layout":"slideLayout4"}]}"#;
    let bytes = |name: &str| {
        let opt = options(&dir, name);
        run(Some(plan), &opt).unwrap();
        std::fs::read(&opt.out).unwrap()
    };
    assert!(bytes("a.pptx") == bytes("b.pptx"));
}

#[test]
fn a_dry_run_and_a_refused_plan_write_nothing() {
    let dir = TempDir::new();
    let mut opt = options(&dir, "a.pptx");
    opt.dry_run = true;
    let plan = br#"{"ops":[{"op":"slide.add","layout":"slideLayout2"}]}"#;
    let res = run(Some(plan), &opt).unwrap().result;
    assert!(res.dry_run && res.saved.is_empty() && res.new_base.is_empty());
    assert_eq!(res.changed.len(), 1);
    opt.dry_run = false;
    for (plan, want) in [
        (
            r#"{"base":"sha256:00","ops":[{"op":"slide.add","layout":"slideLayout2"}]}"#,
            "invalid_plan base",
        ),
        (
            r#"{"ops":[{"op":"slide.add","layout":"slideLayout10"}]}"#,
            "not_found ops[0].layout",
        ),
        (r#"{"ops":[{"op":"slide.make"}]}"#, "ops[0].op"),
    ] {
        let err = run(Some(plan.as_bytes()), &opt).unwrap_err().to_string();
        assert!(err.contains(want), "{plan}: {err}");
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    let err = run(None, &Options::default()).unwrap_err().to_string();
    assert!(err.contains("output path"), "{err}");
}

/// The new file has the mode an ordinary new file has, not that of the
/// temporary one.
#[cfg(unix)]
#[test]
fn the_deck_is_readable_by_others() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new();
    let opt = options(&dir, "a.pptx");
    run(None, &opt).unwrap();
    let mode = std::fs::metadata(&opt.out).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o644);
}

#[test]
fn a_deleted_slides_name_is_not_used_again() {
    let plan = br#"{"ops":[
{"op":"slide.add","layout":"slideLayout2","as":"a"},
{"op":"slide.add","layout":"slideLayout2","as":"b"},
{"op":"slide.delete","at":"$b"},
{"op":"slide.add","layout":"slideLayout2","as":"c"},
{"op":"slide.duplicate","at":"$a","as":"d"},
{"op":"slide.add","layout":"slideLayout7","as":"e"}]}"#;
    let opt = Options {
        out: "never-written.pptx".into(),
        dry_run: true,
        ..Options::default()
    };
    let res = run(Some(plan), &opt).unwrap();
    let names: Vec<&str> = ["a", "c", "d", "e"]
        .iter()
        .map(|a| &*res.result.aliases[*a])
        .collect();
    assert_eq!(names, ["slide1", "slide3", "slide4", "slide5"]);
}

/// The template and the save take one time: a new deck was modified when it
/// was created, however long the run takes.
#[test]
fn one_time_in_a_run() {
    let dir = TempDir::new();
    let clock = gostd::time::date(2026, 1, 2, 3, 4, 5, 0);
    let opt = Options {
        ids: Some(ids::advancing(clock)),
        ..options(&dir, "a.pptx")
    };
    run(None, &opt).unwrap();
    let (pkg, _) = pptx_model::open(&opt.out).unwrap();
    let core = pkg.part("/docProps/core.xml").unwrap().bytes().unwrap();
    let core = String::from_utf8_lossy(&core).into_owned();
    assert_eq!(core.matches(">2026-01-02T03:04:05Z<").count(), 2, "{core}");
    pkg.close().unwrap();
}
