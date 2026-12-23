use crate::util_test::*;
use crate::*;
use gostd::zip::{DEFLATE, STORE};
use ooxml_splice::Patch;
use std::cell::Cell;
use std::fmt::Write;
use std::fs;
use std::rc::Rc;

const SHEET: &str = "/xl/worksheets/sheet1.xml";

/// A worksheet of rows rows by 10 cells, large enough that deflate writes
/// several blocks.
fn big_sheet(rows: usize) -> String {
    let mut b = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    b += r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#;
    for r in 1..=rows {
        write!(b, r#"<row r="{r}">"#).unwrap();
        for c in 0..10 {
            write!(
                b,
                r#"<c r="{}{r}"><v>{}</v></c>"#,
                char::from(b'A' + c),
                r * usize::from(c)
            )
            .unwrap();
        }
        b += "</row>";
    }
    b + "</sheetData></worksheet>"
}

/// A minimal package holding sheet, stored with method.
fn workbook(sheet: &str, method: u16) -> String {
    const TYPES: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let zip = plain_zip(&[
        ("[Content_Types].xml", TYPES, DEFLATE),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes(), method),
        ("xl/other.xml", b"<other/>", DEFLATE),
    ]);
    temp_file("book.xlsx", &zip)
}

fn replace(p: &Rc<Patch>, start: usize, end: usize, with: &str) {
    p.replace(start as i64, end as i64, with.to_string())
        .unwrap();
}

