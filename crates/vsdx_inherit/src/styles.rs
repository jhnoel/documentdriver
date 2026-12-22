use crate::*;
use std::rc::Rc;
use vsdx_sheet::Sheet;
use vsdx_vsd::Category;

/// The categories a shape has a style chain of its own for, in order.
pub(crate) const STYLE_CATEGORIES: [Category; 3] = [
    Category::LineCategory,
    Category::FillCategory,
    Category::TextCategory,
];

impl Resolver {
    /// styleCell walks the style chain of category c from style id, at most
    /// MaxStyleDepth steps. Chunk H3.
    pub(crate) fn style_cell_(
        &self,
        c: Category,
        id: u32,
        k: &vsdx_sheet::Lookup,
    ) -> Option<vsdx_sheet::SheetCell> {
        match c {
            Category::PageCategory => {
                return STYLE_CATEGORIES
                    .into_iter()
                    .find_map(|sub| self.style_cell_(sub, id, k));
            }
            Category::NoStyle => return None,
            _ => {}
        }
        let mut found = None;
        self.style_walk(c, id, &mut |sh| {
            if sh.deleted(k.key) {
                return true;
            }
            found = sh.find(k);
            found.is_some()
        });
        found
    }

    /// styleWalk visits the sheets of the style chain of category c from id
    /// in chain order, stopping when visit returns true, when the chain
    /// ends, when a style repeats (a cycle) or when it would pass
    /// MaxStyleDepth sheets. A cycle or an over-long chain is one note and
    /// stops the walk; a style id the document does not hold ends the walk
    /// silently. It reports whether visit stopped it. Chunk H3.
    pub(crate) fn style_walk(
        &self,
        c: Category,
        id: u32,
        visit: &mut dyn FnMut(&Rc<Sheet>) -> bool,
    ) -> bool {
        let Some(at) = STYLE_CATEGORIES.iter().position(|have| *have == c) else {
            // No chain of its own: the walk ends with the first sheet.
            return self.style_sheet(id).is_some_and(|(sh, _)| visit(&sh));
        };
        let last = self.last_chain[at]
            .borrow()
            .as_ref()
            .filter(|(have, _)| *have == id)
            .map(|(_, chain)| chain.clone());
        let chain = last.unwrap_or_else(|| {
            let known = self.chains.borrow().get(&(at, id)).cloned();
            let chain = known.unwrap_or_else(|| {
                let chain = Rc::new(self.style_chain(c, id));
                self.chains.borrow_mut().insert((at, id), chain.clone());
                chain
            });
            self.last_chain[at].replace(Some((id, chain.clone())));
            chain
        });
        if chain.sheets.iter().any(visit) {
            return true;
        }
        if !chain.why.is_empty()
            && let Some(doc) = &self.doc
        {
            let part = doc.part.borrow().clone();
            self.note_once(&part, &chain.why);
        }
        false
    }

    /// style_chain collects the sheets style_walk visits.
    fn style_chain(&self, c: Category, id: u32) -> StyleChain {
        let (mut out, mut visited) = (StyleChain::default(), Vec::new());
        let mut cur = id;
        loop {
            let why = if visited.contains(&cur) {
                "style cycle "
            } else if visited.len() >= MAX_STYLE_DEPTH {
                "style chain too deep "
            } else {
                ""
            };
            if !why.is_empty() {
                out.why = why.to_string() + &chain_text(&visited, cur);
                return out;
            }
            visited.push(cur);
            let Some((sh, ss)) = self.style_sheet(cur) else {
                return out;
            };
            out.sheets.push(sh);
            let Some(parent) = style_parent(&ss, c) else {
                return out;
            };
            cur = parent;
        }
    }

    /// styleSheet returns the memoised sheet and the StyleSheet of style id,
    /// indexing the style sheet once per id. It reports false when the
    /// document holds no style sheet of that id. Chunk H3.
    pub(crate) fn style_sheet(
        &self,
        id: u32,
    ) -> Option<(Rc<vsdx_sheet::Sheet>, Rc<vsdx_doc::StyleSheet>)> {
        let ss = self.doc.as_ref()?.styles.borrow().get(&id)?.clone();
        if let Some(sh) = self.styles.borrow().get(&id) {
            return Some((sh.clone(), ss));
        }
        let (sh, _) = vsdx_sheet::index(ss.node);
        self.styles.borrow_mut().insert(id, sh.clone());
        Some((sh, ss))
    }
}

/// styleParent returns the parent style id of ss of category c, and
/// false when ss names none for c. Chunk H3.
pub(crate) fn style_parent(ss: &vsdx_doc::StyleSheet, c: Category) -> Option<u32> {
    match c {
        Category::LineCategory => ss.has_line.then_some(ss.line_style),
        Category::FillCategory => ss.has_fill.then_some(ss.fill_style),
        Category::TextCategory => ss.has_text.then_some(ss.text_style),
        Category::NoStyle | Category::PageCategory => None,
    }
}

impl Resolver {
    /// noteOnce appends the note (at, reason) to the resolver unless it is
    /// already there, so a cycle met by many cells is noted once. Chunk H3.
    pub(crate) fn note_once(&self, at: &str, reason: &str) {
        let note = vsdx_doc::Note {
            at: at.to_string(),
            reason: reason.to_string(),
        };
        let mut notes = self.notes.borrow_mut();
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
}

/// chainText spells a style chain as its stored ids joined by " -> ",
/// ending with extra. Chunk H3.
pub(crate) fn chain_text(visited: &[u32], extra: u32) -> String {
    let ids: Vec<String> = visited.iter().chain([&extra]).map(u32::to_string).collect();
    ids.join(" -> ")
}
