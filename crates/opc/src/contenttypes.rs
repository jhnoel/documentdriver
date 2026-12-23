use crate::*;
use gostd::strings::equal_fold;
use gostd::{Error, ErrorValue, Result};
use ooxml_tree::{Document, Kind, Node, SyntaxError};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// ContentTypes is the [Content_Types].xml stream, edited through its tree.
/// Element and attribute names are matched in the namespace of the stream's
/// own root element.
pub struct ContentTypes {
    pub(crate) doc: Document,
    /// The root is None when it is not Types: reads find nothing, writes
    /// fail.
    pub(crate) root: Option<Node>,
    pub(crate) ns: &'static str,
    /// badRoot is the root element's name as written ("(none)" for no
    /// root) when root is None.
    pub(crate) bad_root: String,
    /// idx answers lookups while the stream is unmodified (see index).
    pub(crate) idx: RefCell<Option<Rc<CtIndex>>>,
}

/// ctIndex maps the stream's Override part names (by PartKey) and Default
/// extensions (by casefold.Simple, which equates exactly the strings
/// strings.EqualFold does) to the first element of each in document order.
#[derive(Default)]
pub(crate) struct CtIndex {
    pub(crate) overrides: HashMap<String, Node>,
    pub(crate) defaults: HashMap<String, Node>,
}

gostd::sentinel! {
    /// ErrContentTypes is returned when an operation would have to register a
    /// part's type in a content types stream whose root is not Types. The
    /// stream itself is never a reason to fail a save: a plan that adds no
    /// part copies it through byte for byte. Operations that add parts check
    /// RegistersTypes before doing any work.
    pub fn err_content_types = "opc: the content types stream's root is not Types, so no part can be registered in it"
}

impl Package {
    /// RegistersTypes reports, before any work is done, whether parts can be
    /// registered in the package's content types stream: nil, or an error
    /// wrapping ErrContentTypes for a stream whose root is not Types (or one
    /// that does not parse). An operation that would add a part calls it first
    /// and refuses up front.
    pub fn registers_types(&self) -> Result<()> {
        let ct = self.content_types().map_err(
            |e| gostd::errorf!(wrap err_content_types(), e; "{}: {e}", err_content_types()),
        )?;
        ct.types_root().map(drop)
    }
}

/// ContentTypesError is the error for a content types stream no part can
/// be registered in: one whose root is not Types (Root names it), or one
/// that is missing or does not parse (Err; ContentTypes returns it then). It matches
/// ErrContentTypes with errors.Is.
#[derive(Clone, Debug, Default)]
pub struct ContentTypesError {
    /// Root is the root element's name as written, "(none)" for a
    /// stream without one; "" when the stream does not parse.
    pub root: String,
    /// Err is why the stream does not parse; nil when it parses.
    pub err: Option<Error>,
}

impl ErrorValue for ContentTypesError {
    fn message(&self) -> String {
        self.err
            .as_ref()
            .unwrap_or(&err_content_types())
            .to_string()
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        self.err.iter().cloned().collect()
    }
    fn is_target(&self, target: &Error) -> bool {
        target.same(&err_content_types())
    }
    fn explain(&self) -> Option<String> {
        Some(self.detail())
    }
}

impl ContentTypesError {
    /// Detail says what is wrong with the stream in words for a reader of
    /// the contract's errors: no package prefix, no file path.
    pub fn detail(&self) -> String {
        let Some(err) = &self.err else {
            return format!(
                "the content types stream /[Content_Types].xml has the root {}, not Types",
                self.root
            );
        };
        let syntax = err.with_as(|se: &SyntaxError| {
            format!(
                "the content types stream /[Content_Types].xml is not well-formed XML (line {}: {})",
                se.line, se.msg
            )
        });
        match syntax {
            Some(why) => why,
            None if err.is(&err_no_part()) => {
                "the package has no content types stream /[Content_Types].xml".to_string()
            }
            None => "the content types stream /[Content_Types].xml cannot be read".to_string(),
        }
    }
}

