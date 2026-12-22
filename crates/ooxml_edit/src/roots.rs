use crate::*;
use gostd::strings::fields;
use gostd::{Result, errorf};
use ooxml_tree::{Document, Node};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

// Root declarations the plan added. EnsureRootNamespace records, per
// part, each namespace declaration it adds to the root element, the
// mc declaration it adds for a new mc:Ignorable list, and each prefix it
// appends to that list. DropUnusedRootNamespaces takes back, after the
// last operation, those that nothing in the part uses any more (a w14
// declared for an inserted paragraph that a later operation deleted), so
// that a plan whose content changes cancel out writes nothing
// (docs/design.md R2(a)). Declarations and list entries the input had
// are never touched.

/// rootRecord is what this plan added to one part's root element.
#[derive(Clone, Debug)]
pub(crate) struct RootRecord {
    /// root is the element the additions were made on; a part whose tree
    /// was replaced since is left alone.
    pub(crate) root: Node,
    /// decls are the prefixes whose xmlns:prefix declaration the plan
    /// added, in the order added (the mc prefix of a new list included).
    pub(crate) decls: RefCell<Vec<String>>,
    /// list is the qualified name of the root's mc:Ignorable attribute
    /// when the plan appended to it or made it, and tokens the prefixes
    /// it appended there, in order.
    pub(crate) list: RefCell<String>,
    pub(crate) tokens: RefCell<Vec<String>>,
    /// mc is the prefix of the markup-compatibility declaration the plan
    /// added for a list it made, "" when it added none.
    pub(crate) mc: RefCell<String>,
}

impl Workspace {
    /// rootRecordFor returns the record of part's root element root, making
    /// it when absent or when the part's root has changed since.
    pub(crate) fn root_record_for(&self, part: &str, root: Node) -> Rc<RootRecord> {
        let mut roots = self.roots.borrow_mut();
        let new = || {
            Rc::new(RootRecord {
                root,
                decls: RefCell::default(),
                list: RefCell::default(),
                tokens: RefCell::default(),
                mc: RefCell::default(),
            })
        };
        let r = roots.entry(plan::part_key(part)).or_insert_with(new);
        if r.root != root {
            *r = new();
        }
        r.clone()
    }
}

/// add_new appends s to v unless v has it.
fn add_new(v: &RefCell<Vec<String>>, s: &str) {
    let mut v = v.borrow_mut();
    if !v.iter().any(|x| x == s) {
        v.push(s.to_string());
    }
}

impl RootRecord {
    /// noteDecl records that the plan declared prefix on part's root.
    pub(crate) fn note_decl(&self, prefix: &str) {
        add_new(&self.decls, prefix);
    }

    /// noteToken records that the plan appended prefix to the root's
    /// mc:Ignorable list named list.
    pub(crate) fn note_token(&self, list: &str, prefix: &str) {
        *self.list.borrow_mut() = list.to_string();
        add_new(&self.tokens, prefix);
    }
}

impl Workspace {
    /// DropUnusedRootNamespaces takes back, in every part whose root element
    /// this plan gave a namespace declaration or an mc:Ignorable entry, each
    /// such addition nothing needs any more:
    ///
    ///   - an mc:Ignorable entry the plan appended, when nothing the plan made
    ///     uses its prefix: no element it made, and no attribute whose value
    ///     is not the input's, has the prefix in its name or in a
    ///     markup-compatibility list (Requires, ProcessContent and the like).
    ///     The input's own uses never needed the entry, since it lacked it;
    ///   - a declaration the plan added, when no element or attribute name of
    ///     the part, nor any markup-compatibility list outside the root's own
    ///     mc:Ignorable, uses its prefix where it resolves to the root's
    ///     declaration (a use under a nearer declaration of the prefix does
    ///     not count);
    ///   - the mc:Ignorable attribute and the mc declaration the plan made for
    ///     it, once the list holds none of the plan's entries.
    ///
    /// What is taken back is restored to the input's bytes
    /// (tree.Node.RestoreAttr): with nothing left to keep, the root reads byte
    /// for byte as the input's. Declarations and entries the input had are
    /// never touched. Each part with a record is walked once; a part the plan
    /// deleted, or whose tree was replaced since, is skipped. A format calls
    /// it after its last operation, before anything that decides whether the
    /// plan wrote a part (its own id repairs, ChangedParts).
    pub fn drop_unused_root_namespaces(&self) -> Result<()> {
        let roots = self.roots.borrow().clone();
        for (k, r) in roots {
            if !self.pkg.as_ref().is_some_and(|pkg| pkg.has(&k)) {
                continue;
            }
            let doc = self.tree(&k)?;
            if doc.root() != Some(r.root) {
                continue;
            }
            if let Err(e) = r.take_back(&r.uses_in(doc)) {
                return Err(errorf!(wrap e; "edit: {k}: {e}"));
            }
        }
        Ok(())
    }
}

