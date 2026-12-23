use crate::*;
use gostd::fmt::q;
use gostd::{Result, bail};
use ooxml_xmlscan::valid_q_name;

/// Descendants yields the nodes below root in document order. It walks the
/// links: the tree must not change meanwhile.
pub(crate) struct Descendants {
    root: Node,
    at: Option<Node>,
}

impl Iterator for Descendants {
    type Item = Node;

    fn next(&mut self) -> Option<Node> {
        self.at = self.at?.next_within(self.root, true);
        self.at
    }
}

impl Node {
    /// descendants iterates over the nodes below n in document order.
    pub(crate) fn descendants(self) -> Descendants {
        Descendants {
            root: self,
            at: Some(self),
        }
    }

    /// next_within returns the node after n in document order below root:
    /// n's first child when inside is set and it has one, else the next one
    /// outside n.
    pub(crate) fn next_within(self, root: Node, inside: bool) -> Option<Node> {
        if inside && let Some(c) = self.0.first.get() {
            return Some(c);
        }
        let mut n = self;
        while n != root {
            if let Some(next) = n.0.next.get() {
                return Some(next);
            }
            n = n.0.parent.get()?;
        }
        None
    }

    /// Walk calls fn for n and each of its descendants in document order. If fn
    /// returns false, the node's descendants are skipped. It keeps its own
    /// stack, so a tree of any depth walks without recursion.
    pub fn walk(self, fn_: &mut dyn FnMut(Node) -> bool) {
        let mut stack = Vec::new();
        let mut e = self;
        loop {
            if fn_(e)
                && let Some(first) = e.0.first.get()
            {
                // The children as they are now: fn may change them later.
                let mut c = first.0.prev.get();
                while let Some(n) = c.filter(|&n| n != first) {
                    stack.push(n);
                    c = n.0.prev.get();
                }
                e = first;
                continue;
            }
            let Some(next) = stack.pop() else { return };
            e = next;
        }
    }

    /// FindAll returns the descendant elements of n (excluding n) with namespace
    /// URI uri and local name local, in document order.
    pub fn find_all(self, uri: &str, local: &str) -> Vec<Node> {
        self.descendants().filter(|e| e.is(uri, local)).collect()
    }

    /// Find returns the first descendant element of n with namespace URI uri and
    /// local name local, or nil.
    pub fn find(self, uri: &str, local: &str) -> Option<Node> {
        self.descendants().find(|e| e.is(uri, local))
    }

    /// FindQName returns the descendant elements of n whose qualified name is
    /// exactly qname as written, in document order.
    pub fn find_q_name(self, qname: &str) -> Vec<Node> {
        self.descendants()
            .filter(|e| e.0.kind.get() == Kind::ElementNode && e.qname() == qname)
            .collect()
    }

    /// Child returns the first element child of n with namespace URI uri and
    /// local name local, or nil.
    pub fn child(self, uri: &str, local: &str) -> Option<Node> {
        self.elements_seq().find(|c| c.is(uri, local))
    }
}

/// step is one step of a selector.
#[derive(Default)]
pub(crate) struct Step {
    /// preceded by "//"
    pub(crate) deep: bool,
    /// qualified name or "*"
    pub(crate) name: String,
    /// 1-based position among matches, 0 for all
    pub(crate) index: usize,
    /// [@attr='value'] predicate; value may be empty
    pub(crate) attr: String,
    pub(crate) value: String,
    pub(crate) has_attr: bool,
}

