//! The text operations' laws, end to end through plans (laws_text_test
//! checks the builder by splicing bytes, without the write path): text.set
//! with an agent's edit of the shown HTML through the harness, and beside it
//! a new external link and its removal, text.replace, and a body for a shape
//! without one.
use crate::deck_test::all;
use crate::laws_test::*;
use crate::laws_text_test::{agent_edit, equation_deck, parsed};
use gostd::rand::Rand;
use laws::{Suite, Target, TempDir, parts, private, untargeted};
use pptx_ops_edit as edit;
use pptx_ops_text::{self as text_ops, Body, Link};

/// refused reports whether e is an error the text operations give for
/// content they cannot write.
fn refused(e: &gostd::Error) -> bool {
    [
        text_ops::err_inexpressible(),
        text_ops::err_unsupported(),
        text_ops::err_crossing(),
        text_ops::err_no_match(),
    ]
    .iter()
    .any(|r| e.is(r))
}

/// set_html is the text.set of the object at an address.
fn set_html(at: &str, html: &str) -> String {
    op("text.set", at, &[("html", html.into())])
}

/// html_suite is the text of every object that shows some, set through
/// text.set.
fn html_suite(budget: usize) -> Suite<'static, String, String> {
    let shown = |o: &RawObj| Some(text(o, "html")).filter(|html| !html.is_empty());
    Suite {
        set: Box::new(|t, html| set_html(&t.addr, html)),
        vary: Box::new(|_, t, html| {
            text_ops::render_at(&agent_edit(&parsed(html, &t.addr)), &t.addr)
        }),
        refused: Box::new(refused),
        ..raw_suite("html", budget, shown, |_, html| html.clone())
    }
}

/// html_of is the HTML the object at an address shows in the deck at path.
fn html_of(path: &str, at: &str) -> String {
    let slides = read_raw_only(path, slide_of(at)).unwrap();
    slides[0]
        .objects
        .iter()
        .find(|o| addr(o) == at)
        .map(|o| text(o, "html"))
        .unwrap_or_default()
}

/// OneOff runs single plans on one object of the deck at path.
struct OneOff<'a> {
    path: &'a str,
    dir: TempDir,
    t: Target,
}

impl OneOff<'_> {
    /// apply applies one operation to the deck and returns the output, None
    /// when the text operations refuse it, which it counts.
    fn apply(&self, name: &str, op: String, c: &mut Counts) -> Option<String> {
        let dst = self.dir.file(&format!("{name}.pptx"));
        match apply_plan(self.path, &dst, &[op]) {
            Ok(()) => Some(dst),
            Err(e) if refused(&e) => {
                c.add(format!("text {name} refused"), 1);
                None
            }
            Err(e) => panic!("{} {} {name}: {e}", self.path, self.t.addr),
        }
    }

    /// untargeted fails when dst differs from the deck in more than the
    /// object.
    fn untargeted(&self, dst: &str) {
        untargeted(self.path, dst, &self.t.part, &*edit::units(), &|e| {
            owns(&self.t, e)
        })
        .unwrap_or_else(|e| panic!("{} {}: {e}", self.path, self.t.addr));
    }

    /// link wraps the first text run without a link in a new external one:
    /// it reads back, adds exactly one relationship to the slide's and
    /// changes no other part. The shown HTML written back over that removes
    /// both again, so that the relationships part has its first bytes.
    fn link(&self, html: &str, mut b: Body, c: &mut Counts) {
        // No deck holds the target, so its relationship is always new.
        const URL: &str = "https://example.invalid/pptx-law";
        let at = &self.t.addr;
        let plain = b
            .paras
            .iter_mut()
            .flat_map(|p| &mut p.runs)
            .find(|r| !r.br && !r.text.is_empty() && r.fmt.link == Link::default());
        let Some(run) = plain else { return };
        run.fmt.link.href = URL.into();
        let want = text_ops::normalise(&text_ops::render_at(&b, at)).unwrap();
        let Some(linked) = self.apply("link", set_html(at, &want), c) else {
            return;
        };
        let rels = opc::rels_name(&self.t.part);
        let (mut before, mut after) = (parts(self.path).unwrap(), parts(&linked).unwrap());
        let (was, now) = (before.remove(&rels).unwrap(), after.remove(&rels).unwrap());
        for m in [&mut before, &mut after] {
            m.remove(&self.t.part).unwrap();
        }
        assert!(
            before == after,
            "{} {at} link: a part beside the slide's changed",
            self.path
        );
        let count = |b: &[u8], what: &str| String::from_utf8_lossy(b).matches(what).count();
        assert_eq!(
            count(&now, "<Relationship "),
            count(&was, "<Relationship ") + 1,
            "{} {at} link",
            self.path
        );
        assert_eq!(count(&now, URL), 1, "{} {at} link", self.path);
        assert_eq!(html_of(&linked, at), want, "{} {at} link", self.path);
        c.add("text link", 1);

        let back = self.dir.file("unlink.pptx");
        apply_plan(&linked, &back, &[set_html(at, html)])
            .unwrap_or_else(|e| panic!("{} {at} unlink: {e}", self.path));
        assert_eq!(html_of(&back, at), html, "{} {at} unlink", self.path);
        assert!(
            parts(&back).unwrap()[&rels] == was,
            "{} {at} unlink: the link's relationship was not removed",
            self.path
        );
        c.add("text unlink", 1);
    }

    /// replace replaces the first characters of the first run with text,
    /// at most four bytes of them.
    fn replace(&self, b: &Body, c: &mut Counts) {
        let Some(run) = b
            .paras
            .iter()
            .flat_map(|p| &p.runs)
            .find(|r| !r.br && !r.text.is_empty())
        else {
            return;
        };
        let select = &run.text[..run.text.floor_char_boundary(4)];
        let fields = [
            ("select", select.into()),
            ("with", "«law»".into()),
            ("all", true.into()),
        ];
        let Some(dst) = self.apply("replace", op("text.replace", &self.t.addr, &fields), c) else {
            return;
        };
        self.untargeted(&dst);
        assert!(
            html_of(&dst, &self.t.addr).contains("«law»"),
            "{} {}: {select:?} not replaced",
            self.path,
            self.t.addr
        );
        c.add("text replace", 1);
    }

    /// new_body gives a shape without text a body.
    fn new_body(&self, c: &mut Counts) {
        let html = "<p><b>law</b> text</p>";
        let Some(dst) = self.apply(
            "new body",
            op("object.set", &self.t.addr, &[("html", html.into())]),
            c,
        ) else {
            return;
        };
        self.untargeted(&dst);
        assert_eq!(
            html_of(&dst, &self.t.addr),
            html,
            "{} {}",
            self.path,
            self.t.addr
        );
        c.add("text new body", 1);
    }
}

