use crate::*;
use gostd::strings::same;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// IsStoredParaID reports whether a stored w14:paraId value is a
/// paragraph's address as it stands: exactly eight hexadecimal digits,
/// whatever its value (ECMA-376 limits it to below 80000000, but a value
/// outside that range still names the paragraph, and rewriting it would
/// break the w15:paraId and paraIdParent references to it).
pub fn is_stored_para_id(v: &str) -> bool {
    v.len() == 8 && v.bytes().all(is_hex)
}

/// IsValidParaID reports whether v is a w14:paraId the engine may mint:
/// eight hexadecimal digits with a value above 00000000 and below
/// 80000000.
pub fn is_valid_para_id(v: &str) -> bool {
    is_stored_para_id(v)
        && gostd::strconv::parse_uint(v, 16, 32).is_ok_and(|n| n > 0 && n < 0x8000_0000)
}

/// isHex reports whether byte c is a hexadecimal digit.
pub(crate) fn is_hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// FormatParaID is the canonical address form: eight uppercase hex digits.
pub fn format_para_id(v: u32) -> String {
    let digit = |i: u32| b"0123456789ABCDEF"[(v >> (28 - 4 * i) & 0xf) as usize];
    (0..8).map(|i| char::from(digit(i))).collect()
}

gostd::sentinel! {
    /// ErrParaIDSpace is returned when every valid paragraph id is taken.
    pub fn err_para_id_space = "paragraph ID space exhausted: no unused w14:paraId remains"
}

/// ParaIDAllocator allocates paragraph ids deterministically against a
/// part-local set of occupied values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParaIDAllocator {
    pub(crate) occupied: HashSet<u32>,
}

/// NewParaIDAllocator returns an allocator with nothing occupied.
pub fn new_para_id_allocator() -> ParaIDAllocator {
    ParaIDAllocator::default()
}

impl ParaIDAllocator {
    /// Reserve marks v occupied; it reports false when v already was.
    pub fn reserve(&mut self, v: u32) -> bool {
        self.occupied.insert(v)
    }

    /// Allocate returns the first unused value derived from seed: candidates
    /// come from SHA-256 of the seed and a probe counter, mapped into
    /// 1..0x7FFFFFFF, and a collision probes forward.
    pub fn allocate(&mut self, seed: &[u8]) -> std::result::Result<u32, gostd::Error> {
        self.probe_from(seed, 0)
    }

    /// probe_from is allocate from probe on.
    fn probe_from(&mut self, seed: &[u8], probe: u64) -> std::result::Result<u32, gostd::Error> {
        for probe in probe..0x7FFF_FFFF {
            let c = para_id_candidate(seed, probe);
            if self.reserve(c) {
                return Ok(c);
            }
        }
        Err(err_para_id_space())
    }
}

/// paraIDCandidate derives a paragraph id from seed and probe via SHA-256 in the valid range.
pub(crate) fn para_id_candidate(seed: &[u8], probe: u64) -> u32 {
    let mut h = gostd::hash::Sha256::new();
    h.write(seed);
    h.write(&probe.to_le_bytes());
    let d = h.sum();
    u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 0x7FFF_FFFF + 1
}

/// paragraphIDSeed is the seed material of one paragraph: the input package
/// hash, the part name and the paragraph's structural path.
pub(crate) fn paragraph_id_seed(source: [u8; 32], part: &str, path: &str) -> [u8; 32] {
    let mut h = gostd::hash::Sha256::new();
    h.write(&source);
    h.write(b"|");
    h.write(part.as_bytes());
    h.write(b"|");
    h.write(path.as_bytes());
    h.sum()
}

/// StoryIDs are the first ids tried for the story paragraphs of one part, by
/// ordinal, 0 where none was yet. A run resolves the same part of the same
/// input several times.
#[derive(Default)]
struct StoryIDs {
    source: [u8; 32],
    part: String,
    first: Vec<u32>,
}

thread_local!(static LAST: RefCell<StoryIDs> = RefCell::default());

