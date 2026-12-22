use crate::*;
use ooxml_tree::{Document, Node};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

/// mcURI is the markup-compatibility namespace of mc:Ignorable (ECMA-376
/// Part 3), shared by every OOXML vocabulary.
pub(crate) const MC_URI: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

impl Verifier<'_> {
    /// skipAttr marks attribute qname at offset at as excluded from byte comparisons.
    pub(crate) fn skip_attr(&mut self, at: i64, qname: &str) {
        self.skip.entry(at).or_default().insert(qname.to_string());
    }

    /// startTag returns n's start tag in doc, without the attributes the plan
    /// declared may change on it.
    pub(crate) fn start_tag(&self, n: Node, doc: Document) -> Cow<'static, [u8]> {
        match n.span_in(doc).and_then(|(s, _)| self.skip.get(&s)) {
            None => n.start_tag(),
            Some(names) => n.start_tag_without(&mut |q| names.contains(q)),
        }
    }
}

/// ignorable returns the qualified name and the tokens of root's
/// mc:Ignorable attribute, or "" when it has none.
pub(crate) fn ignorable(root: Node) -> (String, Vec<String>) {
    for a in root.attrs() {
        let Some((prefix, local)) = a.name.split_once(':') else {
            continue;
        };
        if local != "Ignorable" || prefix == "xmlns" {
            continue;
        }
        if root.lookup_prefix(prefix) == Some(MC_URI) {
            return (
                a.name.to_string(),
                gostd::strings::fields(&a.value)
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            );
        }
    }
    (String::new(), Vec::new())
}

impl Verifier<'_> {
    /// checkRoot holds the root element's declared namespace changes to what
    /// was declared: the declarations and the mc:Ignorable attribute are left
    /// out of the byte comparison (skip) and checked here instead.
    pub(crate) fn check_root(
        &mut self,
        orig: Node,
        cur: Node,
        decls: &BTreeMap<String, RootNamespace>,
    ) {
        let s = orig.span().map_or(0, |s| s.0);
        let mut any_ignorable = false;
        for (p, d) in decls {
            any_ignorable = any_ignorable || d.ignorable;
            let q = format!("xmlns:{p}");
            self.skip_attr(s, &q);
            match (orig.attr(&q), cur.attr(&q)) {
                (Some(was), now) if now.as_ref() != Some(&was) => {
                    self.fail(orig, &format!("changed its declaration of {p}"));
                }
                (None, Some(now)) if now != d.uri => {
                    self.fail(
                        orig,
                        &format!(
                            "declares {p} as {}, not the declared {}",
                            gostd::fmt::q(&now),
                            gostd::fmt::q(&d.uri)
                        ),
                    );
                }
                _ => {}
            }
        }
        if !any_ignorable {
            return;
        }
        let (oq, otoks) = ignorable(orig);
        let (cq, ctoks) = ignorable(cur);
        if !oq.is_empty() {
            self.skip_attr(s, &oq);
        }
        if !cq.is_empty() {
            self.skip_attr(s, &cq);
        }
        if !oq.is_empty() && cq.is_empty() {
            self.fail(orig, "lost its mc:Ignorable list");
            return;
        }
        if !oq.is_empty() && cq != oq {
            self.fail(orig, "renamed its mc:Ignorable attribute");
            return;
        }
        let Some(added) = ctoks.strip_prefix(otoks.as_slice()) else {
            self.fail(
                orig,
                "changed the existing entries of its mc:Ignorable list",
            );
            return;
        };
        let mut seen: HashSet<&str> = otoks.iter().map(String::as_str).collect();
        for t in added {
            if !decls.get(t).is_some_and(|d| d.ignorable) || !seen.insert(t) {
                self.fail(
                    orig,
                    &format!("added {t} to its mc:Ignorable list, which no operation declared"),
                );
                return;
            }
        }
    }
}
