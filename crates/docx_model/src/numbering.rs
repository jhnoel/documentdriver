// List numbering, ported from docxdriver's html/ctx.rs (itself a port of
// the reference engine's numbering module): the effective numId and level
// come from direct w:numPr or the paragraph style's w:basedOn chain;
// counters chain by abstractNumId; a startOverride restarts once per (numId,
// level); a lvlOverride's w:lvl replaces the level. The Current and Baseline
// views count only the paragraphs accept-all and reject-all leave, by the
// properties those leave (see SettledAway). Every bullet is "•".

use crate::*;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// SettledAway reports whether settling v's revisions takes the paragraph's
/// mark away, so it is not one of that view's paragraphs: accept-all
/// (Current) joins a paragraph with a deleted mark into the next, reject-all
/// (Baseline) does that with an inserted mark or drops the paragraph. The
/// All view keeps every paragraph.
pub fn settled_away(p: Node, v: View) -> bool {
    match v {
        View::Current => paragraph_mark_del(p).is_some() && paragraph_join_target(p).is_some(),
        View::Baseline => {
            paragraph_mark_ins(p).is_some()
                && (paragraph_join_target(p).is_some() || rejected_insertion_vanishes(p))
        }
        View::All => false,
    }
}

impl Package {
    /// NumberingPartName returns the numbering part of the main document: the
    /// target of its first internal relationship whose type ends in
    /// "/numbering", else numbering.xml beside it.
    pub fn numbering_part_name(&self) -> String {
        let main = self.document_part_name();
        if let Some(x) = self.part(&rels_part_for(&main)) {
            // Any element with a matching Type counts, as in docxdriver.
            let mut found = None;
            x.doc.node().walk(&mut |n| {
                if found.is_some() {
                    return false;
                }
                if !attr(n, "Type").is_some_and(|t| t.ends_with("/numbering"))
                    || attr_or(n, "TargetMode") == "External"
                {
                    return true;
                }
                match attr(n, "Target") {
                    Some(target) => {
                        found = Some(resolve_rel_target(&main, &target));
                        false
                    }
                    None => true,
                }
            });
            if let Some(found) = found {
                return found;
            }
        }
        self.sibling_part("numbering.xml")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LevelDef {
    pub(crate) fmt: String,
    pub(crate) text: String,
    /// w:lvlText with a w:val: text is stored
    pub(crate) has_text: bool,
    pub(crate) start: i64,
    pub(crate) restart: u32,
    pub(crate) has_rst: bool,
}

#[derive(Clone, Default)]
pub(crate) struct LevelOverride {
    pub(crate) start: i64,
    pub(crate) has_start: bool,
    pub(crate) level: Option<LevelDef>,
}

#[derive(Clone, Default)]
pub(crate) struct NumDef {
    pub(crate) abstract_id: String,
    pub(crate) overrides: BTreeMap<u32, LevelOverride>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StyleNumbering {
    pub(crate) num_id: String,
    pub(crate) has_num_id: bool,
    pub(crate) ilvl: u32,
    pub(crate) has_ilvl: bool,
    pub(crate) based_on: String,
    pub(crate) has_based_on: bool,
}

/// Numbering holds the numbering and paragraph-style tables of a package.
#[derive(Clone, Default)]
pub struct Numbering {
    pub(crate) abstracts: HashMap<String, BTreeMap<u32, LevelDef>>,
    pub(crate) nums: HashMap<String, NumDef>,
    pub(crate) styles: HashMap<String, StyleNumbering>,
}

/// LoadNumbering reads the numbering part and the paragraph styles' numbering.
/// Parts that are absent or not well formed contribute nothing.
pub fn load_numbering(p: &Package) -> Rc<Numbering> {
    let mut t = Numbering::default();
    if let Some(x) = p.part(&p.numbering_part_name()) {
        t.parse_numbering(&x);
    }
    if let Some(x) = p.part(&p.styles_part_name()) {
        t.parse_styles(&x);
    }
    Rc::new(t)
}

/// parseLevel returns the level definition of a w:lvl element, defaulting to decimal from 1.
pub(crate) fn parse_level(lvl: Node) -> LevelDef {
    let mut d = LevelDef {
        fmt: "decimal".into(),
        start: 1,
        ..LevelDef::default()
    };
    for c in lvl.children_seq() {
        if is_w(c, "numFmt") {
            if let Some(v) = attr(c, "val") {
                d.fmt = v.into_owned();
            }
        } else if is_w(c, "lvlText") {
            if let Some(v) = attr(c, "val") {
                d.text = v.into_owned();
                d.has_text = true;
            }
        } else if is_w(c, "lvlRestart") {
            let restart = parse_u32(&attr_or(c, "val"));
            (d.restart, d.has_rst) = (restart.unwrap_or_default(), restart.is_some());
        } else if is_w(c, "start")
            && let Some(n) = attr(c, "val").and_then(|v| parse_i64(&v))
        {
            d.start = n;
        }
    }
    d
}

impl Numbering {
    /// parseNumbering parses the numbering part x into the numbering's abstracts and nums.
    pub(crate) fn parse_numbering(&mut self, x: &XML) {
        x.doc.node().walk(&mut |n| {
            if is_w(n, "abstractNum") {
                let Some(id) = attr(n, "abstractNumId") else {
                    return true;
                };
                let levels = self.abstracts.entry(id.into_owned()).or_default();
                for lvl in n.children_seq() {
                    if !is_w(lvl, "lvl") {
                        continue;
                    }
                    if let Some(il) = parse_u32(&attr_or(lvl, "ilvl")) {
                        levels.insert(il, parse_level(lvl));
                    }
                }
            } else if is_w(n, "num") {
                let Some(num_id) = attr(n, "numId") else {
                    return true;
                };
                let mut abstract_id = None;
                let mut overrides = BTreeMap::new();
                for c in n.children_seq() {
                    if is_w(c, "abstractNumId") {
                        abstract_id = attr(c, "val");
                    } else if is_w(c, "lvlOverride") {
                        let Some(il) = parse_u32(&attr_or(c, "ilvl")) else {
                            continue;
                        };
                        let mut o = LevelOverride::default();
                        for inner in c.children_seq() {
                            if is_w(inner, "startOverride") {
                                let start = parse_i64(&attr_or(inner, "val"));
                                (o.start, o.has_start) =
                                    (start.unwrap_or_default(), start.is_some());
                            } else if is_w(inner, "lvl") {
                                o.level = Some(parse_level(inner));
                            }
                        }
                        overrides.insert(il, o);
                    }
                }
                if let Some(abstract_id) = abstract_id {
                    self.nums.insert(
                        num_id.into_owned(),
                        NumDef {
                            abstract_id: abstract_id.into_owned(),
                            overrides,
                        },
                    );
                }
            }
            true
        });
    }

    /// parseStyles parses the paragraph styles' numbering in styles part x.
    pub(crate) fn parse_styles(&mut self, x: &XML) {
        x.doc.node().walk(&mut |n| {
            if !is_w(n, "style") || attr(n, "type").is_none_or(|t| t != "paragraph") {
                return true;
            }
            let Some(id) = attr(n, "styleId") else {
                return true;
            };
            let mut e = StyleNumbering::default();
            for c in n.children_seq() {
                if is_w(c, "basedOn") {
                    let v = attr(c, "val");
                    e.has_based_on = v.is_some();
                    e.based_on = v.unwrap_or_default().into_owned();
                } else if is_w(c, "pPr") {
                    for np in c
                        .children_seq()
                        .filter(|&prop| is_w(prop, "numPr"))
                        .flat_map(|prop| prop.children_seq())
                    {
                        if is_w(np, "numId") {
                            let v = attr(np, "val");
                            e.has_num_id = v.is_some();
                            e.num_id = v.unwrap_or_default().into_owned();
                        } else if is_w(np, "ilvl") {
                            let v = parse_u32(&attr_or(np, "val"));
                            (e.ilvl, e.has_ilvl) = (v.unwrap_or_default(), v.is_some());
                        }
                    }
                }
            }
            self.styles.insert(id.into_owned(), e);
            true
        });
    }

    /// effectiveLevel is the level definition of (numID, level): a lvlOverride's
    /// w:lvl wins over the abstract definition.
    pub(crate) fn effective_level(&self, num_id: &str, level: u32) -> Option<&LevelDef> {
        let num = self.nums.get(num_id)?;
        if let Some(d) = num.overrides.get(&level).and_then(|o| o.level.as_ref()) {
            return Some(d);
        }
        self.abstracts.get(&num.abstract_id)?.get(&level)
    }

    /// startOverride returns the level start override of numID and level, if present.
    pub(crate) fn start_override(&self, num_id: &str, level: u32) -> Option<i64> {
        let o = self.nums.get(num_id)?.overrides.get(&level)?;
        o.has_start.then_some(o.start)
    }

    /// effectiveStart returns the start of numID and level, defaulting to 1.
    pub(crate) fn effective_start(&self, num_id: &str, level: u32) -> i64 {
        self.start_override(num_id, level)
            .or_else(|| self.effective_level(num_id, level).map(|d| d.start))
            .unwrap_or(1)
    }

    /// resolveStyle walks a style's w:basedOn chain (at most 32 steps) to the
    /// first style with a numId.
    pub(crate) fn resolve_style(&self, id: &str) -> Option<(String, u32)> {
        let mut cur = id;
        for _ in 0..32 {
            let e = self.styles.get(cur)?;
            if e.has_num_id {
                return Some((e.num_id.clone(), if e.has_ilvl { e.ilvl } else { 0 }));
            }
            if !e.has_based_on {
                return None;
            }
            cur = &e.based_on;
        }
        None
    }
}

/// continuationPrefix marks a bookmark that makes its paragraph a
/// continuation of a list item ("_docxdriver_cont_<numId>_<level>").
pub(crate) const CONTINUATION_PREFIX: &str = "_docxdriver_cont_";

/// continuationMembership reads the first continuation bookmark directly in
/// the paragraph; a malformed one gives no membership.
pub(crate) fn continuation_membership(p: Node) -> Option<(String, u32)> {
    for n in p.children_seq() {
        if !is_w(n, "bookmarkStart") {
            continue;
        }
        let Some(name) = attr(n, "name") else {
            continue;
        };
        let Some(rest) = name.strip_prefix(CONTINUATION_PREFIX) else {
            continue;
        };
        let mut parts = rest.split('_');
        let (id, level) = (parts.next()?, parts.next()?);
        return Some((id.to_string(), parse_u32(level)?));
    }
    None
}

impl Numbering {
    /// paragraphNumbering is a paragraph's effective (numId, level): a
    /// continuation bookmark, else direct w:numPr with a numId, else its style's.
    pub(crate) fn paragraph_numbering(&self, p: Node, v: View) -> Option<(String, u32)> {
        if let Some(m) = continuation_membership(p) {
            return Some(m);
        }
        let ppr = property_bag(p, "pPr", v == View::Baseline)?;
        if let Some(num_pr) = child_w(ppr, "numPr") {
            let mut num_id = None;
            let mut ilvl = 0;
            for c in num_pr.children_seq() {
                if is_w(c, "numId") {
                    num_id = attr(c, "val");
                } else if is_w(c, "ilvl") {
                    let v = attr_or(c, "val");
                    // A number past u32 counts as the largest one (no level),
                    // anything else that is no number as level 0.
                    ilvl = parse_u32(&v).unwrap_or_else(|| {
                        if unsigned_digits(&v).is_some() {
                            u32::MAX
                        } else {
                            0
                        }
                    });
                }
            }
            if let Some(num_id) = num_id {
                return Some((num_id.into_owned(), ilvl));
            }
        }
        self.resolve_style(&attr(child_w(ppr, "pStyle")?, "val")?)
    }

    /// ListMarkers returns the rendered list label of every numbered story
    /// paragraph under scope ("1.", "a)", "•", ...) as view v counts them.
    /// A paragraph whose label is empty has none; one whose label is not
    /// built (MAX_ROMAN) has "".
    pub fn list_markers(&self, scope: impl Into<Option<Node>>, v: View) -> HashMap<Node, String> {
        match scope.into() {
            Some(scope) if !self.nums.is_empty() => self.markers_of(&paragraphs_in(scope), v),
            _ => HashMap::new(),
        }
    }

    /// MarkersOf is ListMarkers of one story's paragraphs, given in order.
    pub fn markers_of(&self, paras: &[Paragraph], v: View) -> HashMap<Node, String> {
        let mut markers = HashMap::new();
        if self.nums.is_empty() {
            return markers;
        }
        // Counters chain by abstractNumId; a slot absent from the map is
        // docxdriver's None.
        let mut counters: HashMap<&str, BTreeMap<u32, i64>> = HashMap::new();
        let mut applied: HashSet<ListKey> = HashSet::new();
        for para in paras {
            let p = para.node;
            if settled_away(p, v) {
                continue;
            }
            let Some((num_id, level)) = self.paragraph_numbering(p, v) else {
                continue;
            };
            if continuation_membership(p).is_some() {
                continue;
            }
            if num_id == "0" || self.effective_level(&num_id, level).is_none() {
                continue;
            }
            let Some((num_id, num)) = self.nums.get_key_value(&num_id) else {
                continue;
            };
            let slots = counters.entry(&num.abstract_id).or_default();
            let start = self
                .start_override(num_id, level)
                .filter(|_| applied.insert(ListKey { id: num_id, level }));
            let next = match (start, slots.get(&level)) {
                (Some(start), _) => start,
                (None, None) => self.effective_start(num_id, level),
                (None, Some(cur)) => cur.wrapping_add(1),
            };
            slots.insert(level, next);
            slots.retain(|&idx, _| {
                idx <= level
                    || self
                        .effective_level(num_id, idx)
                        .is_some_and(|d| d.has_rst && d.restart != level.wrapping_add(1))
            });
            match self.render_label(num_id, level, slots) {
                Some(label) if label.is_empty() => {}
                label => {
                    markers.insert(p, label.unwrap_or_default());
                }
            }
        }
        markers
    }

    /// renderLabel expands the level's lvlText: %1..%9 become the formatted
    /// counter of levels 0..8 (an uncounted level shows its start value).
    /// Bullets are "•"; the "none" format is the literal text. A text
    /// LevelTextFault refuses (%0, a placeholder above the level, a stray %)
    /// has no label: no source says what Word shows for it (ruling B26).
    /// None is a label that is not built: one that shows a Roman numeral
    /// above MAX_ROMAN.
    pub(crate) fn render_label(
        &self,
        num_id: &str,
        level: u32,
        counters: &BTreeMap<u32, i64>,
    ) -> Option<String> {
        let Some(d) = self.effective_level(num_id, level) else {
            return Some(String::new());
        };
        if d.fmt == "bullet" {
            return Some("•".to_string());
        }
        if d.fmt == "none" {
            return Some(gostd::strings::trim_space(&d.text).to_string());
        }
        if marker_unknown(&d.fmt, &d.text, level) {
            return Some(String::new());
        }
        let mut built = true;
        let label = expand_level_text(&d.text, &mut |ref_| {
            let rd = self.effective_level(num_id, ref_)?;
            let val = counters
                .get(&ref_)
                .copied()
                .unwrap_or_else(|| self.effective_start(num_id, ref_));
            let number = format_number(val, &rd.fmt);
            built &= number.is_some();
            number
        });
        built.then_some(label)
    }
}

/// markerUnknown reports whether the marker of a level of number format
/// format and level text text at level is not derived (ruling B26): its
/// numbers are expanded from a text LevelTextFault refuses (%0, a
/// placeholder above the level, a stray %), for which no source says
/// what Word shows. A bullet ("•") and the none format (the text as it
/// is) expand nothing, so their markers are derived.
pub(crate) fn marker_unknown(format: &str, text: &str, level: u32) -> bool {
    if format == "bullet" || format == "none" {
        return false;
    }
    level_text_fault(text, i64::from(level)).is_some()
}

/// ExpandLevelText is a level text (w:lvlText) with each placeholder %1..%9
/// replaced by number of levels 0..8 (a level number gives false for
/// nothing), trimmed: a list marker as read shows it. The text is split by
/// LevelTextParts; every other part, %0 included, is itself.
pub fn expand_level_text(text: &str, number: &mut dyn FnMut(u32) -> Option<String>) -> String {
    let mut b = String::new();
    for p in level_text_parts(text) {
        if p.placeholder && p.digit > 0 {
            if let Some(n) = number(p.digit - 1) {
                b.push_str(&n);
            }
            continue;
        }
        b.push_str(p.text);
    }
    gostd::strings::trim_space(&b).to_string()
}

/// LevelTextPart is one part of a level text (w:lvlText): a placeholder,
/// a stray "%", or literal text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LevelTextPart<'a> {
    /// Text is the part as written: the literal text, the placeholder's
    /// "%" and digit, or the stray "%".
    pub text: &'a str,
    /// Placeholder reports whether the part is a placeholder, "%" and one
    /// digit; Digit is that digit. %n with n from 1 to 9 stands for the
    /// number of level n-1; %0 names no level.
    pub placeholder: bool,
    pub digit: u32,
    /// Stray reports whether the part is a "%" that begins no
    /// placeholder: one before a character that is not a digit, or at the
    /// end. No source says what Word shows for it.
    pub stray: bool,
}

/// LevelTextParts splits a level text into its parts, in order. It is the
/// one parser of a level text (rulings B23, B26): read derives a list
/// marker with it (ExpandLevelText), and LevelTextFault, which checks
/// create's data-level-text and list.set's levels[].label, reads it, so
/// the three agree on every string. A numbering definition has nine
/// levels (w:ilvl 0 to 8), so a level's number is one digit and a
/// placeholder is "%" followed by one digit: "%10" is the placeholder %1
/// and the text "0". A "%" before no digit is a stray part of its own;
/// every other character is literal text.
pub fn level_text_parts(text: &str) -> impl Iterator<Item = LevelTextPart<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let digit = rest.as_bytes().get(1).filter(|c| c.is_ascii_digit());
        let (n, placeholder, stray) = match rest.find('%') {
            Some(0) => (
                if digit.is_some() { 2 } else { 1 },
                digit.is_some(),
                digit.is_none(),
            ),
            Some(i) => (i, false, false),
            None if rest.is_empty() => return None,
            None => (rest.len(), false, false),
        };
        let digit = digit
            .filter(|_| placeholder)
            .map_or(0, |c| u32::from(c - b'0'));
        let (text, tail) = rest.split_at(n);
        rest = tail;
        Some(LevelTextPart {
            text,
            placeholder,
            digit,
            stray,
        })
    })
}