/// Values replaced, a row deleted, a row inserted.
fn cell_edits(orig: &'static str) -> Rc<Patch> {
    let p = ooxml_splice::new(orig);
    for r in [1, 7, 500, 2999] {
        let cell = format!(r#"<c r="B{r}"><v>{r}</v></c>"#);
        let i = orig.find(&cell).unwrap();
        replace(
            &p,
            i,
            i + cell.len(),
            &format!(r#"<c r="B{r}" t="inlineStr"><is><t>new {r}</t></is></c>"#),
        );
    }
    let s = orig.find(r#"<row r="1000">"#).unwrap();
    let e = orig.find(r#"<row r="1001">"#).unwrap();
    replace(&p, s, e, "");
    // e is the deleted row's end: an insertion may touch it.
    replace(&p, e, e, r#"<row r="1000" spans="1:1"/>"#);
    p
}

fn sheet(p: &Package) -> (Rc<Part>, &'static str) {
    let pt = p.part(SHEET).unwrap();
    let orig = pt.original_string().unwrap().unwrap();
    (pt, orig)
}

/// SetPatch writes the same bytes as SetBytes of the patched content,
/// deflated or stored, through SaveAs and Seal.
#[test]
fn matches_set_bytes() {
    for method in [DEFLATE, STORE] {
        let path = workbook(&big_sheet(3000), method);
        let dir = temp_dir();
        let pa = must_open(&path);
        let (pt, orig) = sheet(&pa);
        let patch = cell_edits(orig);
        pt.set_patch(&patch).unwrap();
        assert!(Rc::ptr_eq(&pt.patch().unwrap(), &patch));
        assert!(pt.modified().unwrap());
        assert_eq!(pa.changed_parts().unwrap(), [SHEET]);
        let want = patch.string().into_bytes();
        assert!(pt.bytes().unwrap() == want);
        let sa = pa.seal().unwrap();
        let a = format!("{dir}/a.xlsx");
        pa.save_as(&a).unwrap();

        let pb = must_open(&path);
        pb.part(SHEET).unwrap().set_bytes(&want);
        let sb = pb.seal().unwrap();
        let b = format!("{dir}/b.xlsx");
        pb.save_as(&b).unwrap();

        let saved = fs::read(&a).unwrap();
        assert!(
            saved == fs::read(&b).unwrap(),
            "SetPatch and SetBytes saves differ"
        );
        assert!(
            sa.bytes() == sb.bytes() && sa.bytes() == saved,
            "sealed bytes differ from the save"
        );
        assert!(must_open(&a).part(SHEET).unwrap().bytes().unwrap() == want);
    }
}

/// A patch that changes nothing (empty, identity, or edits that cancel
/// out) leaves the package unmodified, and a save writes nothing.
#[test]
fn no_op() {
    let path = workbook(&big_sheet(20), DEFLATE);
    age_file(&path);
    let s = snap(&path);
    for name in ["empty", "identity", "cancelling"] {
        let p = must_open(&path);
        let (pt, orig) = sheet(&p);
        let patch = ooxml_splice::new(orig);
        let row = r#"<row r="3">"#;
        let i = orig.find(row).unwrap();
        if name == "identity" {
            replace(&patch, i, i + row.len(), row);
        } else if name == "cancelling" {
            let cell = r#"<c r="A3"><v>0</v></c>"#;
            let j = i + row.len();
            replace(&patch, j, j, cell);
            replace(&patch, j, j + cell.len(), "");
            assert!(!patch.empty(), "cancelling edits left the patch empty");
        }
        pt.set_patch(&patch).unwrap();
        assert!(!p.modified().unwrap(), "{name}");
        p.save().unwrap();
        assert_untouched(&path, &s);
    }
}

#[test]
fn refusals() {
    let path = workbook(&big_sheet(5), DEFLATE);
    let p = must_open(&path);
    let (pt, orig) = sheet(&p);
    let over = |s: String| ooxml_splice::new(s);
    assert!(
        pt.set_patch(&over(format!("{orig} "))).is_err(),
        "a patch over other bytes accepted"
    );
    let added = p.add_part("/xl/new.xml", b"<n/>", "").unwrap();
    assert!(
        added.set_patch(&ooxml_splice::new("<n/>")).is_err(),
        "a patch on an added part accepted"
    );
    let other = p.part("/xl/other.xml").unwrap();
    other.set_bytes(b"<other a='1'/>");
    assert!(
        other.set_patch(&ooxml_splice::new("<other/>")).is_err(),
        "a patch on a replaced part accepted"
    );

    // An unmodified tree is dropped; a modified one refuses.
    pt.tree().unwrap();
    pt.set_patch(&ooxml_splice::new(orig)).unwrap();
    assert!(pt.tree().err().unwrap().is(&err_spliced()));
    pt.set_bytes(orig.as_bytes());
    assert!(pt.patch().is_none(), "SetBytes kept the patch");
    let q = must_open(&path);
    let (qt, orig) = sheet(&q);
    qt.tree()
        .unwrap()
        .root()
        .unwrap()
        .set_attr("a", "1")
        .unwrap();
    assert!(
        qt.set_patch(&ooxml_splice::new(orig)).is_err(),
        "a patch over a modified tree accepted"
    );
}

/// A patch whose result would not be well formed fails the save, which
/// writes nothing.
#[test]
fn malformed_writes_nothing() {
    let path = workbook(&big_sheet(5), DEFLATE);
    age_file(&path);
    let s = snap(&path);
    let p = must_open(&path);
    let (pt, orig) = sheet(&p);
    let patch = ooxml_splice::new(orig);
    let i = orig.find(r#"<row r="2">"#).unwrap();
    replace(&patch, i, i, "<row>");
    pt.set_patch(&patch).unwrap();
    let err = p.save().unwrap_err();
    assert!(err.is(&ooxml_splice::err_replacement()), "{err}");
    assert!(p.seal().is_err());
    assert_untouched(&path, &s);
}

/// The streamed write is atomic: a fault at any stage, or at any write,
/// leaves the original and the target untouched and no temporary file.
#[test]
fn faults() {
    let path = workbook(&big_sheet(3000), DEFLATE);
    age_file(&path);
    let s = snap(&path);
    let edit = || {
        let p = must_open(&path);
        let (pt, orig) = sheet(&p);
        pt.set_patch(&cell_edits(orig)).unwrap();
        p
    };
    // Fails the n-th time stage is reached (every time for 0), and counts.
    let hook = |stage: &'static str, n: usize| {
        let count = Rc::new(Cell::new(0));
        let k = count.clone();
        let f = set_fault_hook_for(
            &path,
            Rc::new(move |st, _| {
                if st != stage {
                    return Ok(());
                }
                k.set(k.get() + 1);
                if n == 0 || k.get() == n {
                    Err(gostd::errors::new("injected"))
                } else {
                    Ok(())
                }
            }),
        );
        (Fault(f), count)
    };
    let (f, writes) = hook(STAGE_WRITE, usize::MAX);
    edit().save_as(&(temp_dir() + "/count.xlsx")).unwrap();
    drop(f);
    let writes = writes.get();
    assert!(writes >= 2, "only {writes} writes");
    let stages = [
        STAGE_CREATE,
        STAGE_CHMOD,
        STAGE_SYNC,
        STAGE_CLOSE,
        STAGE_RENAME,
    ];
    for (stage, n) in stages
        .map(|st| (st, 0))
        .into_iter()
        .chain((1..=writes).map(|n| (STAGE_WRITE, n)))
    {
        for in_place in [true, false] {
            let dir = temp_dir();
            let _f = hook(stage, n).0;
            let p = edit();
            let saved = if in_place {
                p.save_and_close()
            } else {
                p.save_as(&format!("{dir}/out.xlsx"))
            };
            assert!(
                saved.is_err(),
                "{stage} #{n}, in place {in_place}: save succeeded"
            );
            assert_untouched(&path, &s);
            assert!(dir_entries(&dir).is_empty(), "{stage} #{n}");
        }
    }
}

/// Forget drops an unmodified part's bytes; a re-read gives them back,
/// and a save after it writes nothing. A part a save or reader needs is
/// kept.
#[test]
fn forget() {
    let path = workbook(&big_sheet(50), DEFLATE);
    age_file(&path);
    let s = snap(&path);
    let p = must_open(&path);
    let (pt, orig) = sheet(&p);
    assert!(pt.forget(), "unmodified part not forgotten");
    assert!(pt.m.orig.borrow().is_none(), "bytes still cached");
    assert_eq!(pt.original_string().unwrap(), Some(orig));
    assert!(pt.forget(), "not forgotten again after a re-read");
    assert!(pt.bytes().unwrap() == orig.as_bytes());
    p.save().unwrap();
    assert_untouched(&path, &s);

    let q = must_open(&path);
    let qt = q.part(SHEET).unwrap();
    qt.tree().unwrap();
    assert!(!qt.forget(), "a part with a tree forgotten");
    let r = must_open(&path);
    let (rt, orig) = sheet(&r);
    let patch = ooxml_splice::new(orig);
    let i = orig.find(r#"<row r="2">"#).unwrap();
    replace(&patch, i, i, r#"<row r="1" spans="1:1"/>"#);
    rt.set_patch(&patch).unwrap();
    assert!(!rt.forget(), "a patched part forgotten");
    let other = r.part("/xl/other.xml").unwrap();
    other.set_bytes(b"<other b='2'/>");
    assert!(!other.forget(), "a replaced part forgotten");
    assert!(
        !r.add_part("/xl/added.xml", b"<a/>", "").unwrap().forget(),
        "an added part forgotten"
    );
}