impl Package {
    /// ContentTypes parses and returns the package's content types stream. A
    /// stream that is missing or does not parse is a *ContentTypesError
    /// (errors.Is ErrContentTypes; a missing one also ErrNoPart), unless
    /// reading it tripped a safety limit (ErrLimit).
    pub fn content_types(&self) -> Result<Rc<ContentTypes>> {
        if let Some(ct) = &*self.ct.borrow() {
            return Ok(ct.clone());
        }
        let fail = |e: Error| {
            Error::of(ContentTypesError {
                err: Some(e),
                ..Default::default()
            })
        };
        let m = self.present(CONTENT_TYPES_NAME).map_err(fail)?;
        let doc = m
            .tree()
            .map_err(|e| if e.is(&err_limit()) { e } else { fail(e) })?;
        let root = doc.root().filter(|r| r.local() == "Types");
        let mut bad_root = String::new();
        if root.is_none() {
            // A pre-existing defect: the stream reads as declaring nothing, and
            // writing into it is refused (ErrContentTypes).
            bad_root = doc
                .root()
                .map_or("(none)".to_string(), |r| format!("<{}>", r.name()));
            self.notes.borrow_mut().push(format!(
                "content types root is {bad_root}, not Types: no content types are read from it"
            ));
        }
        let ns = root.map_or("", |r| r.space());
        let ct = Rc::new(ContentTypes {
            doc,
            root,
            ns,
            bad_root,
            idx: RefCell::default(),
        });
        *self.ct.borrow_mut() = Some(ct.clone());
        Ok(ct)
    }
}

impl ContentTypes {
    /// types_root returns the stream's Types element, or the error for a
    /// stream without one.
    fn types_root(&self) -> Result<Node> {
        self.root.ok_or_else(|| {
            Error::of(ContentTypesError {
                root: self.bad_root.clone(),
                err: None,
            })
        })
    }

    /// index returns the stream's index, building it on the first call, while
    /// the stream's tree is unmodified, and nil once anything in it changed.
    /// A tree's modified mark is set by every edit, whoever makes it (these
    /// methods or a direct edit of the part's tree), and is never cleared, so
    /// an index built from an unmodified tree is exact for as long as the tree
    /// stays unmodified: n lookups on a stream that nothing edits cost one
    /// walk instead of n. Once modified, lookups walk the children (find).
    pub(crate) fn index(&self) -> Option<Rc<CtIndex>> {
        let root = self.root.filter(|_| !self.doc.modified());
        let Some(root) = root else {
            self.idx.take();
            return None;
        };
        if let Some(x) = &*self.idx.borrow() {
            return Some(x.clone());
        }
        let mut x = CtIndex::default();
        for e in root.elements_seq() {
            if e.is(self.ns, "Override") {
                x.overrides
                    .entry(part_key(&e.attr("PartName").unwrap_or_default()))
                    .or_insert(e);
            } else if e.is(self.ns, "Default") {
                x.defaults
                    .entry(casefold::simple(&e.attr("Extension").unwrap_or_default()))
                    .or_insert(e);
            }
        }
        let x = Rc::new(x);
        *self.idx.borrow_mut() = Some(x.clone());
        Some(x)
    }

    /// find returns the first child of the root named local whose attribute
    /// key matches val under eq, walking the children without building a list
    /// of them.
    pub(crate) fn find(
        &self,
        local: &str,
        key: &str,
        val: &str,
        eq: fn(&str, &str) -> bool,
    ) -> Option<Node> {
        self.root?
            .elements_seq()
            .find(|e| e.is(self.ns, local) && eq(&e.attr(key).unwrap_or_default(), val))
    }
}

/// sameKey reports whether part name attr has PartKey key. For ASCII
/// names, where PartKey lowers only the ASCII letters, it compares without
/// allocating.
pub(crate) fn same_key(attr: &str, key: &str) -> bool {
    if !ascii::valid(attr) || !ascii::valid(key) {
        return part_key(attr) == key;
    }
    if !attr.starts_with('/') {
        return key
            .strip_prefix('/')
            .is_some_and(|key| ascii::equal_fold(attr, key));
    }
    ascii::equal_fold(attr, key)
}

impl ContentTypes {
    /// defaultEl returns the Default element for ext (compared
    /// case-insensitively), or nil when absent or the stream is bad.
    pub(crate) fn default_el(&self, ext: &str) -> Option<Node> {
        match self.index() {
            Some(x) => x.defaults.get(casefold::simple(ext).as_str()).copied(),
            None => self.find("Default", "Extension", ext, equal_fold),
        }
    }

