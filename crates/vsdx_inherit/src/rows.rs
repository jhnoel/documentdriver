use crate::*;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use vsdx_sheet::{Key, Sheet};
use vsdx_vsd::Category;

/// Row is one effective row of an enumerated section: its key (Cell "")
/// and where the row itself is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Row {
    pub key: Key,
    pub origin: Origin,
}

impl Resolver {
    /// Rows returns the effective rows of section for s: the master shape's
    /// rows (then the text style's, for Character and Paragraph) in their
    /// stored order, then the shape's own rows that are not among them, with
    /// rows a Del="1" removes left out. Property rows are matched by name,
    /// indexed rows by IX. Chunk H3.
    pub fn rows(&self, s: Option<&Shape>, section: &str) -> Vec<Row> {
        let Some(s) = s.filter(|_| !section.is_empty()) else {
            return Vec::new();
        };
        let master = self.master_shape(Some(s));
        let own_sheet = s.own_sheet();
        let master_sheet = master.as_ref().and_then(|m| m.own_sheet());
        let mut m = RowMerger {
            own_rows: own_sheet
                .as_ref()
                .map(|sh| sh.rows(section))
                .unwrap_or_default(),
            master_rows: master_sheet
                .as_ref()
                .map(|sh| sh.rows(section))
                .unwrap_or_default(),
            ..Default::default()
        };
        m.rows.reserve(m.own_rows.len() + m.master_rows.len());
        let mut blockers: Vec<Rc<Sheet>> = own_sheet.iter().cloned().collect();
        if let Some(sh) = &master_sheet {
            m.add(&m.master_rows.clone(), MASTER, sh, &blockers);
            blockers.push(sh.clone());
        }
        if (section == vsdx_vsd::SECTION_CHARACTER || section == vsdx_vsd::SECTION_PARAGRAPH)
            && let Some(id) = style_start(Some(s), master.as_deref(), Category::TextCategory)
        {
            // At most MAX_STYLE_DEPTH sheets: style_walk stops there.
            self.style_walk(Category::TextCategory, id, &mut |sh| {
                m.add(&sh.rows(section), STYLE, sh, &blockers);
                blockers.push(sh.clone());
                false
            });
        }
        if let Some(sh) = &own_sheet {
            m.add(&m.own_rows.clone(), LOCAL, sh, &[]);
        }
        m.rows
    }
}

/// mergeMapThreshold is the number of merged rows or blocked keys at
/// which a rowMerger builds lookup maps for them; at or below it the
/// merger scans the small lists, so a section of a handful of rows
/// merges with no map allocations.
pub(crate) const MERGE_MAP_THRESHOLD: usize = 48;

/// rowMerger merges the rows of one section from the master, style and
/// own sheets into the effective list: a key already listed keeps its
/// place and takes the higher origin, a key a sheet deletes is blocked
/// for the sheets below it, and a key a higher sheet holds is protected
/// from a deletion below it. Chunk H3. It stays on the stack: the merge
/// below the threshold keeps the seen keys in rows and the blocked keys
/// in a list, so listing rows allocates nothing but the result; above
/// the threshold it builds the maps and merges in linear time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowMerger {
    pub(crate) rows: Vec<Row>,
    pub(crate) blocked: Vec<Key>,
    /// the lookup maps, once a list has outgrown the threshold
    pub(crate) maps: Option<RowMaps>,
    pub(crate) own_rows: Vec<Key>,
    pub(crate) master_rows: Vec<Key>,
    /// own_rows and master_rows as sets, once a long one is searched
    pub(crate) own_set: OnceCell<HashSet<Key>>,
    pub(crate) master_set: OnceCell<HashSet<Key>>,
}

/// holds reports whether keys holds key; past the threshold it searches
/// set, which it fills with keys first.
fn holds(keys: &[Key], set: &OnceCell<HashSet<Key>>, key: &Key) -> bool {
    if keys.len() <= MERGE_MAP_THRESHOLD {
        return keys.contains(key);
    }
    set.get_or_init(|| keys.iter().cloned().collect())
        .contains(key)
}

