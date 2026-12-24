//! The scaling gate of vsdx: read, find and an apply cost at most linearly
//! more on a drawing of four times the shapes, in memory and, with
//! LAWS_TIME_VERDICT=1, in time.
use crate::laws_test::*;
use crate::testdrawing::*;
use laws::Setup;
use std::rc::Rc;
use vsdx_ops::{
    ObjectMoveSpec, PageRenameSpec, PageSetSpec, PropSetSpec, TextReplaceSpec, TextSetSpec,
};

/// check runs both scaling checks of name; test is the calling test.
fn check(test: &str, name: &str, setup: Setup) {
    let test = format!("scaling_test::{test}");
    laws::scales(&test, name, setup);
    laws::time_scales(&test, name, setup);
}

/// bytes are the bytes of the drawing d.
fn bytes(d: &Drawing) -> Vec<u8> {
    std::fs::read(&d.path).unwrap()
}

/// SHAPES_PER_PAGE is the shape count of each page of many_pages.
const SHAPES_PER_PAGE: usize = 250;

/// many_pages is a drawing of the generated page of shapes shapes n times.
fn many_pages(n: usize, shapes: usize) -> Drawing {
    let mut members = generated_members(shapes);
    let page = members["visio/pages/page1.xml"].clone();
    let pages = std::str::from_utf8(&members["visio/pages/pages.xml"]).unwrap();
    let end = pages.find("</PageSheet>").expect("a page sheet") + "</PageSheet>".len();
    let sheet = pages[pages.find("<PageSheet").expect("a page sheet")..end].to_string();
    let mut list = format!(
        "<Pages xmlns='{}' xmlns:r='{}' xml:space='preserve'>",
        vsdx_vsd::NS_MAIN2012,
        vsdx_vsd::NS_REL
    );
    let mut rels = String::from(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    let mut types = String::new();
    for i in 1..=n {
        list += &format!(
            "<Page ID='{}' NameU='Page-{i}' Name='Page-{i}'>{sheet}<Rel r:id='rId{i}'/></Page>",
            i - 1
        );
        rels += &format!(
            r#"<Relationship Id="rId{i}" Type="{}" Target="page{i}.xml"/>"#,
            ooxml_ctypes::REL_PAGE
        );
        if i > 1 {
            types += &format!(
                r#"<Override PartName="/visio/pages/page{i}.xml" ContentType="{}"/>"#,
                ooxml_ctypes::CTMS_VISIO_PAGE
            );
        }
        members.insert(format!("visio/pages/page{i}.xml"), page.clone());
    }
    members.insert("visio/pages/pages.xml".into(), (list + "</Pages>").into());
    members.insert(
        "visio/pages/_rels/pages.xml.rels".into(),
        (rels + "</Relationships>").into(),
    );
    let ct = members.get_mut("[Content_Types].xml").unwrap();
    *ct = std::str::from_utf8(ct)
        .unwrap()
        .replace("</Types>", &(types + "</Types>"))
        .into();
    write(&members)
}

#[test]
fn read_a_page() {
    check("read_a_page", "vsdx page", &|n| {
        let data = bytes(&write(&generated_members(n)));
        Ok(Box::new(move || {
            let page = vsdx_read::page_model(&data, "page0", &Default::default())?;
            assert_eq!(page.objects.borrow().len(), n + n / 2);
            Ok(())
        }))
    });
}

#[test]
fn find_over_pages() {
    check("find_over_pages", "vsdx find", &|n| {
        let data = bytes(&many_pages(n / SHAPES_PER_PAGE, SHAPES_PER_PAGE));
        Ok(Box::new(move || {
            let found = vsdx_read::find(
                &data,
                "B",
                &vsdx_read::FindRequest {
                    query: "Box".into(),
                    ..Default::default()
                },
            )?;
            assert_eq!(found.matches.len(), n);
            Ok(())
        }))
    });
}

#[test]
fn apply_to_a_page() {
    check("apply_to_a_page", "vsdx apply", &|n| {
        let d = write(&generated_members(n));
        Ok(Box::new(move || {
            law_apply(
                &d.path,
                &d.dir.file("out.vsdx"),
                &[set_op("page0/s1", |s| s.name = Some("Scaled".into()))],
            )
        }))
    });
}

/// many_ops checks a plan of two operations a unit, op(i) for each i from
/// 0, on the drawing on(units): 2,000 against 8,000.
fn many_ops(test: &str, name: &str, on: &dyn Fn(usize) -> Drawing, op: &dyn Fn(usize) -> LawOp) {
    check(test, name, &|n| {
        let d = on(2 * n);
        let ops: Vec<LawOp> = (0..2 * n).map(op).collect();
        Ok(Box::new(move || {
            law_apply(&d.path, &d.dir.file("out.vsdx"), &ops)
        }))
    });
}

/// one_page is a drawing of one page with n shapes.
fn one_page(n: usize) -> Drawing {
    write(&generated_members(n))
}

/// unglued is one_page without its glue: a move of a glued shape reads
/// every Connect row of the page.
fn unglued(n: usize) -> Drawing {
    let mut members = generated_members(n);
    let page = members.get_mut("visio/pages/page1.xml").unwrap();
    let text = std::str::from_utf8(page).unwrap();
    let (head, tail) = (
        text.split_once("<Connects>").unwrap().0,
        text.split_once("</Connects>").unwrap().1,
    );
    *page = [head, tail].concat().into();
    write(&members)
}

/// shape is the address of the i-th shape of one_page.
fn shape(i: usize) -> String {
    format!("page0/s{}", i + 1)
}

#[test]
fn many_adds() {
    many_ops(
        "many_adds",
        "vsdx object.add with html",
        &|_| blank(),
        &|i| {
            let at = |k: usize| k as f64 * 12.0;
            add_op(|s| {
                (s.geom, s.box_, s.html) = (
                    "rect".into(),
                    Some(vec![at(i % 50), at(i / 50), 10.0, 6.0]),
                    Some(format!("<p>Box {i}</p>")),
                )
            })
        },
    );
}

#[test]
fn many_text_sets() {
    many_ops("many_text_sets", "vsdx text.set", &one_page, &|i| {
        Rc::new(TextSetSpec {
            at: shape(i),
            html: format!("<p>New {i}</p>"),
            ..Default::default()
        })
    });
}

#[test]
fn many_text_replaces() {
    many_ops("many_text_replaces", "vsdx text.replace", &one_page, &|i| {
        Rc::new(TextReplaceSpec {
            at: shape(i),
            select: "Box".into(),
            with: "Crate".into(),
            ..Default::default()
        })
    });
}

/// One text.replace over a document of many pages.
#[test]
fn replace_in_many_pages() {
    check(
        "replace_in_many_pages",
        "vsdx text.replace in the document",
        &|n| {
            let d = many_pages(n / 4, 4);
            let ops: Vec<LawOp> = vec![Rc::new(TextReplaceSpec {
                at: "document".into(),
                select: "Box".into(),
                with: "Crate".into(),
                all: true,
                ..Default::default()
            })];
            Ok(Box::new(move || {
                law_apply(&d.path, &d.dir.file("out.vsdx"), &ops)
            }))
        },
    );
}

#[test]
fn many_prop_sets() {
    many_ops("many_prop_sets", "vsdx prop.set", &one_page, &|i| {
        Rc::new(PropSetSpec {
            at: format!("{}/prop:Cost", shape(i)),
            value: gostd::json::Value::Float(i as f64 + 7.0),
        })
    });
}

#[test]
fn many_moves() {
    many_ops("many_moves", "vsdx object.move", &unglued, &|i| {
        Rc::new(ObjectMoveSpec {
            at: shape(i),
            dx: 3.0,
            dy: 2.0,
        })
    });
}

/// A new page size changes every shape at the top of the page: many
/// shapes, half as many connectors and their glue.
#[test]
fn turn_a_page_of_glued_shapes() {
    check(
        "turn_a_page_of_glued_shapes",
        "vsdx page.set orientation",
        &|n| {
            let d = one_page(n);
            let page_set: LawOp = Rc::new(PageSetSpec {
                at: "page0".into(),
                orientation: "landscape".into(),
                ..Default::default()
            });
            Ok(Box::new(move || {
                law_apply(
                    &d.path,
                    &d.dir.file("out.vsdx"),
                    std::slice::from_ref(&page_set),
                )
            }))
        },
    );
}

/// CHAINS is the count of top-level groups of nested_groups.
const CHAINS: usize = 20;

/// nested_groups is a page of n groups on one layer, in chains of one
/// group in another: the more groups, the deeper.
fn nested_groups(n: usize) -> Drawing {
    let mut members = generated_members(1);
    let mut page = format!("<PageContents xmlns='{}'><Shapes>", vsdx_vsd::NS_MAIN2012);
    let cells = [
        ("PinX", 1.0),
        ("PinY", 1.0),
        ("Width", 1.0),
        ("Height", 1.0),
        ("LocPinX", 0.5),
        ("LocPinY", 0.5),
        ("Angle", 0.0),
        ("FlipX", 0.0),
        ("FlipY", 0.0),
    ];
    let place = cells
        .map(|(name, v)| format!("<Cell N='{name}' V='{v}'/>"))
        .concat();
    for id in 1..=n {
        page +=
            &format!("<Shape ID='{id}' Type='Group'>{place}<Cell N='LayerMember' V='0'/><Shapes>");
        if id % (n / CHAINS) == 0 {
            page += &"</Shapes></Shape>".repeat(n / CHAINS);
        }
    }
    members.insert(
        "visio/pages/page1.xml".into(),
        (page + "</Shapes></PageContents>").into(),
    );
    let pages = members.get_mut("visio/pages/pages.xml").unwrap();
    let layer =
        "<Section N='Layer'><Row IX='0'><Cell N='Name' V='Notes'/></Row></Section></PageSheet>";
    *pages = std::str::from_utf8(pages)
        .unwrap()
        .replacen("</PageSheet>", layer, 1)
        .into();
    write(&members)
}

/// Deleting a layer changes every group on it: each is reported once,
/// and the groups above it do not add to the cost.
#[test]
fn delete_a_layer_of_nested_groups() {
    check(
        "delete_a_layer_of_nested_groups",
        "vsdx page.set layers, nested groups",
        &|n| {
            let d = nested_groups(n);
            let page_set: LawOp = Rc::new(PageSetSpec {
                at: "page0".into(),
                layers: Some(Vec::new()),
                ..Default::default()
            });
            Ok(Box::new(move || {
                law_apply(
                    &d.path,
                    &d.dir.file("out.vsdx"),
                    std::slice::from_ref(&page_set),
                )
            }))
        },
    );
}

/// A plan of many renames costs memory and time linear in the renames and
/// the drawing, when each rewrites a reference on a page of many shapes.
#[test]
fn rename_a_page_many_times() {
    check("rename_a_page_many_times", "vsdx page.rename", &|n| {
        let mut shapes = String::new();
        for id in 10..n + 10 {
            shapes += &format!(
                "<Shape ID='{id}' Type='Shape'><Cell N='PinX' V='2'/><Cell N='PinY' V='3' F='Sheet.1!PinY'/></Shape>"
            );
        }
        shapes += "</Shapes>";
        let d = patched(
            "v20-refs",
            &[("visio/pages/page3.xml", "</Shapes>", &shapes)],
        );
        let ops: Vec<LawOp> = (0..n)
            .map(|i| -> LawOp {
                Rc::new(PageRenameSpec {
                    at: "page1".into(),
                    name: format!("Name {i}"),
                })
            })
            .collect();
        Ok(Box::new(move || {
            law_apply(&d.path, &d.dir.file("out.vsdx"), &ops)
        }))
    });
}

/// A plan that changes a shape on each of many pages costs memory and time
/// linear in the pages.
#[test]
fn change_many_pages() {
    check("change_many_pages", "vsdx many pages", &|n| {
        let d = many_pages(n / 4, 4);
        let ops: Vec<LawOp> = (0..n / 4)
            .map(|i| -> LawOp {
                Rc::new(TextSetSpec {
                    at: format!("page{i}/s1"),
                    html: "new".into(),
                    ..Default::default()
                })
            })
            .collect();
        Ok(Box::new(move || {
            law_apply(&d.path, &d.dir.file("out.vsdx"), &ops)
        }))
    });
}
