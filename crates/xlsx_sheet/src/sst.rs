use crate::sstcache::{SstCache, SstItem};
use crate::*;
use ooxml_tree::{ScanNode, ScanStack, ScanVisitor};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// SST is an index of sharedStrings.xml: one byte offset per <si> item,
/// and the item decoded only when asked for (no []string of the table;
/// design budget: 4 bytes per item).
///
/// An item's text is the character data of its <t>, or of the <t> of each
/// <r> run joined, with phonetic runs (<rPh>) and properties left out, and
/// _xHHHH_ escapes decoded (sml.UnescapeX). Elements in other namespaces
/// are ignored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SST {
    pub(crate) src: &'static str,
    /// off[i] is the byte offset of item i's start tag; off[n] is the end
    /// of the last item.
    pub(crate) off: Vec<u32>,
    /// root_ns holds the declarations of the sst element, so an item scanned
    /// alone resolves its names without a copy of the string.
    pub(crate) root_ns: ScanStack<'static>,
    /// wrap is the start tag to scan an item inside, with the root's
    /// declarations, when an item uses a namespace prefix (a fragment
    /// alone would have an undeclared prefix); "" when items scan alone.
    pub(crate) wrap: String,
    /// fed counts the bytes Text has given the tokenizer, for the test
    /// that lookups stay linear (TestSSTLookupLinear); never read
    /// otherwise.
    pub(crate) fed: Cell<i64>,
    /// cache holds long items already decoded.
    pub(crate) cache: RefCell<SstCache>,
}

/// OpenSST indexes the shared strings part src in one streaming pass. The
/// error is the tokenizer's when src is not well-formed XML, or an error
/// when its root is not a main-namespace <sst> or src is over 4 GiB. The
/// reader then notes the part as unreadable and leaves every t="s" cell
/// out.
pub fn open_sst(src: &'static str) -> std::result::Result<Rc<SST>, gostd::Error> {
    if src.len() > u32::MAX as usize {
        return Err(gostd::errorf!(
            "sheet: shared strings of {} bytes exceed the 4 GiB offset range",
            src.len()
        ));
    }
    let mut ix = SstIndexer::default();
    ooxml_tree::scan_borrowed(src, &mut ix)?;
    if !ix.root {
        return Err(gostd::errors::new(
            "sheet: the shared strings part has no sst root",
        ));
    }
    ix.off.push(ix.last_end);
    let wrap = if ix.prefixed {
        ix.wrap_tmp
    } else {
        String::new()
    };
    Ok(Rc::new(SST {
        src,
        off: ix.off,
        root_ns: ix.root_ns,
        wrap,
        fed: Cell::new(0),
        cache: RefCell::default(),
    }))
}

impl SST {
    /// Len is the number of items.
    pub fn len(&self) -> i64 {
        self.off.len() as i64 - 1
    }

    /// Text decodes item i (0-based). The error is for i out of range; the
    /// item itself scanned cleanly when the index was built, so decoding it
    /// cannot fail otherwise.
    pub fn text(&self, i: i64) -> std::result::Result<String, gostd::Error> {
        Ok(self.decode(i)?.text.to_string())
    }

    /// Rich reports whether item i (0-based) is rich text: it has <r> runs, so
    /// its formatting lives in the runs and Text flattens it. The error is as
    /// Text's.
    pub fn rich(&self, i: i64) -> std::result::Result<bool, gostd::Error> {
        Ok(self.decode(i)?.runs)
    }

