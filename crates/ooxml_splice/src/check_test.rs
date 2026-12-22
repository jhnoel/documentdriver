use crate::check::Checker;
use crate::*;
use ooxml_tree::{ScanNode, ScanVisitor};
use std::collections::HashMap;

/// All checks repl with check_repl_all alone, in the scope of the element
/// that starts at at, and keeps the result.
struct All<'a> {
    c: Checker<'a>,
    at: i64,
    repl: &'a str,
    result: Option<gostd::Result<()>>,
}

impl<'a> ScanVisitor<'a> for All<'a> {
    fn start(&mut self, n: ScanNode<'a>) -> gostd::Result<()> {
        if n.span().0 == self.at {
            self.result = Some(self.c.check_repl_all(self.repl));
        }
        self.c.start(n)
    }

    fn end(&mut self, n: ScanNode<'a>) -> gostd::Result<()> {
        self.c.end(n)
    }

    fn leaf(&mut self, n: ScanNode<'a>) -> gostd::Result<()> {
        self.c.leaf(n)
    }
}

/// A replacement is refused, with the same words, exactly when it is not
/// well formed among every declaration in scope.
#[test]
fn replacements_among_all_declarations() {
    #[rustfmt::skip]
    let pieces = ["<p:x", "<x", "</p:x>", "</x>", "/>", ">", " p:a=''", " q:a=''", " r:a=\"\"", " a=''", " xml:a=''",
        " xmlns:p='u'", " xmlns:q=\"v\"", " xmlns='w'", " xmlns:s='u'", " s:a=''", "\tq:a='1:2'", "\np:b='p:q'", "'", "<!-- p:q -->",
        "text s:t", ":", "<?p q:r?>", "\u{e9}:", "<\u{e9}:x/>", "<p:x/>", "<p:x q:a='' r:a=''/>", "<x xmlns:t='u' t:a='' p:a=''/>", "&lt;"];
    let mut seed = 1u64;
    let mut below = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 33) as usize % n
    };
    let mut refused = 0;
    for _ in 0..60_000 {
        let mut orig = String::from("<a");
        for p in [":p", ":q", ":r", ":\u{e9}", "", ":xml"] {
            if below(3) > 0 {
                let uri = match p {
                    ":xml" => ooxml_tree::XML_NAMESPACE,
                    _ => ["u", "v", "&#117;", "&lt;&quot;"][below(4)],
                };
                orig.push_str(&format!(" xmlns{p}=\"{uri}\""));
            }
        }
        orig.push_str("><b");
        if below(2) == 0 {
            let (p, uri) = (["p", "q"][below(2)], ["u", "v", "w"][below(3)]);
            orig.push_str(&format!(" xmlns:{p}=\"{uri}\""));
        }
        orig.push_str("><c/></b><d/></a>");
        let at = orig.find(["<c/>", "<d/>"][below(2)]).unwrap() as i64;
        let repl: String = (0..1 + below(5))
            .map(|_| pieces[below(pieces.len())])
            .collect();
        let p = new(orig.clone());
        p.replace(at, at + 4, repl.clone()).unwrap();
        let none = new(orig.clone());
        let mut all = All {
            c: Checker {
                src: &orig,
                p: &none,
                edits: &[],
                frames: Vec::new(),
                next_id: 0,
                scopes: HashMap::new(),
                ids: HashMap::new(),
                i: 0,
                j: 0,
                parent: Vec::new(),
                err: None,
            },
            at,
            repl: &repl,
            result: None,
        };
        ooxml_tree::scan_borrowed(&orig, &mut all).unwrap();
        let want = all.result.unwrap().map_err(|e| {
            refused += 1;
            let to = at + 4;
            format!("{}: replacement of [{at}, {to}): {e}", err_replacement())
        });
        assert_eq!(
            p.check().map_err(|e| e.to_string()),
            want,
            "{repl} in {orig}"
        );
    }
    assert!((1000..59_000).contains(&refused), "{refused} refused");
}

/// Many replacements in a part with as many declarations, one of them long,
/// do not cost their product.
#[test]
fn many_replacements_and_declarations() {
    let n = 5000;
    let decls: String = (0..n).map(|i| format!(" xmlns:p{i}='u{i}'")).collect();
    let head = format!("<a{decls} xmlns:long='{}'>", "u".repeat(1 << 20));
    let p = new(format!("{head}{}</a>", "<c/>".repeat(n)));
    for i in 0..n {
        let at = (head.len() + 4 * i) as i64;
        p.replace(at, at + 4, format!("<p{i}:c long:a=''/>"))
            .unwrap();
    }
    let begun = std::time::Instant::now();
    p.check().unwrap();
    let took = begun.elapsed();
    assert!(took.as_secs() < 5, "{took:?}");
}
