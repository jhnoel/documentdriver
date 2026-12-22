//! Reads of decks a slide or an object is named many times in.
use crate::deck_test::*;
use crate::laws_test::open_read;

/// repeated is the minimal deck with its slide named three times in the
/// slide list, and with the slide's XML when given.
fn repeated(slide: Option<&str>) -> String {
    let (_p, d) = open_read(&minimal()).unwrap();
    let pres = d.pres.original_string();
    let at = pres.find("<p:sldId ").unwrap();
    let end = at + pres[at..].find("/>").unwrap() + "/>".len();
    let pres = [&pres[..at], &pres[at..end].repeat(3), &pres[end..]].concat();
    let mut over = vec![("ppt/presentation.xml", pres.as_bytes())];
    over.extend(slide.map(|s| ("ppt/slides/slide1.xml", s.as_bytes())));
    minimal_with(&over)
}

/// A slide the slide list names several times is listed at each of its
/// places as it reads alone, and one that cannot be read is noted at each
/// of them.
#[test]
fn repeated_slide() {
    let (_p, d) = open_read(&repeated(None)).unwrap();
    let one = d.info(&d.slides[0]).unwrap();
    let want: Vec<_> = (1..=3)
        .map(|index| pptx_model::SlideInfo {
            index,
            ..one.clone()
        })
        .collect();
    assert_eq!(d.list().unwrap(), want);
    assert_eq!(d.readable(), (want, Vec::new()));

    let (_p, d) = open_read(&repeated(Some("<p:sld"))).unwrap();
    assert!(d.list().is_err());
    let (list, om) = d.readable();
    assert!(list.is_empty() && om.len() == 3, "{om:?}");
    assert!(om.iter().all(|x| *x == om[0]), "{om:?}");
    assert!(om[0].prop == "slide1" && !om[0].reason.is_empty());
}

/// Connectors glued to ids that several objects share each name all of
/// them, at either end and for each id.
#[test]
fn shared_glue() {
    let mut objects: Vec<String> = ["5", "5", "6", "6", "6"]
        .map(|id| {
            format!(
                r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name=""/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#
            )
        })
        .to_vec();
    objects.extend([(7, 5, 6), (8, 6, 5)].map(|(id, start, end)| {
        format!(
            r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{id}" name=""/><p:cNvCxnSpPr><a:stCxn id="{start}" idx="0"/><a:endCxn id="{end}" idx="0"/></p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr/></p:cxnSp>"#
        )
    }));
    let (_p, d) = open_read(&deck(&slide(&objects))).unwrap();
    let s = d.read_slide(&d.slides[0]).unwrap();
    let five = "glue id 5 is shared by 2 objects (s5, s5~2); the target is ambiguous";
    let six = "glue id 6 is shared by 3 objects (s6, s6~2, s6~3); the target is ambiguous";
    let objects = s.objects.borrow();
    for (id, want) in [("s7", [five, six]), ("s8", [six, five])] {
        let o = objects.iter().find(|o| o.id == id).unwrap();
        let conn = o.conn.borrow().clone().unwrap();
        for (g, which, want) in [(&conn.start, "start", want[0]), (&conn.end, "end", want[1])] {
            let g = g.as_ref().unwrap();
            let omitted = o.omitted.borrow();
            let reason = &omitted.iter().find(|x| x.prop == which).unwrap().reason;
            assert_eq!(&**reason, want, "{id} {which}");
            assert!(want.contains(&format!("({})", g.candidates.borrow().join(", "))));
            assert_eq!(*g.id.borrow(), "");
        }
    }
}
