//! The handle's verbs on an object with two branches, step by step,
//! against the results recorded from the Go program (testdata/verbs.txt:
//! step, error, document).
use crate::edit_test::{wml, xml};
use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;

const P: NS = NS {
    uris: &[
        "http://schemas.openxmlformats.org/presentationml/2006/main",
        "http://purl.oclc.org/ooxml/presentationml/main",
    ],
    prefix: "p",
    table: "p",
};
const A: NS = NS {
    uris: &[
        "http://schemas.openxmlformats.org/drawingml/2006/main",
        "http://purl.oclc.org/ooxml/drawingml/main",
    ],
    prefix: "a",
    table: "a",
};

const SRC: &str = concat!(
    r#"<p:x xmlns:p="http://purl.oclc.org/ooxml/presentationml/main" xmlns:a="http://purl.oclc.org/ooxml/drawingml/main" xmlns:q="u&amp;&quot;&lt;">"#,
    r#"<p:pic><p:nvPicPr/><p:blipFill><a:blip a="1"/></p:blipFill><p:spPr><a:custGeom><a:avLst/><a:pathLst><a:path/></a:pathLst></a:custGeom><a:ln/></p:spPr></p:pic>"#,
    r#"<p:pic><p:blipFill><a:blip><a:alphaModFix/></a:blip></p:blipFill><p:spPr><a:custGeom><a:pathLst/></a:custGeom><a:noFill/></p:spPr></p:pic></p:x>"#
);

fn frags(s: &[Option<&str>]) -> Vec<Option<Vec<u8>>> {
    s.iter().map(|f| f.map(|f| f.as_bytes().to_vec())).collect()
}

#[test]
fn verbs_on_branches() {
    let f = Format {
        vocab: Vocab(vec![P, A, REL]),
        type_: Some(Rc::new(|e| {
            P.is(e, "pic").then_some(Cow::Borrowed("p:CT_Picture"))
        })),
        bound: Some(Rc::new(|e| P.is(e, "pic"))),
        ..wml()
    };
    let root = ooxml_tree::parse(SRC.as_bytes()).unwrap().root().unwrap();
    let ws = private(&f, root).workspace().clone();
    let el = root.elements();
    let h = ws.target("x", "obj", &el);
    let own = Path::default();
    let blip = Path(vec![P.name("blipFill"), A.name("blip")]);
    let sppr = Path(vec![P.name("spPr")]);
    let paths = Path(vec![P.name("spPr"), A.name("custGeom"), A.name("pathLst")]);
    let ext = A.name("extLst");
    let ns = BTreeMap::from(
        [("a", A.uris[0]), ("r", REL.uris[0]), ("p", P.uris[0])]
            .map(|(p, u)| (p.to_string(), u.to_string())),
    );
    let svg = r#"<s:svg xmlns:s="urn:s" r:embed="rId1"/>"#;
    let append_ext = |frag: &str| h.append_ext(&blip, &ext, "{1}", frag.as_bytes(), &ns);
    let children = |s: &[Option<&str>]| h.replace_children(&paths, &frags(s));
    let run =
        |p: &Path, c: &str, s: &[Option<&str>]| h.replace_run(p, &A.name(c.to_string()), &frags(s));
    let edit = |path: &Path, name: &str, value: &str, remove| AttrEdit {
        path: path.clone(),
        name: name.to_string(),
        value: value.to_string(),
        remove,
    };

    let mut want = include_str!("../testdata/verbs.txt").lines();
    let mut show = |name: &str, r: gostd::Result<()>| {
        let got = format!(
            "{name}\t{}\t{}",
            r.map_or_else(|e| e.to_string(), |()| "ok".to_string()),
            xml(root)
        );
        assert_eq!(Some(got.as_str()), want.next());
    };
    show("ext text", append_ext(&format!("x{svg}")));
    show("ext bad", append_ext("<a"));
    show("ext", append_ext(svg));
    show("ext again", append_ext(svg));
    show(
        "ext rel",
        h.set_ext_rel_attr(&blip, &ext, "{1}", "urn:s", "svg", "embed", "rId2"),
    );
    show(
        "ext rel none",
        h.set_ext_rel_attr(&blip, &ext, "{2}", "urn:s", "svg", "embed", "rId2"),
    );
    show("ext remove none", h.remove_ext(&blip, &ext, "{2}"));
    show("ext remove", h.remove_ext(&blip, &ext, "{1}"));
    show("rel", h.set_rel_attr(&blip, "link", "rId3"));
    show(
        "children not a list",
        h.replace_children(&sppr, &frags(&[Some(""), Some("")])),
    );
    show("children count", children(&[Some("")]));
    show("children bad", children(&[None, Some("<a:ln/>")]));
    show("children text", children(&[None, Some("t")]));
    show("children prefix", children(&[None, Some("<zz:path/>")]));
    show(
        "children",
        children(&[Some(" "), Some(r#"<a:path w="1"/> <!--c--><a:path/>"#)]),
    );
    show("run count", run(&sppr, "path", &[Some("")]));
    show("run single", run(&sppr, "ln", &[None, Some("<a:ln/>")]));
    show(
        "run cdata",
        run(&paths, "path", &[None, Some("<![CDATA[x]]>")]),
    );
    show(
        "run",
        run(
            &paths,
            "path",
            &[Some(r#"<a:path h="2"/>"#), Some("<a:path/>")],
        ),
    );
    show("append single", h.append_each(&sppr, &A.name("ln"), &[]));
    show(
        "append",
        h.append_each(
            &paths,
            &A.name("path"),
            &[["w".to_string(), "9".to_string()]],
        ),
    );
    show("fill", h.ensure(&sppr, &A.name("solidFill")));
    show("remove some", h.remove(&Path(vec![P.name("nvPicPr")])));
    show("remove none", h.remove(&Path(vec![P.name("style")])));
    show("remove", h.remove(&paths));
    show("each count", h.ensure_each(&[None], &A.name("ln")));
    show(
        "each",
        h.ensure_each(&[None, Some(sppr.clone())], &A.name("ln")),
    );
    show("missing", h.set_attr(&paths, "a", "b"));
    show(
        "edits",
        h.apply_each(&[
            vec![edit(&sppr, "bwMode", "auto", false)],
            vec![edit(&blip, "zz", "", true)],
        ]),
    );
    show("edits count", h.apply_each(&[]));
    show("drop", h.remove_children(&sppr, &mut |n| n.local() == "ln"));
    show(
        "child attr",
        h.set_child_attr(&own, &mut |n| n.local() == "spPr", "props", "k", "v"),
    );
    show(
        "child attr none",
        h.set_child_attr(&own, &mut |n| n.local() == "nvPicPr", "props", "k", "v"),
    );
    show(
        "at outside",
        h.set_attr_at(&mut |_| Some(el[0].elements()[0]), "it", "k", "v"),
    );
    show(
        "at",
        h.remove_attr_at(&mut |_: Node| h.find_in(0, &sppr), "it", "k"),
    );
    show(
        "checked",
        h.set_checked(
            &blip,
            &Attr {
                ns: REL,
                local: "embed".to_string(),
            },
            "rId9",
        ),
    );
    show(
        "type unknown",
        ws.target("x", "root", &[root]).ensure(&own, &A.name("ln")),
    );
    assert_eq!(want.next(), None);
}