/// LevelTextFault reports what is wrong with text as a new level text of
/// a list level (its w:ilvl, 0 to 8), the one rule create's data-level-text and
/// list.set's levels[].label are checked by (ruling B26): each
/// placeholder is %1 up to the level's own number (%<level+1>), and
/// %0, a placeholder above the level and a stray "%" are refused, because
/// no source says what Word shows for them. The message names the part,
/// for the caller to put after the quoted text; it is None for a text
/// the rule accepts. A stored text the rule refuses is shown as stored,
/// with no marker (Numbering.Markers).
pub fn level_text_fault(text: &str, level: i64) -> Option<String> {
    let own = level.wrapping_add(1);
    for p in level_text_parts(text) {
        if p.stray {
            return Some(format!(
                "names %, which is no level: a % in a level text is followed by a level's number, %1 to %{own}"
            ));
        }
        if !p.placeholder {
            continue;
        }
        if p.digit == 0 {
            return Some(format!(
                "names {}, which is no level: a level's number is %1 to %9",
                p.text
            ));
        }
        if i64::from(p.digit) > own {
            return Some(format!(
                "names {} at level {own}: a level text shows the numbers of its own level and those above it, %1 to %{own}",
                p.text
            ));
        }
    }
    None
}

/// FormatNumber formats v as a list marker shows a counter of number
/// format f (w:numFmt): zero-padded decimal, letters or Roman numerals,
/// and decimal for every other format. It gives None for a Roman numeral
/// above MAX_ROMAN.
pub fn format_number(v: i64, f: &str) -> Option<String> {
    if v > MAX_ROMAN && matches!(f, "lowerRoman" | "upperRoman") {
        return None;
    }
    Some(match f {
        "decimalZero" if v < 10 => format!("0{v}"),
        "lowerLetter" => alpha(v),
        "upperLetter" => alpha(v).to_ascii_uppercase(),
        "lowerRoman" => roman(v),
        "upperRoman" => roman(v).to_ascii_uppercase(),
        _ => v.to_string(),
    })
}