    /// decode is item i, from the cache or with a fresh decoder (Text and
    /// Rich).
    pub(crate) fn decode(&self, i: i64) -> std::result::Result<SstItem, gostd::Error> {
        if i < 0 || i >= self.len() {
            return Err(gostd::errorf!("sheet: shared string {i} of {}", self.len()));
        }
        if let Some(item) = self.cache.borrow().get(i) {
            return Ok(item);
        }
        // The item's span: from its start tag to the next item's start (or,
        // for the last item, its own end). Bounding it matters: the
        // tokenizer's setup is proportional to the text it is given, so an
        // unbounded tail would make n lookups quadratic. Whatever lies between
        // the item's end and the next start (space, comments, a foreign
        // element) is never reached unwrapped (the decoder stops at the
        // item's end) and is well-formed content inside the wrapper.
        let at = i as usize;
        let item = &self.src[self.off[at] as usize..self.off[at + 1] as usize];
        let wrapped;
        let mut d = SiDecoder {
            base: 2,
            ..Default::default()
        };
        let done = if self.wrap.is_empty() {
            // The stack is seeded from the root's declarations, so the
            // item resolves its names without a copy of its bytes. The
            // dummy frame stands for the seeded root at depth 1 (it is
            // never popped: the decoder is discarded with the seed).
            d.ns = self.root_ns.clone();
            let default_main = d.ns.lookup("").is_some_and(xlsx_sml::is_main);
            d.frames.push(Frame {
                local: "_",
                main: true,
                skipped: false,
                default_main,
            });
            self.fed.set(self.fed.get() + item.len() as i64);
            ooxml_tree::scan_borrowed(item, &mut d)
        } else {
            wrapped = format!("{}{item}</_>", self.wrap);
            self.fed.set(self.fed.get() + wrapped.len() as i64);
            ooxml_tree::scan_borrowed(&wrapped, &mut d)
        };
        match done {
            Err(err) if !err.is(&err_item_done()) => {
                Err(gostd::errorf!(wrap err; "sheet: shared string {i}: {err}"))
            }
            _ => {
                let decoded = SstItem {
                    text: xlsx_sml::unescape_x(&d.text).into(),
                    runs: d.runs,
                };
                self.cache.borrow_mut().add(i, item.len(), &decoded);
                Ok(decoded)
            }
        }
    }

    /// Each calls fn with every item in order, in one streaming pass (find's
    /// sst-first search, survey R12). An error from fn stops the pass and is
    /// returned.
    pub fn each(
        &self,
        fn_: &mut dyn FnMut(i64, &str) -> std::result::Result<(), gostd::Error>,
    ) -> std::result::Result<(), gostd::Error> {
        let mut d = SiDecoder {
            base: 2,
            each: Some(fn_),
            ..Default::default()
        };
        ooxml_tree::scan_borrowed(self.src, &mut d)
    }
}

gostd::sentinel! {
    /// errItemDone stops a single-item decode at the item's end.
    pub(crate) fn err_item_done = "sheet: item done"
}

/// sstIndexer builds the offsets.
#[derive(Default)]
pub(crate) struct SstIndexer<'a> {
    pub(crate) off: Vec<u32>,
    pub(crate) root_ns: ScanStack<'a>,
    pub(crate) ns: ScanStack<'a>,
    pub(crate) frames: Vec<Frame<'a>>,
    pub(crate) skip: i64,
    pub(crate) root: bool,
    pub(crate) in_item: bool,
    pub(crate) prefixed: bool,
    pub(crate) last_end: u32,
    /// wrapTmp is the wrapped start tag built at the root; OpenSST keeps
    /// it only when an item turns out to need it.
    pub(crate) wrap_tmp: String,
}

impl SstIndexer<'_> {
    /// checkPrefix notes an item that names something with a prefix other
    /// than xml: it cannot be scanned alone.
    pub(crate) fn check_prefix(&mut self, n: ScanNode) {
        if self.prefixed {
            return;
        }
        self.prefixed = n.name().contains(':')
            || n.has_attrs()
                && n.attr_names_seq().any(|name| {
                    name.split_once(':')
                        .is_some_and(|(p, _)| p != "xml" && p != "xmlns")
                });
    }
}

