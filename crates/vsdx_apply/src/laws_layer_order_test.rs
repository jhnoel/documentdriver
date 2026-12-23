//! The laws of renumbering and deleting layers, checked outside the
//! harness: such a write changes two parts, the page's Layer rows in
//! pages.xml and the memberships in the page, and the harness's untargeted
//! law allows one.
use crate::laws_layers_test::*;
use crate::laws_test::*;
use crate::testdrawing::{Drawing, fixture, patched};
use laws::TempDir;
use ooxml_tree::Node;
use std::collections::HashSet;
use std::rc::Rc;
use vsdx_ops::{LayerSpec, PageSetSpec};

/// order is page.set layers with the layers of lp at the places keep
/// lists, in that order; a place left out is deleted.
fn order(lp: &LawPage, keep: &[usize]) -> LawOp {
    let all = layers_of(&lp.page);
    Rc::new(PageSetSpec {
        at: lp.id(),
        layers: Some(keep.iter().map(|&k| all[k].clone()).collect()),
        ..Default::default()
    })
}

/// moved_shapes are the stored IDs of the objects on a layer whose index
/// keep changes or that it deletes: only their memberships may change.
fn moved_shapes(lp: &LawPage, keep: &[usize]) -> HashSet<String> {
    let layers = lp.page.layers.borrow();
    let stays = |k: usize| {
        keep.iter()
            .position(|&x| x == k)
            .is_some_and(|i| layers[k].index == i as i64)
    };
    let moved: HashSet<&str> = (0..layers.len())
        .filter(|&k| !stays(k))
        .map(|k| &*layers[k].id)
        .collect();
    lp.objects()
        .iter()
        .filter(|o| o.layers.iter().any(|l| moved.contains(&**l)))
        .map(|o| shape_id_of(&o.id).to_string())
        .collect()
}

/// reads_back checks that the page of lp in the drawing at path has the
/// layers keep names, numbered in order, and every object on the layers it
/// was on, less the deleted ones.
fn reads_back(path: &str, lp: &LawPage, keep: &[usize]) {
    let (id, layers) = (lp.id(), lp.page.layers.borrow());
    let after = law_pages(path)
        .unwrap()
        .into_iter()
        .find(|p| p.id() == id)
        .expect("the page");
    let got: Vec<(i64, String)> = after
        .page
        .layers
        .borrow()
        .iter()
        .map(|l| (l.index, l.name.clone()))
        .collect();
    let want: Vec<(i64, String)> = keep
        .iter()
        .enumerate()
        .map(|(i, &k)| (i as i64, layers[k].name.clone()))
        .collect();
    assert_eq!(got, want, "{id}");
    let kept: HashSet<&str> = keep.iter().map(|&k| &*layers[k].id).collect();
    let before = lp.objects();
    for (o, was) in after.objects().iter().zip(&before) {
        let want: Vec<&String> = was.layers.iter().filter(|l| kept.contains(&***l)).collect();
        assert_eq!(
            (&o.id, o.layers.iter().collect::<Vec<_>>()),
            (&was.id, want)
        );
    }
    assert_eq!(after.objects().len(), before.len());
}

/// untargeted checks that dst differs from src only in pages.xml and, in
/// the page, in the shapes moved: it compares src with a package that
/// takes only pages.xml from dst, and that package with dst.
fn untargeted(src: &str, dst: &str, lp: &LawPage, moved: &HashSet<String>) {
    let mut parts = laws::parts(src).unwrap();
    parts.insert(
        lp.pages_part.clone(),
        laws::parts(dst).unwrap()[&lp.pages_part].clone(),
    );
    let dir = TempDir::new();
    let mid = dir.file("mid.vsdx");
    let members = parts
        .iter()
        .map(|(name, body)| (name.trim_start_matches('/'), &**body));
    std::fs::write(&mid, opc::build_zip_of(members).unwrap()).unwrap();
    let units = vsdx_edit::units();
    laws::untargeted(src, &mid, &lp.pages_part, &*units, &|_| true).unwrap();
    let owns = |e: Node| e.local() == vsdx_vsd::ELEM_SHAPE && moved.contains(&attr(e, "ID"));
    laws::untargeted(&mid, dst, &lp.part, &*units, &owns).unwrap();
}

/// atomic checks that op with a failing operation after it, and op with a
/// fault at the first write of the save, leave the file as it was.
fn atomic(src: &str, op: &LawOp) {
    let doc = laws::private(src);
    let before = laws::snapshot(&doc.path);
    assert!(law_apply(&doc.path, &doc.path, &[op.clone(), law_fail()]).is_err());
    let restore = opc::set_fault_hook_for(
        &doc.path,
        Rc::new(|stage, _| {
            if stage == opc::STAGE_WRITE {
                Err(gostd::errorf!("injected at write"))
            } else {
                Ok(())
            }
        }),
    );
    let saved = law_apply(&doc.path, &doc.path, std::slice::from_ref(op));
    restore();
    assert!(saved.is_err(), "saved with a fault at write");
    before.same(&doc.path).unwrap();
}

/// v8 with a third layer, and s1 on the last and the first.
fn three_layers() -> Drawing {
    let end = "</Row></Section></PageSheet>";
    patched(
        "v8-pages",
        &[
            (
                "visio/pages/pages.xml",
                end,
                &format!("</Row>{}</Section></PageSheet>", layer_row(2, "Third")),
            ),
            (
                "visio/pages/page1.xml",
                "<Cell N='LayerMember' V='0;1'/>",
                "<Cell N='LayerMember' V='2;0'/>",
            ),
        ],
    )
}

#[test]
fn layers_reversed_and_deleted() {
    let mut tried = 0;
    for d in std::iter::once(three_layers()).chain(FIXTURES.map(fixture)) {
        for lp in law_pages(&d.path).unwrap() {
            let n = lp.page.layers.borrow().len();
            if n < 2 {
                continue;
            }
            tried += 1;
            let reversed: Vec<usize> = (0..n).rev().collect();
            for keep in [reversed.clone(), (1..n).collect()] {
                let dst = d
                    .dir
                    .file(&format!("order-{}-{}.vsdx", lp.id(), keep.len()));
                let op = order(&lp, &keep);
                law_apply(&d.path, &dst, std::slice::from_ref(&op)).unwrap();
                reads_back(&dst, &lp, &keep);
                untargeted(&d.path, &dst, &lp, &moved_shapes(&lp, &keep));
                atomic(&d.path, &op);
            }
            // The second operation names the layers by the indices the
            // first gave them: together they write nothing.
            let undo = (0..n)
                .rev()
                .map(|ix| LayerSpec {
                    index: Some(ix as i64),
                    ..Default::default()
                })
                .collect();
            let undo = Rc::new(PageSetSpec {
                at: lp.id(),
                layers: Some(undo),
                ..Default::default()
            });
            let back = d.dir.file("back.vsdx");
            let res = law_run(&d.path, &back, &[order(&lp, &reversed), undo], "").unwrap();
            assert!(
                res.saved.is_empty() && res.parts.is_empty() && res.new_base == res.base,
                "{:?}",
                res.parts
            );
            assert!(!std::path::Path::new(&back).exists());
        }
    }
    assert!(tried >= 2, "{tried} pages with two or more layers");
}
