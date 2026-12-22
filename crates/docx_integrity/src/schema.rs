use crate::*;
use ooxml_schema as schema;
use std::collections::BTreeSet;
use std::rc::Rc;

// The ECMA-376 Transitional content-model check of WordprocessingML parts.
// For each w: element it verifies which children are allowed, their
// order, how often they occur, which are required, and the attributes and
// attribute values the schema allows. Order ranks in the model are
// conservative, so an order the schema allows is never reported. As
// ECMA-376 Part 3 prescribes, an mc:AlternateContent is read as its
// mc:Fallback, and content in ignorable or Office extension namespaces is
// skipped.

/// checkSchema checks a part whose root is a WordprocessingML root element.
pub(crate) fn check_schema(d: &Document, part: &str, m: &Rc<ContentModel>, findings: &Rc<Findings>) {
    let Some(root) = d.root() else {
        return;
    };
    let Some(kind) = root_type(&root.ns, &root.local) else {
        return;
    };
    let mut c = SchemaChecker {
        part: part.to_string(),
        m: m.clone(),
        findings: findings.clone(),
        ignorable: ignorable_namespaces(d),
        counts: Vec::new(),
        stack: Vec::new(),
    };
    c.element(&root, kind);
}

/// ignorableNamespaces returns the namespaces mc:Ignorable declares
/// anywhere in the part.
pub(crate) fn ignorable_namespaces(d: &Document) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for n in d.elements() {
        for prefix in gostd::strings::fields_seq(n.attr_or(MC_NS, "Ignorable")) {
            if let Some(uri) = n.lookup_prefix(prefix) {
                out.insert(uri.to_string());
            }
        }
    }
    out
}

pub(crate) struct SchemaChecker {
    pub(crate) part: String,
    pub(crate) m: Rc<ContentModel>,
    pub(crate) findings: Rc<Findings>,
    pub(crate) ignorable: BTreeSet<String>,
    /// counts and stack are scratch shared by every element: an
    /// element's child counts (by childModel.index) are read before its
    /// children are checked, and stack holds the children to descend
    /// into, each element's above its parent's.
    pub(crate) counts: Vec<i64>,
    pub(crate) stack: Vec<Descent>,
}

#[derive(Clone)]
pub(crate) struct Descent {
    pub(crate) el: Rc<Element>,
    pub(crate) kind: &'static str,
}

/// contentState is what checking an element's children carries from one
/// child to the next.
pub(crate) struct ContentState {
    pub(crate) n: Rc<Element>,
    pub(crate) tm: Rc<TypeModel>,
    pub(crate) highest: i64,
    pub(crate) run_properties: bool,
    pub(crate) extension: bool,
}

impl SchemaChecker {
    /// add records a schema fault located at element n: the element whose
    /// attributes, counts or text are wrong, or the child that is out of
    /// place.
    pub(crate) fn add(&self, n: &Rc<Element>, message: &str) {
        self.findings.add_at(&self.part, &format!("schema: {message}"), std::slice::from_ref(n));
    }

    /// skipped reports whether namespace ns is skipped by schema checking.
    pub(crate) fn skipped(&self, ns: &str) -> bool {
        ns == MC_NS || ns.starts_with(OFFICE_EXTENSION_PREFIX) || self.ignorable.contains(ns)
    }

