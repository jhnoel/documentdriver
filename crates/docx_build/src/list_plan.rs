use crate::*;
use gostd::fmt::q;
use std::collections::{BTreeMap, HashMap, HashSet};

/// ownKey is the definition key of a list that is a definition of its own:
/// its list element.
pub(crate) fn own_key(a: &docx_html::ListAttrs) -> String {
    format!("#{}", a.id)
}

/// planLevel is one level of a planned definition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PlanLevel {
    pub(crate) set: bool,
    pub(crate) format: String,
    pub(crate) start: u32,
    /// text is the level text a list at this level gave, when one did.
    pub(crate) text: docx_html::Opt<String>,
}

/// planDef is a planned numbering definition.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PlanDef {
    pub(crate) levels: [PlanLevel; MAX_LEVELS as usize],
    /// kind is the format of the definition's first list, the format of
    /// every level no list is at.
    pub(crate) kind: String,
}

/// maxLevels is the number of levels of a numbering definition.
pub(crate) const MAX_LEVELS: u32 = 9;

/// unusedStart is the start of a level no list is at (ruling B20); its
/// format is the definition's kind and its text templateLabel's for it.
pub(crate) const UNUSED_START: u32 = 1;

impl Lists {
    /// Plan derives the numbering definitions of stories, the list
    /// paragraphs of each story (the body, then each header and footer) in
    /// document order, for Apply. A list attribute it cannot build is an
    /// AttributeError naming it.
    pub fn plan(
        &mut self,
        stories: &[Vec<docx_html::ListAttrs>],
    ) -> std::result::Result<(), gostd::Error> {
        let mut defs: BTreeMap<String, PlanDef> = BTreeMap::new();
        for a in stories.iter().flatten().filter(|a| !a.continuation) {
            if a.level >= MAX_LEVELS {
                return Err(content_err("DOCX lists support at most nine levels"));
            }
            if a.key.ok {
                let def = defs.entry(format!("={}", a.key.v));
                named_level(def.or_insert_with(|| PlanDef::of(a)), a)?;
            }
        }
        // The levels the lists with a data-list set: they stay as written.
        let named: HashSet<(String, u32)> = (defs.iter())
            .flat_map(|(key, d)| {
                let set = (0..).zip(&d.levels).filter(|(_, lv)| lv.set);
                set.map(|(level, _)| (key.clone(), level))
            })
            .collect();
        let mut homes = HashMap::new();
        let mut order = Vec::new();
        for story in stories {
            count(story, &named, &mut defs, &mut homes, &mut order)?;
        }
        for d in defs.values_mut() {
            for lv in d.levels.iter_mut().filter(|lv| !lv.set) {
                (lv.format, lv.start) = (d.kind.clone(), UNUSED_START);
            }
        }
        self.plan = Some(
            defs.iter()
                .map(|(key, d)| (key.clone(), definition_levels(d)))
                .collect(),
        );
        self.homes = homes.into_iter().map(|(id, h)| (id, h.key)).collect();
        self.order = order;
        Ok(())
    }
}

impl PlanDef {
    /// of is the definition whose first list is a's, without its levels.
    fn of(a: &docx_html::ListAttrs) -> PlanDef {
        PlanDef {
            kind: a.format.clone(),
            ..Default::default()
        }
    }
}

/// named_level sets the level of d that a, a list with a data-list, is at,
/// or checks that an earlier list set it the same.
fn named_level(d: &mut PlanDef, a: &docx_html::ListAttrs) -> std::result::Result<(), gostd::Error> {
    let lv = &mut d.levels[a.level as usize];
    if !lv.set {
        (lv.set, lv.format, lv.start) = (true, a.format.clone(), a.start);
    } else if lv.format != a.format {
        let msg = format!(
            "{}: level {} of this list is {} in an earlier list and {} here; a level of one list has one format",
            q(&a.key.v),
            a.level + 1,
            lv.format,
            a.format
        );
        return Err(AttributeError {
            attr: "data-list".into(),
            msg,
            source: String::new(),
        }
        .into());
    }
    if !a.level_text.ok {
        return Ok(());
    }
    if !lv.text.ok {
        lv.text = a.level_text.clone();
    } else if lv.text.v != a.level_text.v {
        let msg = format!(
            "{}: level {} of data-list {} has the level text {} in an earlier list; a level of one list has one level text (list.set changes a list's levels)",
            q(&a.level_text.v),
            a.level + 1,
            q(&a.key.v),
            q(&lv.text.v)
        );
        return Err(AttributeError {
            attr: "data-level-text".into(),
            msg,
            source: String::new(),
        }
        .into());
    }
    Ok(())
}