impl<'a> ScanVisitor<'a> for SstIndexer<'a> {
    /// start handles a start-tag event, recording the root and each item's byte offset.
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        let local = n.local();
        let outer = self.frames.last().map(|parent| parent.default_main);
        let (main, default_main) = xlsx_sml::main_scope(&self.ns, n, outer, xlsx_sml::is_main);
        self.frames.push(Frame {
            local,
            main,
            skipped: false,
            default_main,
        });
        let d = self.frames.len();
        if self.skip > 0 {
            self.skip += 1;
            self.frames[d - 1].skipped = true;
            return Ok(());
        }
        if d == 1 && main && local == "sst" {
            self.root = true;
            self.root_ns = self.ns.clone();
            let mut b = String::from("<_");
            for (prefix, uri) in n.declarations() {
                b.push_str(" xmlns");
                if !prefix.is_empty() {
                    b.push(':');
                    b.push_str(prefix);
                }
                b.push_str("=\"");
                b.push_str(&ooxml_xmlscan::escape_attr_minimal(&uri, b'"'));
                b.push('"');
            }
            b.push('>');
            self.wrap_tmp = b;
        } else if d == 2 && main && local == "si" {
            let (start, _) = n.span();
            self.off.push(start as u32);
            self.in_item = true;
            self.check_prefix(n);
        } else if self.in_item {
            self.check_prefix(n);
        } else {
            self.frames[d - 1].skipped = true;
            self.skip = 1;
        }
        Ok(())
    }

    /// end handles an end-tag event, ending the current item and recording its end offset.
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        let d = self.frames.len();
        self.frames.pop();
        self.ns.pop();
        if self.skip > 0 {
            self.skip -= 1;
            return Ok(());
        }
        if d == 2 && self.in_item {
            self.in_item = false;
            let (_, end) = n.span();
            self.last_end = end as u32;
        }
        Ok(())
    }

    /// leaf ignores a leaf node.
    fn leaf(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        Ok(())
    }
}

/// siDecoder collects the text of items whose <si> is at depth base: one
/// item (each nil; it stops after the first) or every item (each set).
#[derive(Default)]
pub(crate) struct SiDecoder<'f, 'a> {
    pub(crate) base: i64,
    pub(crate) each: Option<&'f mut dyn FnMut(i64, &str) -> std::result::Result<(), gostd::Error>>,
    pub(crate) n: i64,
    pub(crate) ns: ScanStack<'a>,
    pub(crate) frames: Vec<Frame<'a>>,
    pub(crate) skip: i64,
    pub(crate) in_: bool,
    pub(crate) int_t: bool,
    /// runs: the current item has <r> runs (rich text).
    pub(crate) runs: bool,
    pub(crate) text: String,
}

impl SiDecoder<'_, '_> {
    /// skipTop marks the current element so its subtree is skipped.
    pub(crate) fn skip_top(&mut self) {
        if let Some(f) = self.frames.last_mut() {
            f.skipped = true;
        }
        self.skip = 1;
    }
}