    /// element checks n against complex type kind, then its children; the
    /// recursion follows the tree, whose depth the tokenizer bounds.
    pub(crate) fn element(&mut self, n: &Rc<Element>, kind: &str) {
        let Some(tm) = self.m.type_model(kind) else {
            return;
        };
        let name = |ns: &str, local: &str| (label(&n.ns, &n.local), label(ns, local));
        for a in n.attrs() {
            if a.ns != W_NS && a.ns != R_NS && a.ns != XML_NS {
                continue;
            }
            match tm.attrs.get(&Qname { ns: &a.ns, local: &a.local }) {
                None if tm.any_attr || a.ns == XML_NS => {}
                None => {
                    let (el, attr) = name(&a.ns, &a.local);
                    self.add(n, &format!("{el} has unexpected attribute {attr}"));
                }
                Some(am) if !am.simple.is_empty() && !self.m.valid(am.simple, &a.value, 0) => {
                    // A named type by its local name (ST_Jc); the anonymous type of
                    // xml:space, tabulated under the attribute's name, by that name.
                    let short = am.simple.rsplit(':').next().filter(|s| s.starts_with("ST_")).unwrap_or(am.simple);
                    let (el, attr) = name(&a.ns, &a.local);
                    self.add(n, &format!("{el}/@{attr} is not a valid {short}"));
                }
                Some(_) => {}
            }
        }
        for key in &tm.attr_keys {
            if tm.attrs.get(key).is_some_and(|am| am.required) && n.attr(key.ns, key.local).is_none() {
                let (el, attr) = name(key.ns, key.local);
                self.add(n, &format!("{el} lacks required attribute {attr}"));
            }
        }
        self.counts.clear();
        self.counts.resize(tm.order.len(), 0);
        let base = self.stack.len();
        // Word's run properties close their base sequence with the Office
        // extensions (w14 text effects); only rPrChange may follow them.
        let run_properties = kind == "w:CT_RPr" || kind == "w:CT_ParaRPr";
        let mut st = ContentState { n: n.clone(), tm: tm.clone(), highest: -1, run_properties, extension: false };
        self.children(n, &mut st);
        for key in &tm.order {
            let Some(cm) = tm.children.get(key) else {
                continue;
            };
            let count = self.counts[cm.index];
            if cm.max != schema::UNBOUNDED && count > cm.max {
                let (el, child) = name(key.ns, key.local);
                self.add(n, &format!("{child} occurs too often in {el}"));
            }
            if cm.required && count == 0 {
                let (el, child) = name(key.ns, key.local);
                self.add(n, &format!("{el} lacks required {child}"));
            }
        }
        if n.has_text() && !tm.children.is_empty() {
            self.add(n, &format!("text is not allowed directly in {}", label(&n.ns, &n.local)));
        }
        // The descents are read by index: checking one appends its own
        // above them.
        for i in base..self.stack.len() {
            let d = self.stack[i].clone();
            self.element(&d.el, d.kind);
        }
        self.stack.truncate(base);
    }

    /// children checks the element children of n (the element being checked,
    /// or an mc:Fallback inside it) in order, reading each
    /// mc:AlternateContent as its Fallback's children (depth bounded by the
    /// tree).
    pub(crate) fn children(&mut self, n: &Element, st: &mut ContentState) {
        let mut next = n.first_el();
        while let Some(ch) = next {
            next = ch.next_el();
            if ch.is(MC_NS, "AlternateContent") {
                if let Some(fb) = ch.first_child(MC_NS, "Fallback") {
                    self.children(&fb, st);
                }
                continue;
            }
            if st.run_properties && ch.ns.starts_with(OFFICE_EXTENSION_PREFIX) {
                st.extension = true;
            }
            if self.skipped(&ch.ns) {
                continue;
            }
            let fault = |what: &str| format!("{} {what} {}", label(&ch.ns, &ch.local), label(&st.n.ns, &st.n.local));
            if ch.ns == W_NS && ch.local != "rPrChange" && st.extension {
                self.add(&ch, &fault("follows an Office extension element in"));
            }
            let Some(&cm) = st.tm.children.get(&Qname { ns: &ch.ns, local: &ch.local }) else {
                if ch.ns == W_NS && !admitted(st.tm.any_ns, &ch.ns) {
                    self.add(&ch, &fault("is not allowed in"));
                }
                continue;
            };
            self.counts[cm.index] += 1;
            if cm.rank != schema::NO_RANK {
                if st.highest >= 0 && cm.rank < st.highest {
                    self.add(&ch, &fault("is out of order in"));
                }
                st.highest = st.highest.max(cm.rank);
            }
            if !cm.kind.is_empty() {
                self.stack.push(Descent { el: ch, kind: cm.kind });
            }
        }
    }
}

