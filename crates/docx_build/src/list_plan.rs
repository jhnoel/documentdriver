use crate::*;
use gostd::fmt::q;
use std::collections::{BTreeMap, HashMap, HashSet};

/// ownKey is the definition key of a list without a data-list: its list
/// element.
pub(crate) fn own_key(a: &docx_html::ListAttrs) -> String {
    format!("#{}", a.id)
}

/// planKey is the definition key of a list in a plan: its data-list, or
/// its own.
pub(crate) fn plan_key(a: &docx_html::ListAttrs) -> String {
    if a.key.ok {
        return format!("={}", a.key.v);
    }
    own_key(a)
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
        let mut order: Vec<String> = Vec::new();
        for a in stories.iter().flatten() {
            if a.continuation {
                continue;
            }
            if a.level >= MAX_LEVELS {
                return Err(content_err("DOCX lists support at most nine levels"));
            }
            let d = defs.entry(plan_key(a)).or_insert_with_key(|key| {
                order.push(key.clone());
                PlanDef {
                    kind: a.format.clone(),
                    ..Default::default()
                }
            });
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
                continue;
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
        }
        for d in defs.values_mut() {
            for lv in d.levels.iter_mut().filter(|lv| !lv.set) {
                (lv.format, lv.start) = (d.kind.clone(), UNUSED_START);
            }
        }
        for story in stories {
            count(story, &defs)?;
        }
        self.plan = Some(
            defs.iter()
                .map(|(key, d)| (key.clone(), definition_levels(d)))
                .collect(),
        );
        self.order = order;
        Ok(())
    }
}

/// count counts the items of one story as read will, checking each list's
/// start against the number its definition continues with.
pub(crate) fn count(
    story: &[docx_html::ListAttrs],
    defs: &BTreeMap<String, PlanDef>,
) -> std::result::Result<(), gostd::Error> {
    // The number last counted at each level of a definition, none where
    // the level is to start again.
    let mut counters: HashMap<String, [Option<i64>; MAX_LEVELS as usize]> = HashMap::new();
    let mut seen = HashSet::new();
    for a in story {
        if a.continuation {
            continue;
        }
        let key = plan_key(a);
        let level = a.level as usize;
        let start = defs
            .get(&key)
            .and_then(|d| d.levels.get(level))
            .map_or(0, |lv| i64::from(lv.start));
        let c = counters.entry(key).or_default();
        let next = c[level].map_or(start, |n| n + 1);
        if seen.insert(a.id) && a.start_set && i64::from(a.start) != next {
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
