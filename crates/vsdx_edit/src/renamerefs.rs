use crate::*;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// newText is the new formula or SubAddress of a cell renameRefs rewrites.
struct NewText {
    at: Rc<str>,
    attr: &'static str,
    text: String,
}

/// The new texts of one part, by the place of their cell in it.
type NewTexts = BTreeMap<i64, NewText>;

impl Workspace {
    /// renameRefs rewrites what names page i of the drawing's pages by its
    /// name (its Name or its NameU) to name it name: formulas and hyperlinks
    /// into the drawing (scanPageNames). Call it before the page is renamed. It
    /// returns the addresses of the page shapes and pages it rewrote, once
    /// each.
    pub(crate) fn rename_refs(&self, i: usize, name: &str) -> gostd::Result<Vec<String>> {
        let names = self.page_names_now();
        let to = |old: &str, link: bool| {
            let (at, n) = names.match_(old, link)?;
            (at == i).then(|| name.to_string() + &old[n..])
        };
        let mut parts: Vec<(Rc<str>, NewTexts)> = Vec::new();
        self.scan_page_names(&mut |c| {
            let (attr, text) = if c.link {
                ("V", to(&c.text, true))
            } else {
                ("F", vsdx_formula::map_pages(&c.text, &to))
            };
            let Some(text) = text.filter(|text| *text != c.text) else {
                return;
            };
            if parts.last().is_none_or(|(part, _)| *part != c.part) {
                parts.push((c.part.clone(), NewTexts::new()));
            }
            if let Some((_, texts)) = parts.last_mut() {
                texts.insert(
                    c.ord,
                    NewText {
                        at: c.at,
                        attr,
                        text,
                    },
                );
            }
        });
        let mut changed = Vec::new();
        let mut seen = HashSet::new();
        for (part, texts) in &parts {
            self.set_texts(part, texts)?;
            for t in texts.values() {
                if t.at.starts_with("page") && seen.insert(t.at.clone()) {
                    changed.push(t.at.to_string());
                }
            }
        }
        Ok(changed)
    }

    /// setTexts writes the new texts to part.
    fn set_texts(&self, part: &str, texts: &NewTexts) -> gostd::Result<()> {
        let d = self.core.tree(part).map_err(wrap_edit)?;
        let Some(root) = d.root() else { return Ok(()) };
        let mut ord = 0;
        let mut done = Ok(());
        root.walk(&mut |n| {
            if done.is_err() || !is_elem(n, vsdx_vsd::ELEM_CELL) {
                return done.is_ok();
            }
            ord += 1;
            let Some(t) = texts.get(&ord) else {
                return true;
            };
            let mut el = n.parent();
            while is_elem(el, vsdx_vsd::ELEM_ROW) || is_elem(el, vsdx_vsd::ELEM_SECTION) {
                el = el.and_then(|e| e.parent());
            }
            if let Some(el) = el {
                done = self
                    .cell_target(part, &t.at, el)
                    .set_node_attr(n, t.attr, &t.text);
            }
            true
        });
        done.map_err(|e| gostd::errorf!(wrap e; "vsdx edit: {part}: {e}"))
    }
}