/// first_story_id is para_id_candidate of the seed of story paragraph ord,
/// which is at most count, and no probe.
fn first_story_id(source: [u8; 32], part: &str, ord: i64, count: usize) -> u32 {
    let made = || para_id_candidate(&paragraph_id_seed(source, part, &format!("story/{ord}")), 0);
    LAST.with_borrow_mut(|last| {
        if last.source != source || !same(&last.part, part) {
            *last = StoryIDs {
                source,
                part: part.to_string(),
                first: Vec::new(),
            };
        }
        if last.first.len() <= count {
            last.first.resize(count + 1, 0);
        }
        match usize::try_from(ord)
            .ok()
            .and_then(|i| last.first.get_mut(i))
        {
            Some(id) if *id != 0 => *id,
            Some(id) => {
                *id = made();
                *id
            }
            None => made(),
        }
    })
}

/// ParaID is a paragraph's resolved identity.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParaID {
    /// ID is the address: the stored eight hex digits in upper case, with
    /// "~n" for the n-th paragraph sharing them (n from 2), or a
    /// provisional id.
    pub id: String,
    /// 1-based story position, 0 for a nested paragraph
    pub ord: i64,
}

/// ParaIDIndex is the paragraph-identity resolution of one part.
#[derive(Clone, Debug, Default)]
pub struct ParaIDIndex {
    pub ids: Rc<HashMap<Node, ParaID>>,
    /// Repaired holds the paragraphs without a stored w14:paraId: they get
    /// a provisional id, which a save writes.
    pub repaired: HashMap<Node, bool>,
    /// Unstable holds the paragraphs whose stored w14:paraId is not eight
    /// hexadecimal digits: they get a provisional id that is never written
    /// (the stored value is not rewritten), so their address changes when
    /// the file is saved.
    pub unstable: HashMap<Node, bool>,
    /// Repairs counts the paragraphs that need a repair (both kinds).
    pub repairs: i64,
    /// AllocationErr is set when the id space ran out.
    pub allocation_err: Option<gostd::Error>,
}

/// ParaIDValue returns the 32-bit value of an address's stored digits
/// (an "~n" suffix ignored), and false for an address that has none.
pub fn para_id_value(id: &str) -> Option<u32> {
    let digits = id.get(..8).filter(|d| is_stored_para_id(d))?;
    gostd::strconv::parse_uint(digits, 16, 32)
        .ok()
        .map(|n| n as u32)
}

