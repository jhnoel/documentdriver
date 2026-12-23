use super::*;

/// A target has one relationship, until prune removes it.
#[test]
fn hyperlink_reuse() {
    let w = workspace();
    let link = |r: &PartRels, target: &str| {
        let id = r.hyperlink(target).unwrap();
        assert_eq!(r.link(&id), Some((target.to_string(), true)));
        id
    };
    let r = target(&w, "slide1#10").rels();
    let (a_url, b_url) = ("https://a.example/", "https://b.example/");
    let (a, b) = (link(&r, a_url), link(&r, b_url));
    assert_ne!(a, b);
    assert_eq!((link(&r, a_url), link(&r, b_url)), (a.clone(), b.clone()));
    assert_eq!(link(&target(&w, "slide1#11").rels(), b_url), b);
    r.prune(std::slice::from_ref(&a)).unwrap();
    assert_eq!(r.link(&a), None);
    link(&r, a_url);
    assert_eq!(link(&r, b_url), b);
}