    /// Default returns the content type registered for a file extension
    /// (compared case-insensitively).
    pub fn default(&self, ext: &str) -> Option<Cow<'static, str>> {
        self.default_el(ext)
            .map(|e| e.attr("ContentType").unwrap_or_default())
    }

    /// overrideEl returns the Override element for name, or nil when absent or the stream is bad.
    pub(crate) fn override_el(&self, name: &str) -> Option<Node> {
        let key = part_key(name);
        match self.index() {
            Some(x) => x.overrides.get(&key).copied(),
            None => self.find("Override", "PartName", &key, same_key),
        }
    }

    /// Override returns the content type given to a part by an Override.
    pub fn override_(&self, name: &str) -> Option<Cow<'static, str>> {
        self.override_el(name)?.attr("ContentType")
    }

    /// Lookup returns a part's content type: its Override, else the Default for
    /// its extension.
    pub fn lookup(&self, name: &str) -> Option<Cow<'static, str>> {
        self.override_(name)
            .or_else(|| self.default(extension(name)))
    }

    /// SetOverride sets a part's Override, adding one after the last Override
    /// (or the last child) if there is none.
    pub fn set_override(&self, name: &str, content_type: &str) -> Result<()> {
        self.types_root()?;
        if let Some(e) = self.override_el(name) {
            return e.set_attr("ContentType", content_type);
        }
        self.insert("Override", "PartName", &rooted(name), content_type)?;
        Ok(())
    }

    /// set_overrides gives each of the parts names the type content_type, as
    /// set_override does unless the Default of its extension gives it, with
    /// one walk over the stream for all of them, to find the Overrides there
    /// are and the place of a new one.
    pub(crate) fn set_overrides<'a>(
        &self,
        names: impl Iterator<Item = &'a str>,
        content_type: &str,
    ) -> Result<()> {
        let root = self.types_root()?;
        let mut there = HashMap::new();
        let mut last = None;
        for e in root.elements_seq().filter(|e| e.is(self.ns, "Override")) {
            there
                .entry(part_key(&e.attr("PartName").unwrap_or_default()))
                .or_insert(e);
            last = Some(e);
        }
        let mut defaults = HashMap::new();
        for name in names {
            let ext = extension(name);
            let is_default = *(defaults.entry(ext))
                .or_insert_with(|| self.default(ext).unwrap_or_default() == content_type);
            if is_default {
                continue;
            }
            match there.get(&part_key(name)) {
                Some(e) => e.set_attr("ContentType", content_type)?,
                None => {
                    let name = rooted(name);
                    last = Some(match last {
                        Some(e) => {
                            let el = self.new_el("Override", "PartName", &name, content_type)?;
                            root.insert_after(el, e)?;
                            el
                        }
                        None => self.insert("Override", "PartName", &name, content_type)?,
                    });
                }
            }
        }
        Ok(())
    }

    /// SetDefault sets the Default for an extension, adding one after the last
    /// Default if there is none.
    pub fn set_default(&self, ext: &str, content_type: &str) -> Result<()> {
        self.types_root()?;
        if let Some(e) = self.default_el(ext) {
            return e.set_attr("ContentType", content_type);
        }
        self.insert("Default", "Extension", ext, content_type)?;
        Ok(())
    }

    /// insert adds <local key="val" ContentType="ct"/> after the last sibling of
    /// the same kind, else after the last element child.
    pub(crate) fn insert(&self, local: &str, key: &str, val: &str, ct: &str) -> Result<Node> {
        let el = self.new_el(local, key, val, ct)?;
        insert_after_last(self.types_root()?, el, &mut |e| e.is(self.ns, local))?;
        Ok(el)
    }

    /// new_el makes the element local that gives val, the value of its
    /// attribute key, the type ct. It is not in the stream yet.
    fn new_el(&self, local: &str, key: &str, val: &str, ct: &str) -> Result<Node> {
        let root = self.types_root()?;
        let el = ooxml_tree::new_element(self.ns, root.prefix(), local)?;
        el.set_attr(key, val)?;
        el.set_attr("ContentType", ct)?;
        Ok(el)
    }

    /// RemoveDefault removes the Default for an extension (compared
    /// case-insensitively). It reports whether there was one.
    pub fn remove_default(&self, ext: &str) -> bool {
        self.default_el(ext).is_some_and(|e| e.remove().is_ok())
    }

    /// RemoveOverride removes a part's Override. It reports whether there was
    /// one.
    pub fn remove_override(&self, name: &str) -> bool {
        self.override_el(name).is_some_and(|e| e.remove().is_ok())
    }
}

/// insertAfterLast inserts el after the last element child of parent that
/// satisfies like, else after the last element child, else as the first
/// child.
pub(crate) fn insert_after_last(
    parent: Node,
    el: Node,
    like: &mut dyn FnMut(Node) -> bool,
) -> Result<()> {
    let mut last_any = None;
    let mut next = parent.last_child();
    while let Some(e) = next {
        next = e.prev_sibling();
        if e.kind() != Kind::ElementNode {
            continue;
        }
        if like(e) {
            return parent.insert_after(el, e);
        }
        last_any = last_any.or(Some(e));
    }
    match last_any {
        Some(e) => parent.insert_after(el, e),
        None => parent.append_child(el),
    }
}