impl RootRecord {
    /// take_back takes back the record's additions that u shows nothing needs, as
    /// DropUnusedRootNamespaces says.
    pub(crate) fn take_back(&self, u: &Uses) -> Result<()> {
        let root = self.root;
        let list = self.list.borrow().clone();
        let tokens = self.tokens.borrow().clone();
        let kept: Vec<String> = tokens
            .iter()
            .filter(|t| u.made.contains(*t))
            .cloned()
            .collect();
        if !list.is_empty() && kept.len() < tokens.len() {
            if kept.is_empty() {
                root.restore_attr(&list);
            } else {
                // The list keeps the input's entries (none when the plan
                // made it) and the plan's that are still used.
                let orig = root.original_attr(&list).unwrap_or_default();
                let mut all = fields(&orig);
                all.extend(kept.iter().map(String::as_str));
                root.set_attr(&list, &all.join(" "))?;
            }
            *self.tokens.borrow_mut() = kept.clone();
        }
        let list_gone = !list.is_empty() && kept.is_empty() && root.attr(&list).is_none();
        for p in self.decls.borrow().iter() {
            if u.root.contains(p) || kept.contains(p) || (*p == *self.mc.borrow() && !list_gone) {
                continue;
            }
            root.restore_attr(&format!("xmlns:{p}"));
        }
        Ok(())
    }
}

/// is_mc_list reports whether local names a markup-compatibility attribute
/// whose value lists prefixes or qualified names (ECMA-376 Part 3): a
/// prefix it names is in use.
fn is_mc_list(local: &str) -> bool {
    matches!(
        local,
        "Ignorable"
            | "ProcessContent"
            | "MustUnderstand"
            | "Requires"
            | "PreserveElements"
            | "PreserveAttributes"
    )
}

/// uses are the prefixes a part's content uses, as
/// DropUnusedRootNamespaces weighs them: root, the uses that resolve to a
/// declaration on the root element, and made, the uses the plan made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Uses {
    pub(crate) root: HashSet<String>,
    pub(crate) made: HashSet<String>,
}

impl Uses {
    /// note records a use of prefix p.
    fn note(&mut self, p: &str, shadowed: &[String], made: bool) {
        if !self.root.contains(p) && !shadowed.iter().any(|s| s == p) {
            self.root.insert(p.to_string());
        }
        if made && !self.made.contains(p) {
            self.made.insert(p.to_string());
        }
    }
}

impl RootRecord {
    /// usesIn walks the record's part doc once and returns its uses. The
    /// root's own list attribute is left out: its entries are what is being
    /// decided.
    pub(crate) fn uses_in(&self, doc: Document) -> Uses {
        let mut u = Uses::default();
        let list = self.list.borrow().clone();
        // Each element with the record's prefixes a nearer element declares.
        let mut stack: Vec<(Node, Rc<Vec<String>>)> = vec![(self.root, Rc::default())];
        while let Some((e, mut shadowed)) = stack.pop() {
            if e != self.root {
                shadowed = self.shadowing(e, shadowed);
            }
            let input = e.span_in(doc).is_some();
            let changed = e.modified();
            u.note(e.prefix(), &shadowed, !input);
            for name in e.attr_names_seq() {
                let (p, local) = match name.split_once(':') {
                    Some((p, local)) => (Some(p), local),
                    None => (None, name),
                };
                if name == "xmlns" || p == Some("xmlns") || (e == self.root && name == list) {
                    continue;
                }
                let made = !input || (changed && !same_as_input(e, name));
                if let Some(p) = p {
                    u.note(p, &shadowed, made);
                }
                if is_mc_list(local) {
                    let v = e.attr(name).unwrap_or_default();
                    for tok in fields(&v) {
                        u.note(tok.split(':').next().unwrap_or(tok), &shadowed, made);
                    }
                }
            }
            for c in e.elements_seq() {
                stack.push((c, shadowed.clone()));
            }
        }
        u
    }

    /// shadowing returns the record's prefixes that element e or an element
    /// above it (below the root) declares, given those of e's parent: a use
    /// of one of them inside e does not resolve to the root. It returns
    /// above itself, unchanged, when e declares none of them.
    pub(crate) fn shadowing(&self, e: Node, above: Rc<Vec<String>>) -> Rc<Vec<String>> {
        let mut out = above;
        let decls = self.decls.borrow();
        e.declarations(&mut |prefix, _| {
            if decls.iter().any(|d| d == prefix) && !out.iter().any(|s| s == prefix) {
                Rc::make_mut(&mut out).push(prefix.to_string());
            }
        });
        out
    }
}

/// sameAsInput reports whether attribute name of input element e holds
/// the value it held in the input.
pub(crate) fn same_as_input(e: Node, name: &str) -> bool {
    match e.original_attr(name) {
        Some(orig) => *e.attr(name).unwrap_or_default() == *orig,
        None => false,
    }
}
