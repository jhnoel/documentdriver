use crate::*;
use gostd::{Error, Result, errorf};
use ooxml_tree::Node;
use std::rc::Rc;

/// Options are the read options of the command line.
#[derive(Clone, Default)]
pub struct Options {
    /// Units is "pt" (default) or "in".
    pub units: String,
    /// Detail is "", "sites" or "full".
    pub detail: String,
    /// IDs keeps only these objects and their descendants.
    pub ids: Vec<String>,
    /// Region keeps objects whose box intersects x, y, w, h (view units).
    pub region: Option<[f64; 4]>,
    /// Checkpoint, when not nil, is passed to model.Options.Checkpoint:
    /// the memory gate's mark inside the page build (chunk RM2; field
    /// landed by the designer). The CLI leaves it nil.
    pub checkpoint: Option<Checkpoint>,
}

/// Summary is read without --page or --master.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub struct Summary {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "pages")]
    pub pages: Vec<PageEntry>,
    #[tag(json = "masters")]
    pub masters: Vec<MasterEntry>,
    /// Properties are the core properties docProps/core.xml holds, by key
    /// (coreprops.Fields; only those present, {} when none); a part that
    /// cannot be read is a note.
    #[tag(json = "properties")]
    pub properties: std::collections::BTreeMap<String, String>,
    /// Hazards are those of the document: stale_values when it asks Visio
    /// to recalculate on open (RecalcDocument), as cached values may then
    /// be out of date.
    #[tag(json = "hazards")]
    pub hazards: Vec<HazardJSON>,
    #[tag(json = "notes")]
    pub notes: Vec<Note>,
}

/// PageEntry is one page of the summary, in pages.xml order.
#[derive(Clone, Debug, Default, PartialEq, godrive::ToJson)]
pub struct PageEntry {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "background,omitempty")]
    pub background: bool,
    #[tag(json = "background_page,omitempty")]
    pub back_page: String,
    #[tag(json = "size,omitempty")]
    pub size: Vec<gostd::json::Number>,
    #[tag(json = "orientation,omitempty")]
    pub orientation: String,
    #[tag(json = "print_orientation,omitempty")]
    pub print_orientation: String,
    /// Objects is nil when the page part cannot be found or read: the
    /// count is not derived, and a note says why.
    #[tag(json = "objects,omitempty")]
    pub objects: Option<i64>,
}

/// MasterEntry is one master of the summary, in masters.xml order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct MasterEntry {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "name_u,omitempty")]
    pub name_u: String,
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
    /// Objects is nil when the master part cannot be found or read.
    #[tag(json = "objects,omitempty")]
    pub objects: Option<i64>,
}

/// Note is contract section 4's {at, reason}.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Note {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "reason")]
    pub reason: String,
}

/// Checkpoint is called at points of a page build with their name.
pub type Checkpoint = Rc<dyn Fn(&str)>;

impl From<vsdx_doc::Note> for Note {
    fn from(n: vsdx_doc::Note) -> Note {
        Note {
            at: n.at,
            reason: n.reason,
        }
    }
}

/// Document reads the summary of the package in input. Page object
/// counts come from a streaming tree.Scan of each page (no tree kept).
/// Chunk R1.
pub fn document<'a>(input: impl Into<Input<'a>>, base: &str) -> Result<Summary> {
    let (pkg, d, r) = open_doc(input)?;
    let mut sum = Summary {
        base: base.into(),
        ..Summary::default()
    };
    if d.recalc.get() {
        sum.hazards.push(HazardJSON {
            kind: "stale_values".into(),
            at: "document".into(),
            detail: "the drawing asks Visio to recalculate it on opening".into(),
            ..HazardJSON::default()
        });
    }
    sum.notes
        .extend(d.notes.borrow().iter().cloned().map(Note::from));
    for e in d.pages.borrow().iter() {
        let p = vsdx_model::page_sheet(Some(&d), &r, Some(e));
        let mut entry = PageEntry {
            id: p.id.borrow().clone(),
            name: p.name.borrow().clone(),
            background: p.background.get(),
            back_page: p.back_page.borrow().clone(),
            orientation: p.orientation.borrow().clone(),
            print_orientation: p.print_orientation.borrow().clone(),
            ..PageEntry::default()
        };
        if p.has_size.get() {
            entry.size = [p.w.get(), p.h.get()]
                .map(|v| vsdx_vsd::show_inches(v, false).into())
                .into();
        }
        entry.objects = sum.count(&pkg, &entry.id, &e.part, vsdx_vsd::ELEM_PAGE_CONTENTS);
        sum.notes.extend(p.notes.take().into_iter().map(Note::from));
        sum.pages.push(entry);
    }
    for m in d.masters.borrow().iter() {
        let mut entry = MasterEntry {
            id: vsdx_vsd::master_id(m.id),
            name: m.name.clone(),
            hidden: m.hidden,
            ..MasterEntry::default()
        };
        if m.name_u != m.name {
            entry.name_u = m.name_u.clone();
        }
        entry.objects = sum.count(&pkg, &entry.id, &m.part, vsdx_vsd::ELEM_MASTER_CONTENTS);
        sum.masters.push(entry);
    }
    sum.notes.extend(r.notes().into_iter().map(Note::from));
    let (props, _, notes) = ooxml_coreprops::read(&pkg);
    sum.properties = props
        .map()
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    sum.notes.extend(notes.into_iter().map(|n| Note {
        at: n.at,
        reason: n.reason,
    }));
    Ok(sum)
}