/// The merged rows by key, with their places, and the blocked keys.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowMaps {
    pub(crate) seen: HashMap<Key, usize>,
    pub(crate) blocked: HashSet<Key>,
}

impl RowMerger {
    /// add merges keys, from src with origin, into the list, skipping keys
    /// a blocker (a sheet above src) deletes. Chunk H3.
    pub(crate) fn add(
        &mut self,
        keys: &[Key],
        origin: Origin,
        src: &Sheet,
        blockers: &[Rc<Sheet>],
    ) {
        for key in keys {
            if self.blocked_has(key) {
                continue;
            }
            if src.deleted(key) || blockers.iter().any(|b| b.deleted(key)) {
                if !self.protected(key, origin) {
                    self.block(key);
                }
                continue;
            }
            if let Some(i) = self.row_index(key) {
                if origin_rank(origin) > origin_rank(self.rows[i].origin) {
                    self.rows[i].origin = origin;
                }
                continue;
            }
            self.append_row(key, origin);
        }
    }

    /// blockedHas reports whether key is blocked for the sheets below the
    /// one that deleted it. Chunk H3.
    pub(crate) fn blocked_has(&self, key: &Key) -> bool {
        match &self.maps {
            Some(maps) => maps.blocked.contains(key),
            None => self.blocked.contains(key),
        }
    }

    /// block blocks key for the sheets below the one that deleted it,
    /// switching to a map when the blocked list grows past the threshold.
    pub(crate) fn block(&mut self, key: &Key) {
        if let Some(maps) = &mut self.maps {
            maps.blocked.insert(key.clone());
            return;
        }
        self.blocked.push(key.clone());
        if self.blocked.len() > MERGE_MAP_THRESHOLD {
            self.build_maps();
        }
    }

    /// rowIndex returns the position of key in the list, or -1 when it is
    /// not listed yet.
    pub(crate) fn row_index(&self, key: &Key) -> Option<usize> {
        match &self.maps {
            Some(maps) => maps.seen.get(key).copied(),
            None => self.rows.iter().position(|row| row.key == *key),
        }
    }

    /// appendRow lists key with origin at the end of the list, switching to
    /// a map for the seen keys when the list grows past the threshold.
    pub(crate) fn append_row(&mut self, key: &Key, origin: Origin) {
        self.rows.push(Row {
            key: key.clone(),
            origin,
        });
        if let Some(maps) = &mut self.maps {
            maps.seen.insert(key.clone(), self.rows.len() - 1);
        } else if self.rows.len() > MERGE_MAP_THRESHOLD {
            self.build_maps();
        }
    }

    /// build_maps builds the seen and blocked lookup maps of the lists the
    /// merger has built so far; it runs once, when either list outgrows the
    /// threshold, so a merge past it stays linear in its rows.
    pub(crate) fn build_maps(&mut self) {
        self.maps = Some(RowMaps {
            seen: self
                .rows
                .iter()
                .enumerate()
                .map(|(i, row)| (row.key.clone(), i))
                .collect(),
            blocked: self.blocked.iter().cloned().collect(),
        });
    }

    /// protected reports whether a sheet above the source of origin holds
    /// key, so a deletion by that source does not block the higher sheet's
    /// row. Chunk H3.
    pub(crate) fn protected(&self, key: &Key, origin: Origin) -> bool {
        match origin {
            MASTER => holds(&self.own_rows, &self.own_set, key),
            STYLE => {
                holds(&self.own_rows, &self.own_set, key)
                    || holds(&self.master_rows, &self.master_set, key)
            }
            _ => false,
        }
    }
}

/// originRank ranks origins for row merging: local above master above
/// style, as Cell resolves them. Chunk H3.
pub(crate) fn origin_rank(o: &str) -> i64 {
    match o {
        LOCAL => 3,
        MASTER => 2,
        STYLE => 1,
        _ => 0,
    }
}
