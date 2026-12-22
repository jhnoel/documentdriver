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