/// admitted reports whether a wildcard list admits namespace ns.
pub(crate) fn admitted(any_ns: &[&str], ns: &str) -> bool {
    any_ns.iter().any(|&a| match a {
        "##any" => true,
        "##other" => ns != W_NS,
        _ => gostd::strings::fields_seq(a).any(|n| n == ns),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ported from the tests of docxdriver 0.5.2's integrity/schema.rs.

    /// body returns the schema findings of a document with the body inner.
    fn body(inner: &str) -> Vec<String> {
        let xml = format!(
            r#"<w:document xmlns:w="{W_NS}" xmlns:mc="{MC_NS}" xmlns:w14="{W14_NS}" mc:Ignorable="w14"><w:body>{inner}</w:body></w:document>"#
        );
        let (d, msg) = parse_part(xml.leak().as_bytes());
        assert_eq!(msg, "");
        let f = Rc::new(Findings::default());
        check_schema(&d.unwrap(), "word/document.xml", &new_content_model(), &f);
        f.messages()
    }

    #[test]
    fn valid_paragraphs_pass() {
        let got = body(
            r#"<w:p w14:paraId="1A2B3C4D"><w:pPr><w:pStyle w:val="H"/><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:i/><w:b/></w:rPr><w:t xml:space="preserve"> a </w:t></w:r></w:p><w:sectPr/>"#,
        );
        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn reports_order_count_placement_and_values() {
        for (inner, want) in [
            (r#"<w:p><w:pPr><w:jc w:val="center"/><w:pStyle w:val="H"/></w:pPr></w:p>"#, &["w:pStyle is out of order in w:pPr"][..]),
            (r#"<w:p><w:pPr><w:jc w:val="middle"/></w:pPr></w:p>"#, &["w:jc/@w:val is not a valid ST_Jc"]),
            (r#"<w:p><w:pPr><w:jc/></w:pPr></w:p>"#, &["w:jc lacks required attribute w:val"]),
            (r#"<w:p><w:t>x</w:t></w:p>"#, &["w:t is not allowed in w:p"]),
            (r#"<w:p><w:r><w:t>a</w:t><w:rPr/></w:r></w:p>"#, &["w:rPr is out of order in w:r"]),
            (r#"<w:sectPr/><w:p/>"#, &["w:p is out of order in w:body"]),
            (r#"<w:p><w:pPr><w:jc w:val="left"/><w:jc w:val="left"/></w:pPr></w:p>"#, &["w:jc occurs too often in w:pPr"]),
            (r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#, &["w:tbl lacks required w:tblGrid", "w:tbl lacks required w:tblPr"]),
            (r#"<w:p><w:ins w:id="1"><w:r/></w:ins></w:p>"#, &["w:ins lacks required attribute w:author"]),
            (r#"<w:p><w:ins w:id="1" w:author="a" w:date="yesterday"><w:r/></w:ins></w:p>"#, &["w:ins/@w:date is not a valid ST_DateTime"]),
            (r#"<w:p><w:ins w:id="x" w:author="a" w:date="2024-01-02T03:04:05Z"><w:r/></w:ins></w:p>"#, &["w:ins/@w:id is not a valid ST_DecimalNumber"]),
            (r#"<w:p><w:pPr><w:bogus/></w:pPr></w:p>"#, &["w:bogus is not allowed in w:pPr"]),
            (r#"<w:p w:bogus="1"/>"#, &["w:p has unexpected attribute w:bogus"]),
            (r#"<w:p>stray</w:p>"#, &["text is not allowed directly in w:p"]),
        ] {
            let want: Vec<String> = want.iter().map(|m| format!("schema: {m}")).collect();
            assert_eq!(body(inner), want, "{inner}");
        }
    }

    // w14 content is ignorable; AlternateContent is read as its Fallback.
    #[test]
    fn extension_content_and_fallbacks() {
        let got = body(
            r#"<w:p><w:pPr><w14:foo/></w:pPr><w:r><mc:AlternateContent><mc:Choice Requires="w14"><w14:x/></mc:Choice><mc:Fallback><w:t>a</w:t></mc:Fallback></mc:AlternateContent></w:r></w:p>"#,
        );
        assert!(got.is_empty(), "{got:?}");
        let got = body(
            r#"<w:p><mc:AlternateContent><mc:Choice Requires="w14"/><mc:Fallback><w:t>a</w:t></mc:Fallback></mc:AlternateContent></w:p>"#,
        );
        assert_eq!(got, ["schema: w:t is not allowed in w:p"]);
    }

    #[test]
    fn wildcards() {
        assert!(admitted(&["##any"], W_NS));
        assert!(admitted(&["##other"], "urn:x") && !admitted(&["##other"], W_NS));
        assert!(admitted(&["urn:y urn:x"], "urn:x") && !admitted(&["urn:y"], "urn:x"));
    }
}
