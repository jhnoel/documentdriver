use std::collections::HashMap;
use std::rc::Rc;

/// Bounds of an SST's decoded items: an item of at least CACHED_ITEM bytes
/// of markup is kept (a shorter one costs little to decode again), up to
/// MAX_CACHED bytes of text, each item counting ITEM_COST more.
const CACHED_ITEM: usize = 256;

const MAX_CACHED: usize = 4 << 20;

const ITEM_COST: usize = 64;

/// SstItem is a decoded shared string: its text, and whether it has runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SstItem {
    pub(crate) text: Rc<str>,
    pub(crate) runs: bool,
}

/// SstCache holds the long items decoded last, by index. It is emptied when
/// the next one would pass MAX_CACHED.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SstCache {
    items: HashMap<i64, SstItem>,
    size: usize,
}

impl SstCache {
    /// get returns item i, if it is held.
    pub(crate) fn get(&self, i: i64) -> Option<SstItem> {
        self.items.get(&i).cloned()
    }

    /// add keeps item i, whose markup is span bytes long, within the bounds.
    pub(crate) fn add(&mut self, i: i64, span: usize, item: &SstItem) {
        let size = item.text.len() + ITEM_COST;
        if span < CACHED_ITEM || size > MAX_CACHED {
            return;
        }
        if self.size + size > MAX_CACHED {
            *self = SstCache::default();
        }
        self.items.insert(i, item.clone());
        self.size += size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// open indexes a table of items.
    fn open(items: &str) -> Rc<crate::SST> {
        let src = format!(
            r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">{items}</sst>"#
        );
        crate::open_sst(src.leak()).unwrap()
    }

    /// A long item is decoded once however often it is asked for, and short
    /// and long items read the same each time.
    #[test]
    fn long_items_decode_once() {
        let short = "<si><t>short</t></si>";
        let long = format!(
            r#"<si><r><t>x_x0041_</t></r><rPh sb="0" eb="1">{}</rPh></si>"#,
            "<t/>".repeat(500)
        );
        let s = open(&format!("{short}{long}"));
        for _ in 0..100 {
            assert_eq!(s.text(0).unwrap(), "short");
            assert_eq!(s.text(1).unwrap(), "xA");
            assert!(s.rich(1).unwrap());
        }
        let limit = (2 * long.len() + 100 * short.len()) as i64;
        assert!(s.fed.get() <= limit, "{} bytes scanned", s.fed.get());
    }

    /// The texts held stay within MAX_CACHED.
    #[test]
    fn held_text_is_bounded() {
        let items: String = (0..200)
            .map(|i| format!("<si><t>{i}{}</t></si>", "y".repeat(40_000)))
            .collect();
        let s = open(&items);
        for i in 0..200 {
            assert!(s.text(i).unwrap().starts_with(&format!("{i}y")));
            assert!(s.cache.borrow().size <= MAX_CACHED);
        }
    }
}