/// deck runs the text operations' laws on the deck at path; budget bounds
/// the objects written one by one.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let (mut c, seed) = (Counts::default(), path.len() as u64);
    c.report("text.set", html_suite(budget).check(path, seed));
    let doc = private(path);
    let Ok(slides) = read_raw(&doc.path) else {
        return c;
    };
    let ok = targetable(&doc.path, &slides).unwrap();
    let mut objects = Vec::new();
    for (s, o) in slides
        .iter()
        .flat_map(|s| s.objects.iter().map(move |o| (s, o)))
    {
        let (html, kind) = (text(o, "html"), text(o, "kind"));
        if ok.contains(&addr(o)) && kind != "other" && (kind == "shape" || !html.is_empty()) {
            objects.push((
                Target {
                    part: s.part.clone(),
                    addr: addr(o),
                },
                html,
            ));
        }
    }
    let order = Rand::new_pcg(seed, 11).perm(objects.len());
    for (t, html) in order.into_iter().take(budget).map(|k| objects[k].clone()) {
        let one = OneOff {
            path: &doc.path,
            dir: TempDir::new(),
            t,
        };
        if html.is_empty() {
            one.new_body(&mut c);
            continue;
        }
        let b = parsed(&html, &one.t.addr);
        one.replace(&b, &mut c);
        one.link(&html, b, &mut c);
    }
    c
}

/// WANT is what every deck with text exercises.
const WANT: [&str; 6] = [
    "text.set identity_plans",
    "text.set inverse_ok",
    "text.set atomic_stages",
    "text link",
    "text unlink",
    "text replace",
];

/// The text operations' laws on every committed fixture deck.
#[test]
fn text_operation_laws() {
    let mut c = Counts::default();
    for (_, path) in all() {
        c.merge(deck(&path, 1000));
    }
    c.want(&WANT);
    c.want(&["text.set sequence_pairs", "text new body"]);
}

/// The text operations' laws where text holds equations, whose placeholders
/// carry the object's address: an edit that keeps them reads back as
/// written, and nothing is refused.
#[test]
fn text_operation_laws_equations() {
    let c = deck(&equation_deck(), 1000);
    c.want(&WANT);
    assert_eq!(
        (
            c.0["text.set inverse_ok"],
            c.0["text link"],
            c.0["text unlink"]
        ),
        (2, 2, 2),
        "{c:?}"
    );
    assert!(!c.0.keys().any(|name| name.ends_with("refused")), "{c:?}");
}