impl Summary {
    /// count returns the number of objects in the page or master part of
    /// the entry id, none (and a note, when it has a part) when that is not
    /// derived.
    fn count(&mut self, pkg: &Rc<opc::Package>, id: &str, part: &str, root: &str) -> Option<i64> {
        if part.is_empty() {
            return None;
        }
        match count_objects(pkg, part, root) {
            Ok(n) => Some(n),
            Err(err) => {
                self.notes.push(Note {
                    at: id.into(),
                    reason: format!("unreadable: {}", cli::explain(&err)),
                });
                None
            }
        }
    }
}

/// wrapPart names part in err's context without adding a second
/// "vsdx:" when err already carries one: the part context alone is
/// wrapped as "<part>: <err>" then. Chunk MF6.
pub(crate) fn wrap_part(part: &str, err: Error) -> Error {
    if err.to_string().starts_with("vsdx:") {
        return errorf!(wrap err; "{part}: {err}");
    }
    errorf!(wrap err; "vsdx: {part}: {err}")
}

/// countObjects counts the Shape elements of the part at part in pkg
/// with a streaming tree.ScanString, dropping the part's cached bytes
/// after (Part.Forget) so one page is held at a time. Chunk R1. A part
/// whose root is not root (PageContents or MasterContents) in a Visio
/// main namespace is an error, as the page and master readers report
/// it, never a count.
pub(crate) fn count_objects(pkg: &Rc<opc::Package>, part: &str, root: &str) -> Result<i64> {
    let pt = pkg.part(part).map_err(|err| wrap_part(part, err))?;
    let Some(s) = vsdx_doc::original_text(pt.as_ref()).map_err(|err| wrap_part(part, err))? else {
        gostd::bail!("vsdx: {part} has no original bytes");
    };
    let mut c = ShapeCounter {
        part: part.into(),
        root: root.into(),
        ..ShapeCounter::default()
    };
    let done = ooxml_tree::scan_string(s, &mut c);
    pt.forget();
    match done {
        Ok(()) => Ok(c.count),
        Err(err) if err.is(&c.not_root()) => Err(c.not_root()),
        Err(err) => Err(wrap_part(part, err)),
    }
}

/// shapeCounter counts Shape elements in a tree.Scan visitor, resolving
/// namespaces through a tree.NSStack (Scan reports nodes without their
/// ancestors' declarations). Chunk R1.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShapeCounter {
    pub(crate) ns: ooxml_tree::NSStack,
    /// part and root are the part scanned and the root element it must
    /// have in a Visio main namespace.
    pub(crate) part: String,
    pub(crate) root: String,
    /// errRoot is the error Start returns for another root, made once
    /// (notRoot), so countObjects tells it from the scanner's own.
    pub(crate) err_root: Option<Error>,
    /// count is the Shape elements in a Visio main namespace seen so far.
    pub(crate) count: i64,
    /// depth is the open elements; deletedAt is the depth of the open
    /// deleted shape (vsd.Deleted) whose subtree is not counted, 0 when
    /// none is open.
    pub(crate) depth: i64,
    pub(crate) deleted_at: i64,
}

impl ooxml_tree::Visitor for ShapeCounter {
    /// Start records the namespace declarations of element n, refuses a
    /// root other than c.root in a Visio main namespace, and counts n
    /// when it is a Shape in a Visio main namespace, leaving out a deleted
    /// shape and everything under it (they are not objects).
    fn start(&mut self, n: Node) -> Result<()> {
        self.ns.push(n);
        self.depth += 1;
        let local = n.local();
        if self.depth == 1 && (local != self.root || !vsdx_vsd::is_main(self.ns.space(n))) {
            return Err(self.not_root());
        }
        if self.deleted_at == 0
            && local == vsdx_vsd::ELEM_SHAPE
            && vsdx_vsd::is_main(self.ns.space(n))
        {
            if vsdx_vsd::deleted(n) {
                self.deleted_at = self.depth;
            } else {
                self.count += 1;
            }
        }
        Ok(())
    }

    /// End drops the namespace declarations of the innermost element and
    /// closes the deleted shape's subtree when it ends.
    fn end(&mut self, _: Node) -> Result<()> {
        self.ns.pop();
        if self.depth == self.deleted_at {
            self.deleted_at = 0;
        }
        self.depth -= 1;
        Ok(())
    }

    /// Leaf ignores a non-element node.
    fn leaf(&mut self, _: Node) -> Result<()> {
        Ok(())
    }
}

impl ShapeCounter {
    /// notRoot returns the error of a part whose root is not c.root in a
    /// Visio main namespace, the same value on every call.
    pub(crate) fn not_root(&mut self) -> Error {
        let (part, root) = (&self.part, &self.root);
        self.err_root
            .get_or_insert_with(|| errorf!("vsdx: {part} is not a {root} part"))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part's error carries one "vsdx:" prefix.
    #[test]
    fn one_prefix() {
        let wrapped = |msg: &str| wrap_part("/visio/pages/page1.xml", errorf!("{msg}")).to_string();
        assert_eq!(wrapped("bad"), "vsdx: /visio/pages/page1.xml: bad");
        assert_eq!(wrapped("vsdx: bad"), "/visio/pages/page1.xml: vsdx: bad");
    }

    /// The root error is one value.
    #[test]
    fn root_error() {
        let mut c = ShapeCounter {
            part: "/p.xml".into(),
            root: "PageContents".into(),
            ..Default::default()
        };
        let err = c.not_root();
        assert_eq!(err.to_string(), "vsdx: /p.xml is not a PageContents part");
        assert!(err.is(&c.not_root()));
    }
}
