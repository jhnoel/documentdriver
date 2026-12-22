use ooxml_ctypes::REL_HYPERLINK;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Linker returns the hyperlink allocator of part: the part's existing
/// external hyperlinks by target, then each one added, so a link costs
/// the same however many came before.
pub fn linker(ws: &Rc<docx_edit::Workspace>, part: &str) -> Rc<dyn Fn(&str) -> std::result::Result<String, gostd::Error>> {
    let (ws, part) = (ws.clone(), part.to_string());
    let links: RefCell<Option<HashMap<String, String>>> = RefCell::new(None);
    Rc::new(move |href| {
        let rels = ws.package().rels(&part)?;
        if links.borrow().is_none() {
            let mut found = HashMap::new();
            for rel in rels.all() {
                if ooxml_ctypes::is(&rel.type_, REL_HYPERLINK) && rel.external() {
                    found.entry(rel.target).or_insert(rel.id);
                }
            }
            *links.borrow_mut() = Some(found);
        }
        if let Some(id) = links.borrow().as_ref().and_then(|l| l.get(href)) {
            return Ok(id.clone());
        }
        ws.core().declare_part(&rels.name());
        let id = rels.add(&ws.rel_type(REL_HYPERLINK), href, true)?;
        if let Some(l) = links.borrow_mut().as_mut() {
            l.insert(href.to_string(), id.clone());
        }
        Ok(id)
    })
}

/// LinkSplitter returns the LinkAnchor of part (Options.LinkAnchor): read
/// shows a link Word stores as a relationship plus a w:anchor as the
/// target, "#" and the anchor, so an href is split back at its last "#"
/// into the relationship target and the anchor. An href that is already
/// the target of one of the part's external hyperlink relationships, or
/// has nothing after its "#", is the target whole; an href that starts
/// with "#" is an internal link (target "").
pub fn link_splitter(ws: &Rc<docx_edit::Workspace>, part: &str) -> Rc<dyn Fn(&str) -> (String, String)> {
    let (ws, part) = (ws.clone(), part.to_string());
    let targets: RefCell<Option<HashSet<String>>> = RefCell::new(None);
    Rc::new(move |href| {
        let whole = || (href.to_string(), String::new());
        let Some((target, anchor)) = href.rsplit_once('#') else {
            return whole();
        };
        if anchor.is_empty() {
            return whole();
        }
        if targets.borrow().is_none() {
            let mut found = HashSet::new();
            if let Ok(rels) = ws.package().rels(&part) {
                for rel in rels.all() {
                    if ooxml_ctypes::is(&rel.type_, REL_HYPERLINK) && rel.external() {
                        found.insert(rel.target);
                    }
                }
            }
            *targets.borrow_mut() = Some(found);
        }
        if targets.borrow().as_ref().is_some_and(|t| t.contains(href)) {
            return whole();
        }
        (target.to_string(), anchor.to_string())
    })
}