impl<'a> ScanVisitor<'a> for SiDecoder<'_, 'a> {
    /// start handles a start-tag event, tracking item text, runs, and ignored subtrees.
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        let local = n.local();
        let outer = self.frames.last().map(|parent| parent.default_main);
        let (main, default_main) = xlsx_sml::main_scope(&self.ns, n, outer, xlsx_sml::is_main);
        self.frames.push(Frame {
            local,
            main,
            skipped: false,
            default_main,
        });
        let k = self.frames.len();
        if self.skip > 0 {
            self.skip += 1;
            self.frames[k - 1].skipped = true;
            return Ok(());
        }
        let rel = k as i64 - self.base;
        if rel < 0 {
            // The root (Each) or the wrapper (Text): read on.
            if k == 1 && self.base == 2 && self.each.is_some() && !(main && local == "sst") {
                self.skip_top();
            }
        } else if !main {
            self.skip_top();
        } else if rel == 0 && local == "si" {
            self.in_ = true;
            self.runs = false;
            self.text.clear();
        } else if self.in_
            && local == "t"
            && (rel == 1 || rel == 2 && self.frames[k - 2].local == "r")
        {
            self.int_t = true;
        } else if self.in_ && rel == 1 && local == "r" {
            self.runs = true;
        } else {
            // rPh, phoneticPr, rPr and anything unknown.
            self.skip_top();
        }
        Ok(())
    }

    /// end handles an end-tag event, ending an item and, in Each mode, yielding its text.
    fn end(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        let k = self.frames.len() as i64;
        let f = self.frames.pop().unwrap_or_default();
        self.ns.pop();
        if self.skip > 0 {
            self.skip -= 1;
            return Ok(());
        }
        if f.local == "t" {
            self.int_t = false;
        } else if k == self.base && self.in_ {
            self.in_ = false;
            let Some(each) = self.each.as_mut() else {
                return Err(err_item_done());
            };
            let i = self.n;
            self.n += 1;
            return each(i, &xlsx_sml::unescape_x(&self.text));
        }
        Ok(())
    }

    /// leaf appends text inside a t element to the current item's text.
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        if self.skip == 0 && self.int_t && is_text(n) {
            self.text.push_str(&n.data());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = r#""http://schemas.openxmlformats.org/spreadsheetml/2006/main""#;

    /// open indexes a copy of src.
    fn open(src: &str) -> gostd::Result<Rc<SST>> {
        open_sst(Box::leak(src.into()))
    }

    #[test]
    fn texts() {
        let plain = format!(
            r#"<?xml version="1.0"?><sst xmlns={MAIN} count="5" uniqueCount="5"><si><t>Name</t></si>  <si><r><rPr><b/></rPr><t>Va</t></r><r><t xml:space="preserve">lue </t></r><rPh sb="0" eb="1"><t>ignored</t></rPh><phoneticPr fontId="1"/></si><!-- c --><si/><si><t>a_x000D_b _x005F_x0041_ &amp;&lt;</t></si><si><t></t></si><extLst><ext uri="u"><x/></ext></extLst></sst>"#
        );
        let prefixed = format!(
            "<x:sst xmlns:x={MAIN}><x:si><x:t>one</x:t></x:si><x:si><x:r><x:t>t</x:t></x:r><x:r><x:t>wo</x:t></x:r></x:si></x:sst>"
        );
        for (src, want) in [
            (&plain, &["Name", "Value ", "", "a\rb _x0041_ &<", ""][..]),
            (&prefixed, &["one", "two"]),
        ] {
            let s = open(src).unwrap();
            let n = want.len() as i64;
            assert_eq!(s.len(), n);
            // Out of order access decodes the same.
            for i in (0..n).chain((0..n).rev()) {
                assert_eq!(s.text(i).unwrap(), want[i as usize]);
            }
            let mut each = Vec::new();
            s.each(&mut |i, text| {
                assert_eq!(i, each.len() as i64);
                each.push(text.to_string());
                Ok(())
            })
            .unwrap();
            assert_eq!(each, want);
            assert_eq!(
                s.text(-1).unwrap_err().to_string(),
                format!("sheet: shared string -1 of {n}")
            );
            assert!(s.text(n).is_err());
        }
        for bad in ["<sst", "<other/>", r#"<sst xmlns="urn:x"/>"#] {
            assert!(open_sst(bad).is_err(), "{bad}");
        }
        let stop = gostd::errors::new("stop");
        let err = open(&plain)
            .unwrap()
            .each(&mut |_, _| Err(stop.clone()))
            .unwrap_err();
        assert!(err.is(&stop));
    }

    /// An item with <r> runs is rich; a plain item with the same text is not.
    #[test]
    fn rich_items() {
        let s = open(&format!(
            r#"<sst xmlns={MAIN} count="2" uniqueCount="2"><si><t>ab</t></si><si><r><rPr><b/></rPr><t>a</t></r><r><t>b</t></r></si><si><t>x</t><rPh sb="0" eb="1"><t>y</t></rPh></si></sst>"#
        ))
        .unwrap();
        assert_eq!([0, 1, 2].map(|i| s.rich(i).unwrap()), [false, true, false]);
        assert_eq!(s.text(1).unwrap(), "ab");
        assert!(s.rich(3).is_err());
    }

    /// A lookup gives the tokenizer its own item, not the rest of the table.
    #[test]
    fn lookups_are_linear() {
        for p in ["", "x:"] {
            let fed = |n: i64| {
                let items: String = (0..n)
                    .map(|i| format!("<{p}si><{p}t>item {i}</{p}t></{p}si>"))
                    .collect();
                let decl = if p.is_empty() { "xmlns" } else { "xmlns:x" };
                let s = open(&format!("<{p}sst {decl}={MAIN}>{items}</{p}sst>")).unwrap();
                for i in 0..n {
                    assert_eq!(s.text(i).unwrap(), format!("item {i}"));
                }
                s.fed.get() as f64 / n as f64
            };
            let (small, large) = (fed(500), fed(2000));
            assert!(
                large <= 1.5 * small,
                "{p:?}: {small} -> {large} bytes per lookup"
            );
        }
    }
}
