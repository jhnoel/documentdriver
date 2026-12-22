use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// sstScan reads the shared strings with the streaming tokenizer. It
/// counts the si items, finds over-long ones and, for the indexes in want,
/// collects their text (the t of an item and of its runs, never rPh).
#[derive(Default)]
pub(crate) struct SstScan {
    pub(crate) f: Rc<Findings>,
    pub(crate) part: String,
    pub(crate) want: BTreeSet<i64>,
    pub(crate) text: BTreeMap<i64, String>,
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) frames: Vec<Frame>,
    pub(crate) skip: i64,
    /// si seen
    pub(crate) n: i64,
    pub(crate) unique: Option<Cow<'static, str>>,
    /// the open si
    pub(crate) in_si: bool,
    pub(crate) in_r_ph: bool,
    pub(crate) cur: String,
    pub(crate) cur_len: i64,
    pub(crate) keep: bool,
}

impl ooxml_tree::Visitor for SstScan {
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        if let Some(n) = n {
            self.start(n);
        }
        Ok(())
    }
    fn end(&mut self, _: Node) -> std::result::Result<(), gostd::Error> {
        self.end();
        Ok(())
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        self.leaf(n);
        Ok(())
    }
}

impl SstScan {
    /// Start handles a shared-strings start element and prepares the current string item.
    fn start(&mut self, n: Node) {
        self.ns.push(n);
        let local = n.local();
        let main = self.ns.space(n) == xlsx_sml::NS_MAIN;
        let d = self.frames.len() + 1;
        let mut skipped = self.skip > 0 || !main;
        if !skipped {
            if d == 1 {
                self.unique = n.attr("uniqueCount");
                skipped = local != "sst";
            } else if d == 2 && local == "si" {
                (self.in_si, self.in_r_ph) = (true, false);
                self.cur.clear();
                self.cur_len = 0;
                self.keep = self.want.contains(&self.n);
            } else if self.in_si && local == "rPh" {
                self.in_r_ph = true;
            }
        }
        if skipped {
            self.skip += 1;
        }
        self.frames.push(Frame { local, skipped });
    }

    /// End closes a shared-string item, checking its length and storing wanted text.
    fn end(&mut self) {
        let Some(f) = self.frames.pop() else {
            return;
        };
        self.ns.pop();
        if f.skipped {
            self.skip -= 1;
            return;
        }
        if self.frames.len() == 1 && self.in_si {
            if self.cur_len > MAX_CELL_CHARS {
                self.f.add(LIMIT_SST_ITEM_LEN, &self.part, "", &format!("item {} has {} characters", self.n, self.cur_len));
            }
            if self.keep {
                self.text.insert(self.n, std::mem::take(&mut self.cur));
            }
            self.n += 1;
            self.in_si = false;
        } else if self.in_si && f.local == "rPh" {
            self.in_r_ph = false;
        }
    }

    /// Leaf accumulates a shared-string item's t text and its length.
    fn leaf(&mut self, n: Node) {
        if self.skip > 0 || !self.in_si || self.in_r_ph || !is_text(n) {
            return;
        }
        // Text counts only under a t element: the frame on top.
        let k = self.frames.len();
        if k < 2 || self.frames[k - 1].local != "t" {
            return;
        }
        let data = n.data();
        self.cur_len += utf16_len(&data);
        if self.keep && self.cur.len() < 4 * MAX_CELL_CHARS as usize {
            self.cur.push_str(&data);
        }
    }
}

/// scanSST scans the shared strings text. It returns the number of items
/// (-1 when the part does not scan) and the texts of the indexes in want.
pub(crate) fn scan_sst(f: &Rc<Findings>, part: &str, src: &'static str, want: BTreeSet<i64>) -> (i64, BTreeMap<i64, String>) {
    let mut s = SstScan { f: f.clone(), part: part.into(), want, ..SstScan::default() };
    if let Err(err) = ooxml_tree::scan_string(src, &mut s) {
        f.add(XML_MALFORMED, part, "", &err.to_string());
        return (-1, s.text);
    }
    if let Some(u) = &s.unique {
        if xlsx_sml::parse_index(u) != Some(s.n) {
            f.add(SST_UNIQUE_COUNT, part, "", &format!("uniqueCount {u}, {} items", s.n));
        }
    }
    (s.n, s.text)
}