impl Document {
    /// Select evaluates a small XPath-like selector against the document:
    ///
    /// ```text
    /// /p:sld/p:cSld/p:spTree/p:sp[2]
    /// //p:cNvPr[@id='4']
    /// //a:off[1]
    /// ```
    ///
    /// Steps are separated by "/" (child) or "//" (descendant). A step is a
    /// qualified name or "*", optionally followed by [n] (1-based position among
    /// the step's matches under one context node) and/or [@attr='value'] or
    /// [@attr]. Prefixes are resolved through the declarations in scope at the
    /// document element and compared by namespace URI; a prefix the document
    /// element does not declare is compared literally.
    pub fn select(self, sel: &str) -> Result<Vec<Node>> {
        let steps = parse_selector(sel)?;
        let root = self.root();
        let mut ctx = vec![self.0];
        for s in steps {
            // The namespace the step's prefix has at the document element.
            let uri = root.and_then(|r| r.lookup_prefix(split_q_name(&s.name).0));
            let mut next = Vec::new();
            for c in ctx {
                let start = next.len();
                if s.deep {
                    next.extend(c.descendants().filter(|&e| s.matches(uri, e)));
                } else {
                    next.extend(c.elements_seq().filter(|&e| s.matches(uri, e)));
                }
                if s.index > 0 {
                    let nth = next[start..].get(s.index - 1).copied();
                    next.truncate(start);
                    next.extend(nth);
                }
            }
            ctx = next;
        }
        Ok(ctx)
    }
}

impl Step {
    /// matches reports whether e is an element that satisfies the selector
    /// step s; uri is the namespace the document element binds the prefix of
    /// the step's name to.
    pub(crate) fn matches(&self, uri: Option<&str>, e: Node) -> bool {
        if e.0.kind.get() != Kind::ElementNode {
            return false;
        }
        if self.name != "*" {
            if split_q_name(&self.name).1 != e.local() {
                return false;
            }
            let same = match uri {
                Some(uri) => e.space() == uri,
                None => e.qname() == self.name,
            };
            if !same {
                return false;
            }
        }
        !self.has_attr
            || e.attr(&self.attr)
                .is_some_and(|v| self.value.is_empty() || v == self.value)
    }
}

/// parseSelector parses selector sel into steps, returning an error for malformed selectors.
pub(crate) fn parse_selector(sel: &str) -> Result<Vec<Step>> {
    let with_axis;
    let mut sel = sel;
    if !sel.starts_with('/') {
        with_axis = format!("//{sel}");
        sel = &with_axis;
    }
    let mut steps = Vec::new();
    while !sel.is_empty() {
        let mut s = Step::default();
        if let Some(rest) = sel.strip_prefix("//") {
            s.deep = true;
            sel = rest;
        } else if let Some(rest) = sel.strip_prefix('/') {
            sel = rest;
        } else {
            bail!("tree: selector: expected / at {}", q(sel));
        }
        let mut end = sel.find('/');
        if sel.find('[').is_some_and(|b| end.is_none_or(|e| b < e)) {
            // Predicates may contain '/', so find the closing bracket(s).
            let mut depth = 0i64;
            end = sel.bytes().position(|c| {
                match c {
                    b'[' => depth += 1,
                    b']' => depth -= 1,
                    _ => {}
                }
                c == b'/' && depth == 0
            });
        }
        let (part, rest) = sel.split_at(end.unwrap_or(sel.len()));
        sel = rest;
        let (name, mut preds) = part.split_at(part.find('[').unwrap_or(part.len()));
        while !preds.is_empty() {
            let Some(inner) = preds.strip_prefix('[') else {
                bail!("tree: selector: bad predicate {}", q(preds));
            };
            let Some((body, rest)) = inner.split_once(']') else {
                bail!("tree: selector: unclosed predicate {}", q(preds));
            };
            preds = rest;
            if let Some(body) = body.strip_prefix('@') {
                s.has_attr = true;
                match body.split_once('=') {
                    Some((attr, value)) => {
                        s.attr = attr.to_string();
                        s.value = value.trim_matches(['\'', '"']).to_string();
                    }
                    None => s.attr = body.to_string(),
                }
                continue;
            }
            match gostd::strconv::atoi(body) {
                Ok(n) if n >= 1 => s.index = usize::try_from(n).unwrap_or(usize::MAX),
                _ => bail!("tree: selector: bad index {}", q(body)),
            }
        }
        if name != "*" && !valid_q_name(name) {
            bail!("tree: selector: bad name {}", q(name));
        }
        s.name = name.to_string();
        steps.push(s);
    }
    if steps.is_empty() {
        bail!("tree: empty selector");
    }
    Ok(steps)
}