impl XML {
    /// ResolveParagraphIDs resolves every paragraph's identity in the part,
    /// without changing it. A stored w14:paraId of eight hex digits is the
    /// paragraph's address whatever its value; a later paragraph sharing it is
    /// "<id>~2", "<id>~3", .... Every other paragraph (no stored id, or one
    /// that is not eight hex digits) gets a deterministic provisional id from
    /// the input package hash, the part name and its structural path
    /// ("story/<ord>" or "nested/<n>"), never one a stored id holds.
    pub fn resolve_paragraph_ids(&self, part: &str, source: [u8; 32]) -> Rc<ParaIDIndex> {
        let mut idx = ParaIDIndex::default();
        let all = self.all_paragraphs();
        let mut ids = HashMap::with_capacity(all.len());
        let mut alloc = new_para_id_allocator();
        alloc.occupied.reserve(all.len());
        let scope = self
            .body()
            .or_else(|| self.root())
            .unwrap_or_else(|| self.doc.node());
        let ord: HashMap<Node, i64> = paragraphs_in(scope)
            .into_iter()
            .map(|p| (p.node, p.index))
            .collect();
        let mut seen: HashMap<u32, i64> = HashMap::new();
        for &n in &all {
            let Some(v) = attr(n, "paraId").filter(|v| is_stored_para_id(v)) else {
                continue;
            };
            let Ok(parsed) = gostd::strconv::parse_uint(&v, 16, 32) else {
                continue;
            };
            let parsed = parsed as u32;
            alloc.reserve(parsed);
            let mut id = format_para_id(parsed);
            let k = seen.entry(parsed).or_default();
            *k += 1;
            if *k > 1 {
                id += &format!("~{k}");
            }
            ids.insert(
                n,
                ParaID {
                    id,
                    ord: ord.get(&n).copied().unwrap_or_default(),
                },
            );
        }
        let mut nested = 0;
        idx.repaired.reserve(all.len() - ids.len());
        for &n in &all {
            if ids.contains_key(&n) {
                continue;
            }
            let o = ord.get(&n).copied();
            let allocated = match o {
                Some(o) => match first_story_id(source, part, o, ord.len()) {
                    v if alloc.reserve(v) => Ok(v),
                    _ => {
                        alloc.probe_from(&paragraph_id_seed(source, part, &format!("story/{o}")), 1)
                    }
                },
                None => {
                    nested += 1;
                    alloc.allocate(&paragraph_id_seed(
                        source,
                        part,
                        &format!("nested/{nested}"),
                    ))
                }
            };
            let v = match allocated {
                Ok(v) => v,
                Err(err) => {
                    idx.allocation_err = Some(err);
                    break;
                }
            };
            ids.insert(
                n,
                ParaID {
                    id: format_para_id(v),
                    ord: o.unwrap_or_default(),
                },
            );
            if attr(n, "paraId").is_some() {
                idx.unstable.insert(n, true);
            } else {
                idx.repaired.insert(n, true);
            }
            idx.repairs += 1;
        }
        idx.ids = Rc::new(ids);
        Rc::new(idx)
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn valid_ids() {
        for (v, want) in [
            ("00000001", true),
            ("7FFFFFFF", true),
            ("7fffffff", true),
            ("00000000", false),
            ("80000000", false),
            ("1234567", false),
            ("1234567G", false),
            ("+1234567", false),
        ] {
            assert_eq!(is_valid_para_id(v), want, "{v}");
        }
        assert_eq!(format_para_id(0xabc), "00000ABC");
        assert_eq!(para_id_value("F000000a~2"), Some(0xF000_000A));
        assert_eq!(para_id_value("é234567é"), None);
    }

    /// An allocation is a function of the seed; a taken value probes on.
    #[test]
    fn allocation() {
        // SHA-256 of "a" and eight zero bytes, and of "a" and probe 1.
        let seed = b"a";
        let mut a = new_para_id_allocator();
        let first = a.allocate(seed).unwrap();
        assert_eq!(first, para_id_candidate(seed, 0));
        assert_eq!(a.allocate(seed).unwrap(), para_id_candidate(seed, 1));
        assert!(!a.reserve(first));
        let d = gostd::hash::sha256(b"a\0\0\0\0\0\0\0\0");
        assert_eq!(
            first,
            u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 0x7FFF_FFFF + 1
        );
    }

    #[test]
    fn resolve() {
        let parse = |body: &str| {
            parse_xml(format!(r#"<w:document xmlns:w="{NSW}" xmlns:w14="{NSW14}"><w:body>{body}</w:body></w:document>"#).as_bytes()).unwrap()
        };
        let x = parse(concat!(
            r#"<w:p w14:paraId="0000000a"/><w:p w14:paraId="0000000A"/><w:p/>"#,
            r#"<w:p><w:r><w:drawing><w:txbxContent><w:p/></w:txbxContent></w:drawing></w:r></w:p>"#
        ));
        let idx = x.resolve_paragraph_ids(DOCUMENT_PART, [0; 32]);
        let ps = x.all_paragraphs();
        assert_eq!(
            idx.ids[&ps[0]],
            ParaID {
                id: "0000000A".into(),
                ord: 1
            }
        );
        assert_eq!(idx.ids[&ps[1]].id, "0000000A~2");
        assert_eq!(idx.repairs, 3);
        assert!(!idx.repaired.contains_key(&ps[1]) && idx.repaired.contains_key(&ps[2]));
        assert!(idx.ids[&ps[4]].ord == 0 && is_valid_para_id(&idx.ids[&ps[4]].id));
        let y = parse(r#"<w:p w14:paraId="F0000000"/><w:p w14:paraId="ZZ"/>"#);
        let (yi, yp) = (
            y.resolve_paragraph_ids(DOCUMENT_PART, [0; 32]),
            y.all_paragraphs(),
        );
        assert_eq!(yi.ids[&yp[0]].id, "F0000000");
        assert!(yi.unstable.contains_key(&yp[1]) && yi.repaired.is_empty() && yi.repairs == 1);
        assert!(is_valid_para_id(&yi.ids[&yp[1]].id));
    }
}