/// MAX_ROMAN is the largest number shown as a Roman numeral: a numeral
/// has an m for every thousand, so its length follows the number.
pub(crate) const MAX_ROMAN: i64 = 32_767;

/// alpha is spreadsheet-style letters: 1 a, 26 z, 27 aa.
pub(crate) fn alpha(v: i64) -> String {
    if v <= 0 {
        return v.to_string();
    }
    let mut out = Vec::new();
    let mut v = v;
    while v > 0 {
        v -= 1;
        out.push(char::from(b'a' + (v % 26) as u8));
        v /= 26;
    }
    out.iter().rev().collect()
}

/// roman returns the lowercase Roman numeral of v, or decimal when v is not positive.
pub(crate) fn roman(v: i64) -> String {
    if v <= 0 {
        return v.to_string();
    }
    const TABLE: [(i64, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut v = v;
    let mut b = String::new();
    for (n, s) in TABLE {
        while v >= n {
            b.push_str(s);
            v -= n;
        }
    }
    b
}

/// ListInfo is a numbered paragraph's list membership.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListInfo {
    /// a continuation paragraph: no item of its own
    pub continuation: bool,
    pub id: String,
    pub level: u32,
    pub format: String,
    pub value: i64,
    pub start: i64,
    /// the count does not start at Start here
    pub continued: bool,
    /// LevelText is the level's number text as stored (w:lvlText),
    /// HasLevelText whether one is stored.
    pub level_text: String,
    pub has_level_text: bool,
}

impl ListInfo {
    /// MarkerUnknown reports whether the item's marker is not derived: its
    /// level text is one LevelTextFault refuses (ruling B26). read leaves
    /// its data-marker out rather than show a guess.
    pub fn marker_unknown(&self) -> bool {
        self.has_level_text && marker_unknown(&self.format, &self.level_text, self.level)
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ListKey<'a> {
    pub(crate) id: &'a str,
    pub(crate) level: u32,
}

impl Numbering {
    /// ListInfo returns the list membership of every numbered story paragraph
    /// under scope as view v counts them. Unlike the markers, counters here run
    /// per (numId, level).
    pub fn list_info(&self, scope: impl Into<Option<Node>>, v: View) -> HashMap<Node, ListInfo> {
        scope
            .into()
            .map(|scope| self.info_of(&paragraphs_in(scope), v))
            .unwrap_or_default()
    }

    /// InfoOf is ListInfo of one story's paragraphs, given in order.
    pub fn info_of(&self, paras: &[Paragraph], v: View) -> HashMap<Node, ListInfo> {
        let mut out = HashMap::new();
        let mut counters: HashMap<ListKey, i64> = HashMap::new();
        for para in paras {
            let p = para.node;
            if settled_away(p, v) {
                continue;
            }
            let Some((id, level)) = self.paragraph_numbering(p, v) else {
                continue;
            };
            let Some(d) = self.effective_level(&id, level) else {
                continue;
            };
            let Some((id, _)) = self.nums.get_key_value(&id) else {
                continue;
            };
            let cont = continuation_membership(p).is_some();
            if !cont {
                // level+1 wraps like docxdriver's release build.
                for deeper in level.wrapping_add(1)..9 {
                    if self
                        .effective_level(id, deeper)
                        .is_none_or(|dd| !dd.has_rst || dd.restart == level.wrapping_add(1))
                    {
                        counters.remove(&ListKey { id, level: deeper });
                    }
                }
            }
            let start = self.effective_start(id, level);
            let count = counters
                .entry(ListKey { id, level })
                .or_insert(start.wrapping_sub(1));
            if !cont {
                *count = count.wrapping_add(1);
            }
            out.insert(
                p,
                ListInfo {
                    continuation: cont,
                    id: id.clone(),
                    level,
                    format: d.fmt.clone(),
                    value: *count,
                    start,
                    continued: *count != start,
                    level_text: d.text.clone(),
                    has_level_text: d.has_text,
                },
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// A placeholder is % and one digit (ruling B23), so %10 is %1 and the
    /// text 0; a % before no digit is text.
    #[test]
    fn level_text() {
        for (s, want) in [
            ("%1.", "[%1]."),
            ("%10", "[%1]0"),
            ("%1%10", "[%1][%1]0"),
            ("%0.%9", "[%0].[%9]"),
            ("(%1)%", "([%1])%"),
            ("%%1", "%[%1]"),
            ("a%b", "a%b"),
            ("%•", "%•"),
            ("", ""),
            ("•", "•"),
        ] {
            let got: String = level_text_parts(s)
                .map(|p| {
                    assert!(!p.placeholder || p.text == format!("%{}", p.digit));
                    if p.placeholder {
                        format!("[{}]", p.text)
                    } else {
                        p.text.to_string()
                    }
                })
                .collect();
            assert_eq!(got, want);
        }
        let mut number = |l: u32| (l != 4).then(|| format!("<{l}>"));
        assert_eq!(expand_level_text(" %1.%0%5%•% ", &mut number), "<0>.%0%•%");
    }

    #[test]
    fn level_text_faults() {
        for (text, level, names) in [
            ("%1.", 0, ""),
            ("%1%10", 0, ""),
            ("%9", 8, ""),
            ("•", 0, ""),
            ("%1.%0", 3, "%0"),
            ("%1.%20", 0, "%2"),
            ("%9", 7, "%9"),
            ("50%", 0, "%"),
            ("%a", 3, "%"),
            ("%%1", 0, "%"),
        ] {
            match level_text_fault(text, level) {
                None => assert_eq!(names, "", "{text}"),
                Some(msg) => assert!(
                    !names.is_empty()
                        && (msg.starts_with(&format!("names {names},"))
                            || msg.starts_with(&format!("names {names} "))),
                    "{msg}"
                ),
            }
        }
    }

    #[test]
    fn numbers() {
        for (v, f, want) in [
            (1, "lowerLetter", "a"),
            (26, "lowerLetter", "z"),
            (27, "lowerLetter", "aa"),
            (28, "upperLetter", "AB"),
            (0, "lowerLetter", "0"),
            (1994, "upperRoman", "MCMXCIV"),
            (-3, "lowerRoman", "-3"),
            (7, "decimalZero", "07"),
            (-5, "decimalZero", "0-5"),
            (12, "decimalZero", "12"),
            (3, "ordinal", "3"),
        ] {
            assert_eq!(format_number(v, f).as_deref(), Some(want));
        }
    }

    /// Letters stay short for every number; a Roman numeral is built up to
    /// MAX_ROMAN, and a label that needs a larger one is not built.
    #[test]
    fn large_numbers() {
        assert_eq!(
            format_number(i64::MAX, "upperLetter").map(|s| s.len()),
            Some(14)
        );
        let roman = format_number(MAX_ROMAN, "lowerRoman").unwrap();
        assert!(roman.len() == 32 + "dcclxvii".len() && roman.starts_with(&"m".repeat(32)));
        for f in ["lowerRoman", "upperRoman"] {
            assert_eq!(format_number(MAX_ROMAN + 1, f), None);
            assert_eq!(format_number(i64::MAX, f), None);
        }
        let parse = |root: &str, body: &str| {
            parse_xml(format!(r#"<w:{root} xmlns:w="{NSW}">{body}</w:{root}>"#).as_bytes()).unwrap()
        };
        let mut t = Numbering::default();
        t.parse_numbering(&parse(
            "numbering",
            concat!(
                r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="32766"/><w:numFmt w:val="upperRoman"/><w:lvlText w:val="%1."/></w:lvl>"#,
                r#"<w:lvl w:ilvl="1"><w:lvlText w:val="%1.%2"/></w:lvl><w:lvl w:ilvl="2"><w:lvlText w:val="%3"/></w:lvl></w:abstractNum>"#,
                r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#
            ),
        ));
        let body: String = ["0", "0", "0", "1", "2"].iter().map(|l| format!(r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{l}"/><w:numId w:val="1"/></w:numPr></w:pPr></w:p>"#)).collect();
        let x = parse("document", &format!("<w:body>{body}</w:body>"));
        let markers = t.list_markers(x.body(), View::Current);
        let got: Vec<_> = x
            .paragraphs()
            .iter()
            .map(|p| markers[&p.node].len())
            .collect();
        assert_eq!(
            got,
            [32 + "DCCLXVI.".len(), 32 + "DCCLXVII.".len(), 0, 0, 1]
        );
    }

    /// Counters restart below a counted level, a start override applies
    /// once, and a level number past u32 is no level.
    #[test]
    fn markers() {
        let parse = |root: &str, body: &str| {
            parse_xml(format!(r#"<w:{root} xmlns:w="{NSW}">{body}</w:{root}>"#).as_bytes()).unwrap()
        };
        let mut t = Numbering::default();
        t.parse_numbering(&parse(
            "numbering",
            concat!(
                r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:lvlText w:val="%1."/></w:lvl>"#,
                r#"<w:lvl w:ilvl="1"><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%1.%2"/></w:lvl></w:abstractNum>"#,
                r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
                r#"<w:num w:numId="2"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride></w:num>"#
            ),
        ));
        let items = [
            ("1", "0"),
            ("1", "1"),
            ("1", "1"),
            ("1", "0"),
            ("1", "1"),
            ("2", "0"),
            ("2", "0"),
            ("1", "x"),
            ("1", "99999999999"),
        ];
        let body: String = items
            .iter()
            .map(|(id, l)| format!(r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{l}"/><w:numId w:val="{id}"/></w:numPr></w:pPr></w:p>"#))
            .collect();
        let x = parse("document", &format!("<w:body>{body}</w:body>"));
        let (markers, info) = (
            t.list_markers(x.body(), View::Current),
            t.list_info(x.body(), View::Current),
        );
        let ps = x.paragraphs();
        let got: Vec<_> = ps
            .iter()
            .map(|p| markers.get(&p.node).map_or("", |m| m.as_str()))
            .collect();
        assert_eq!(got, ["1.", "1.a", "1.b", "2.", "2.a", "5.", "6.", "7.", ""]);
        let values: Vec<_> = ps
            .iter()
            .filter_map(|p| info.get(&p.node))
            .map(|i| i.value)
            .collect();
        assert_eq!(values, [1, 1, 2, 2, 1, 5, 6, 3]);
    }
}