/// Home is where a list element is: the key of its definition, and its level.
struct Home {
    key: String,
    level: u32,
}

/// Counters are the number last counted at each level of a definition, None
/// where the level is to start again.
type Counters = [Option<i64>; MAX_LEVELS as usize];

/// inherits reports whether a, the first item of a list without a data-list,
/// can be a level of d, its parent's definition: a level no list is at yet,
/// or one of the same format and text whose next number is a's.
fn inherits(d: &PlanDef, a: &docx_html::ListAttrs, counted: Option<&Counters>) -> bool {
    let level = a.level as usize;
    let lv = &d.levels[level];
    let start = i64::from(lv.start);
    let next = counted.and_then(|c| c[level]).map_or(start, |n| n + 1);
    !lv.set
        || lv.format == a.format
            && (!a.level_text.ok || a.level_text == lv.text)
            && (a.format == "bullet" || next == i64::from(a.start))
}

/// count gives each list of one story its home, adding to defs the
/// definitions and levels of the lists without a data-list, and to order the
/// keys as they come. It counts the items as read will, checking each list's
/// start against the number its definition continues with. named are the
/// levels lists with a data-list set.
fn count(
    story: &[docx_html::ListAttrs],
    named: &HashSet<(String, u32)>,
    defs: &mut BTreeMap<String, PlanDef>,
    homes: &mut HashMap<u32, Home>,
    order: &mut Vec<String>,
) -> std::result::Result<(), gostd::Error> {
    let mut counters: HashMap<String, Counters> = HashMap::new();
    let mut ordered: HashSet<String> = order.iter().cloned().collect();
    let mut seen = HashSet::new();
    for a in story.iter().filter(|a| !a.continuation) {
        let level = a.level as usize;
        let first = seen.insert(a.id);
        if first {
            let parent = homes.get(&a.parent).filter(|h| h.level < a.level);
            let key = if a.key.ok {
                format!("={}", a.key.v)
            } else {
                parent
                    .filter(|h| !named.contains(&(h.key.clone(), a.level)))
                    .filter(|h| {
                        let d = defs.get(&h.key);
                        d.is_some_and(|d| inherits(d, a, counters.get(&h.key)))
                    })
                    .map_or_else(|| own_key(a), |h| h.key.clone())
            };
            let d = defs.entry(key.clone()).or_insert_with(|| PlanDef::of(a));
            let lv = &mut d.levels[level];
            if !lv.set {
                (lv.set, lv.format, lv.start) = (true, a.format.clone(), a.start);
                lv.text = a.level_text.clone();
            }
            if ordered.insert(key.clone()) {
                order.push(key.clone());
            }
            homes.insert(
                a.id,
                Home {
                    key,
                    level: a.level,
                },
            );
        }
        let Some(home) = homes.get(&a.id) else {
            continue;
        };
        let start = defs
            .get(&home.key)
            .map_or(0, |d| i64::from(d.levels[level].start));
        let c = counters.entry(home.key.clone()).or_default();
        let next = c[level].map_or(start, |n| n + 1);
        if first && a.start_set && i64::from(a.start) != next {
            let msg = format!(
                "{}: this list continues data-list {}, whose next number at level {} is {next}: write start=\"{next}\" or leave start out",
                a.start,
                q(&a.key.v),
                a.level + 1
            );
            return Err(AttributeError {
                attr: "start".into(),
                msg,
                source: String::new(),
            }
            .into());
        }
        c[level] = Some(next);
        c[level + 1..].fill(None);
    }
    Ok(())
}

/// definitionLevels are the nine levels of planned definition d: the
/// template's indents, each level's format and start, and its level text
/// (the one a list gave, else the template's).
pub(crate) fn definition_levels(d: &PlanDef) -> Vec<ListLevel> {
    let mut out = template_levels("decimal", 1);
    for (i, (l, lv)) in out.iter_mut().zip(&d.levels).enumerate() {
        l.label = if lv.text.ok {
            lv.text.v.clone()
        } else {
            template_label(&lv.format, i as i64)
        };
        (l.format, l.start) = (lv.format.clone(), lv.start);
    }
    out
}

/// ListParagraphs appends the list membership of every list paragraph of
/// blocks, table cells included, to out in document order: one story's
/// input to Plan.
pub fn list_paragraphs(out: &mut Vec<docx_html::ListAttrs>, blocks: &[Block]) {
    for b in blocks {
        if let Some(t) = &b.table {
            for c in t.rows.iter().flat_map(|r| &r.cells) {
                list_paragraphs(out, &c.blocks);
            }
            continue;
        }
        if let Some(p) = &b.para
            && p.attrs.list.ok
        {
            out.push(p.attrs.list.v.clone());
        }
    }
}
