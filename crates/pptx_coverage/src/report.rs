use crate::*;
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Files under eval/coverage.
pub const UNIVERSE_FILE: &str = "universe.json";

pub const COUNTS_FILE: &str = "corpus.json";

pub const REPORT_FILE: &str = "coverage.json";

pub const MARKDOWN_FILE: &str = "coverage.md";

/// statusOrder ranks overall statuses, strongest first.
pub(crate) static STATUS_ORDER: &[Status] = &[
    ROUND_TRIP_LAW,
    WRITE_CODEC,
    READ_MODELLED,
    PRESERVED_RAW,
    OMITTED_WITH_REASON,
    NON_GOAL,
    UNKNOWN,
];

/// readOrder and writeOrder list each dimension's statuses, strongest
/// first.
pub(crate) static READ_ORDER: &[Status] = &[
    READ_MODELLED,
    PRESERVED_RAW,
    OMITTED_WITH_REASON,
    NON_GOAL,
    UNKNOWN,
];

pub(crate) static WRITE_ORDER: &[Status] = &[
    ROUND_TRIP_LAW,
    WRITE_CODEC,
    PRESERVED_RAW,
    NON_GOAL,
    UNKNOWN,
];

/// rankIn returns the rank of s in order, or len(order) when absent.
pub(crate) fn rank_in(order: &[Status], s: &str) -> usize {
    order.iter().position(|x| *x == s).unwrap_or(order.len())
}

/// ReportItem is one universe item with its statuses and corpus weight.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ReportItem {
    #[tag(json = "path")]
    pub path: String,
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "read")]
    pub read: Status,
    #[tag(json = "write")]
    pub write: Status,
    #[tag(json = "status")]
    pub status: Status,
    #[tag(json = "read_by,omitempty")]
    pub read_by: &'static str,
    #[tag(json = "write_by,omitempty")]
    pub write_by: &'static str,
    /// Derived says the statuses were raised from the item's content (a
    /// root or object reference, not probed itself).
    #[tag(json = "derived,omitempty")]
    pub derived: bool,
    #[tag(json = "count")]
    pub count: i64,
    #[tag(json = "object_count")]
    pub in_obj: i64,
    /// Facets are path-level capabilities (a facet claim without a
    /// per-value Has), such as "validated".
    #[tag(json = "facets,omitempty")]
    pub facets: Vec<&'static str>,
    #[tag(json = "values,omitempty")]
    pub values: Vec<ReportValue>,
}

/// ReportValue is one value of an enumerated attribute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ReportValue {
    #[tag(json = "value")]
    pub value: String,
    #[tag(json = "read")]
    pub read: Status,
    #[tag(json = "write")]
    pub write: Status,
    #[tag(json = "facets,omitempty")]
    pub facets: Vec<&'static str>,
    #[tag(json = "count")]
    pub count: i64,
}

/// Tally counts items and their corpus weight.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Tally {
    #[tag(json = "items")]
    pub items: i64,
    #[tag(json = "weight")]
    pub weight: i64,
    /// ObjWeight is the weight found in objects only.
    #[tag(json = "object_weight")]
    pub obj_weight: i64,
}

/// Summary tallies one dimension by status.
#[derive(Clone, Default, godrive::ToJson)]
pub struct Summary(pub BTreeMap<Status, Tally>);

impl Summary {
    /// add tallies one report item into the summary.
    pub(crate) fn add(&mut self, st: Status, it: &ReportItem) {
        let t = self.0.entry(st).or_default();
        t.items += 1;
        t.weight += it.count;
        t.obj_weight += it.in_obj;
    }
}

/// ReportOp is one cell of the operation matrix.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ReportOp {
    #[tag(json = "op")]
    pub op: &'static str,
    #[tag(json = "field,omitempty")]
    pub field: &'static str,
    #[tag(json = "kind")]
    pub kind: &'static str,
    #[tag(json = "status")]
    pub status: OpStatus,
    #[tag(json = "note,omitempty")]
    pub note: String,
}

/// The universe a report is built from: its source and size.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct ReportUniverse {
    #[tag(json = "schema")]
    pub schema: String,
    #[tag(json = "sha256")]
    pub sha256: String,
    #[tag(json = "recursion_rule")]
    pub rule: String,
    #[tag(json = "items")]
    pub items: i64,
    #[tag(json = "elements")]
    pub elements: i64,
    #[tag(json = "attributes")]
    pub attributes: i64,
    #[tag(json = "any")]
    pub any: i64,
    #[tag(json = "enumerations")]
    pub enums: i64,
    #[tag(json = "enumeration_values")]
    pub enum_values: i64,
}

/// The corpus a report is weighted by: its size.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct ReportCorpus {
    #[tag(json = "corpus")]
    pub corpus: String,
    #[tag(json = "decks")]
    pub decks: i64,
    #[tag(json = "missing")]
    pub missing: i64,
    #[tag(json = "unreadable")]
    pub unreadable: i64,
    #[tag(json = "slides")]
    pub slides: i64,
    #[tag(json = "objects")]
    pub objects: i64,
    #[tag(json = "outside")]
    pub outside: i64,
}

/// Report is the joined coverage report written to coverage.json.
#[derive(Clone, Default, godrive::ToJson)]
pub struct Report {
    #[tag(json = "universe")]
    pub universe: ReportUniverse,
    #[tag(json = "corpus")]
    pub corpus: ReportCorpus,
    #[tag(json = "read")]
    pub read: Summary,
    #[tag(json = "write")]
    pub write: Summary,
    #[tag(json = "overall")]
    pub overall: Summary,
    #[tag(json = "kinds")]
    pub kinds: BTreeMap<String, Summary>,
    #[tag(json = "values")]
    pub values: BTreeMap<&'static str, Summary>,
    #[tag(json = "operations")]
    pub operations: Vec<ReportOp>,
    #[tag(json = "claims")]
    pub claims: Vec<ReportClaim>,
    #[tag(json = "items")]
    pub items: Vec<ReportItem>,
}

/// ReportClaim lists a registry claim and how many items it decides.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ReportClaim {
    #[tag(json = "by")]
    pub by: &'static str,
    #[tag(json = "dim,omitempty")]
    pub dim: Dim,
    #[tag(json = "status,omitempty")]
    pub status: Status,
    #[tag(json = "facet,omitempty")]
    pub facet: &'static str,
    #[tag(json = "items")]
    pub items: i64,
    #[tag(json = "note,omitempty")]
    pub note: &'static str,
}

/// kindOf names the table an item is reported under.
pub(crate) fn kind_of<'a>(it: &Item, u: &'a Universe) -> &'a str {
    match u
        .roots
        .iter()
        .find(|r| r.path == it.root)
        .map(|r| r.kind.as_str())
    {
        None => "slide",
        Some("factored") => "shared",
        Some(kind) => kind,
    }
}

/// Build joins the universe, the registry, the operation matrix and the
/// corpus counts.
pub fn build(u: &Universe, c: &Counts) -> gostd::Result<Report> {
    let mut r = Report::default();
    r.universe.schema = u.schema.clone();
    r.universe.sha256 = u.sha256.clone();
    r.universe.rule = u.rule.clone();
    r.universe.items = u.items.len() as i64;
    for it in &u.items {
        match it.node.as_str() {
            "element" => r.universe.elements += 1,
            "attribute" => r.universe.attributes += 1,
            "any" => r.universe.any += 1,
            _ => {}
        }
    }
    r.universe.enums = u.enums.len() as i64;
    r.universe.enum_values = u.enums.values().map(|v| v.len() as i64).sum();
    r.corpus = ReportCorpus {
        corpus: c.corpus.clone(),
        decks: c.decks,
        missing: c.missing,
        unreadable: c.unreadable,
        slides: c.slides,
        objects: c.objects,
        outside: c.outside.values().sum(),
    };

    let roots: HashSet<&str> = u.roots.iter().map(|rt| rt.path.as_str()).collect();
    let is_probed_root = |p: &str| {
        probed(
            &Item {
                path: p.to_string(),
                node: "element".to_string(),
                ..Item::default()
            },
            u,
        )
    };
    let mut items = Vec::with_capacity(u.items.len());
    let mut idx: HashMap<&str, usize> = HashMap::new();
    for (i, it) in u.items.iter().enumerate() {
        let mut ri = ReportItem {
            path: it.path.clone(),
            kind: kind_of(it, u).to_string(),
            read: UNKNOWN,
            write: UNKNOWN,
            count: c.paths.get(&it.path).copied().unwrap_or_default(),
            in_obj: c.object_paths.get(&it.path).copied().unwrap_or_default(),
            ..ReportItem::default()
        };
        let probed = probed(it, u);
        if it.node == "any" || probed {
            if let Some(cl) = decide(READ, &it.path).filter(|cl| probed || cl.status == NON_GOAL) {
                (ri.read, ri.read_by) = (cl.status, cl.by);
            }
            if let Some(cl) = decide(WRITE, &it.path).filter(|cl| probed || cl.status == NON_GOAL) {
                (ri.write, ri.write_by) = (cl.status, cl.by);
            }
        }
        idx.insert(&it.path, i);
        items.push(ri);
    }
    // Roots and object references take the strongest status of their
    // content: they are not probed themselves.
    for (i, it) in u.items.iter().enumerate().rev() {
        let par = parent_of(&it.path);
        let Some(&j) = idx.get(par) else { continue };
        if !roots.contains(par) || is_probed_root(par) {
            continue;
        }
        let (read, write) = (items[i].read, items[i].write);
        let pi = &mut items[j];
        pi.derived = true;
        if rank_in(READ_ORDER, read) < rank_in(READ_ORDER, pi.read) {
            pi.read = read;
        }
        if rank_in(WRITE_ORDER, write) < rank_in(WRITE_ORDER, pi.write) {
            pi.write = write;
        }
    }
    for (i, it) in u.items.iter().enumerate() {
        if !it.object {
            continue;
        }
        if let Some(&j) = idx.get(last_step_of(&it.path)) {
            (items[i].read, items[i].write, items[i].derived) =
                (items[j].read, items[j].write, true);
        }
    }
    for (it, ri) in u.items.iter().zip(&mut items) {
        ri.status = overall(ri.read, ri.write);
        ri.facets = facets(&it.path)
            .iter()
            .filter(|f| f.has.is_none())
            .map(|f| f.facet)
            .collect();
        if !it.enum_.is_empty() {
            ri.values = values(u, it, ri, c);
        }
        r.read.add(ri.read, ri);
        r.write.add(ri.write, ri);
        r.overall.add(ri.status, ri);
        r.kinds
            .entry(ri.kind.clone())
            .or_default()
            .add(ri.status, ri);
        for v in &ri.values {
            let vi = ReportItem {
                count: v.count,
                ..ReportItem::default()
            };
            r.values.entry("read").or_default().add(v.read, &vi);
            r.values.entry("write").or_default().add(v.write, &vi);
        }
    }
    for row in OPERATIONS.iter() {
        for &kind in KINDS {
            if let Some(&status) = row.cells.get(kind) {
                let note = row.notes.get(kind).cloned().unwrap_or_default();
                r.operations.push(ReportOp {
                    op: row.op,
                    field: row.field,
                    kind,
                    status,
                    note,
                });
            }
        }
    }
    for cl in CLAIMS.iter() {
        let decides = |it: &&ReportItem| {
            if !cl.facet.is_empty() {
                return cl.matches(&it.path);
            }
            let by = if cl.dim == WRITE {
                it.write_by
            } else {
                it.read_by
            };
            by == cl.by && decide(cl.dim, &it.path).is_some_and(|d| std::ptr::eq(d, cl))
        };
        let n = items.iter().filter(decides).count() as i64;
        r.claims.push(ReportClaim {
            by: cl.by,
            dim: cl.dim,
            status: cl.status,
            facet: cl.facet,
            items: n,
            note: cl.note,
        });
    }
    r.items = items;
    Ok(r)
}

/// Probed reports whether the tests probe an item, so that its statuses
/// come from the registry: every element and attribute below a root,
/// except xsd:any and object elements below a group or shape tree, plus
/// the roots that sit below their part's document element outside the
/// slide (layout and master colour maps, text styles, the slide size, the
/// default text style, the theme's schemes), probed by removing them.
/// Other roots, object references and xsd:any items are not probed: a
/// root or object reference takes the strongest status of its content,
/// and xsd:any only a non-goal.
pub fn probed(it: &Item, u: &Universe) -> bool {
    if let Some(r) = u.roots.iter().find(|r| r.path == it.path) {
        return r.kind == "slide" && r.path.contains('/');
    }
    it.node != "any" && !it.object && it.path.contains('/')
}

/// parentOf returns the path above p, or empty for a root.
pub(crate) fn parent_of(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |(parent, _)| parent)
}

/// lastStepOf returns the final slash-separated step of p.
pub(crate) fn last_step_of(p: &str) -> &str {
    p.rsplit_once('/').map_or(p, |(_, last)| last)
}

/// overall is the strongest of an item's read and write statuses.
pub(crate) fn overall(read: Status, write: Status) -> Status {
    if write == ROUND_TRIP_LAW || write == WRITE_CODEC {
        write
    } else if read == READ_MODELLED {
        READ_MODELLED
    } else if read == PRESERVED_RAW || write == PRESERVED_RAW {
        PRESERVED_RAW
    } else if read == OMITTED_WITH_REASON {
        OMITTED_WITH_REASON
    } else if read == NON_GOAL || write == NON_GOAL {
        NON_GOAL
    } else {
        UNKNOWN
    }
}

/// values gives each value of an enumerated item its own statuses: a
/// claim with Values covers only those, and facets list the values that
/// have them.
pub(crate) fn values(u: &Universe, it: &Item, ri: &ReportItem, c: &Counts) -> Vec<ReportValue> {
    let (rc, wc) = (decide(READ, &it.path), decide(WRITE, &it.path));
    let facets = facets(&it.path);
    let counts = c.values.get(&it.path);
    let mut out = Vec::new();
    for v in u.enums.get(&it.enum_).into_iter().flatten() {
        // The status an item has from claim c, for this value.
        let status = |st: Status, c: Option<&Claim>| match c {
            Some(c) if st == c.status && !c.covers(v) => UNKNOWN,
            _ => st,
        };
        out.push(ReportValue {
            value: v.clone(),
            read: status(ri.read, rc),
            write: status(ri.write, wc),
            facets: facets
                .iter()
                .filter(|f| f.has.is_some_and(|has| has(v)))
                .map(|f| f.facet)
                .collect(),
            count: counts.and_then(|m| m.get(v)).copied().unwrap_or_default(),
        });
    }
    out
}

/// Appends formatted text to a String.
macro_rules! w {
    ($b:expr, $($arg:tt)+) => { $b.push_str(&format!($($arg)+)) };
}

/// Reports whether a plan can set what has write status st.
fn settable(st: Status) -> bool {
    st == ROUND_TRIP_LAW || st == WRITE_CODEC
}

impl Report {
    /// Markdown renders the report's summary tables.
    pub fn markdown(&self) -> Vec<u8> {
        let mut b = String::new();
        w!(b, "# Coverage\n\n");
        w!(
            b,
            "Generated by `COVERAGE_UPDATE=1 cargo test -p pptx_coverage current`; do not edit. The registry is `crates/pptx_coverage/src/registry.rs`. "
        );
        w!(
            b,
            "Its claims were checked against the read model and the plan operations by the tests of the Go program, which is deprecated.\n\n"
        );
        let u = &self.universe;
        w!(
            b,
            "Universe: {} items ({} elements, {} attributes, {} xsd:any) from the ECMA-376 transitional schemas ",
            u.items,
            u.elements,
            u.attributes,
            u.any
        );
        w!(
            b,
            "(Apache POI {}, SHA-256 {}…); {} enumerations with {} values.\n\n",
            short_commit(&u.schema),
            first_bytes(&u.sha256, 12),
            u.enums,
            u.enum_values
        );
        let c = &self.corpus;
        w!(
            b,
            "Corpus: {}: {} decks ({} missing, {} unreadable), {} slides, {} objects. ",
            c.corpus,
            c.decks,
            c.missing,
            c.unreadable,
            c.slides,
            c.objects
        );
        w!(
            b,
            "Weight is the number of occurrences of an item in the corpus (slides' objects and slide-level context, layouts' colour maps, masters' colour maps and text styles, the presentation, themes); "
        );
        w!(
            b,
            "object weight counts occurrences inside objects only. {} occurrences fell outside the universe (extensions, mc:AlternateContent).\n\n",
            c.outside
        );

        w!(b, "## Headline\n\n");
        let (all, obj) = self.total_weight();
        w!(
            b,
            "| | by item count | by corpus weight | by object weight |\n| --- | ---: | ---: | ---: |\n"
        );
        let mut row = |name: &str, s: &Summary, sts: &[Status]| {
            let mut sum = Tally::default();
            for t in sts.iter().filter_map(|st| s.0.get(st)) {
                sum.items += t.items;
                sum.weight += t.weight;
                sum.obj_weight += t.obj_weight;
            }
            w!(
                b,
                "| {name} | {:.1}% | {:.1}% | {:.1}% |\n",
                pct(sum.items, u.items),
                pct(sum.weight, all),
                pct(sum.obj_weight, obj)
            );
        };
        row(
            "Read: shown in the views (read-modelled)",
            &self.read,
            &[READ_MODELLED],
        );
        row(
            "Read: shown, or shown as raw XML",
            &self.read,
            &[READ_MODELLED, PRESERVED_RAW],
        );
        row(
            "Write: settable by plans (round-trip-law, write-codec)",
            &self.write,
            &[ROUND_TRIP_LAW, WRITE_CODEC],
        );
        row(
            "Write: settable, or carried by the codec rewriting it",
            &self.write,
            &[ROUND_TRIP_LAW, WRITE_CODEC, PRESERVED_RAW],
        );
        row("Unknown overall (the gap)", &self.overall, &[UNKNOWN]);
        w!(b, "\n");

        for (title, s, order) in [
            ("Read status", &self.read, READ_ORDER),
            ("Write status", &self.write, WRITE_ORDER),
            ("Overall status", &self.overall, STATUS_ORDER),
        ] {
            w!(
                b,
                "## {title}\n\n| status | items | % items | weight | % weight | object weight | % object weight |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n"
            );
            for &st in order {
                let t = s.0.get(st).copied().unwrap_or_default();
                w!(
                    b,
                    "| {st} | {} | {:.1}% | {} | {:.1}% | {} | {:.1}% |\n",
                    t.items,
                    pct(t.items, u.items),
                    t.weight,
                    pct(t.weight, all),
                    t.obj_weight,
                    pct(t.obj_weight, obj)
                );
            }
            w!(b, "\n");
        }

        w!(
            b,
            "## Enumerated values\n\n| dimension | status | values | weight |\n| --- | --- | ---: | ---: |\n"
        );
        for (name, order) in [("read", READ_ORDER), ("write", WRITE_ORDER)] {
            for &st in order {
                if let Some(t) = self.values.get(name).and_then(|s| s.0.get(st)) {
                    w!(b, "| {name} | {st} | {} | {} |\n", t.items, t.weight);
                }
            }
        }
        w!(b, "\n");
        self.value_detail(&mut b);

        w!(b, "## By object kind (overall status)\n\n");
        w!(b, "| kind | items | ");
        for st in STATUS_ORDER {
            w!(b, "{st} | ");
        }
        w!(
            b,
            "weight | % weight settable | % weight shown or settable |\n| --- | ---: |"
        );
        for _ in STATUS_ORDER {
            w!(b, " ---: |");
        }
        w!(b, " ---: | ---: | ---: |\n");
        for k in [
            "shape",
            "connector",
            "group",
            "picture",
            "other",
            "slide",
            "shared",
        ] {
            let none = Summary::default();
            let s = self.kinds.get(k).unwrap_or(&none);
            let (mut n, mut wt, mut set, mut shown) = (0, 0, 0, 0);
            for (&st, t) in &s.0 {
                n += t.items;
                wt += t.weight;
                if settable(st) {
                    set += t.weight;
                }
                if settable(st) || st == READ_MODELLED {
                    shown += t.weight;
                }
            }
            w!(b, "| {k} | {n} | ");
            for st in STATUS_ORDER {
                w!(b, "{} | ", s.0.get(st).map_or(0, |t| t.items));
            }
            w!(
                b,
                "{wt} | {:.1}% | {:.1}% |\n",
                pct(set, wt),
                pct(shown, wt)
            );
        }
        w!(
            b,
            "\n`shared` holds the factored value types (colours, fill bodies, effects, 3D, list-style levels, blips), whose weight sums every position.\n\n"
        );

        w!(b, "## Operations\n\n| operation | ");
        for k in KINDS {
            w!(b, "{k} | ");
        }
        w!(b, "\n| --- |");
        for _ in KINDS {
            w!(b, " --- |");
        }
        w!(b, "\n");
        for row in OPERATIONS.iter() {
            w!(b, "| `{}`", row.op);
            if !row.field.is_empty() {
                w!(b, " {}", row.field);
            }
            w!(b, " | ");
            for k in KINDS {
                match (row.cells.get(k), row.notes.get(k)) {
                    (None, _) => w!(b, "| "),
                    (Some(st), Some(note)) if !note.is_empty() => w!(b, "{st} ({note}) | "),
                    (Some(st), _) => w!(b, "{st} | "),
                }
            }
            w!(b, "\n");
        }
        w!(b, "\n");

        let gap = |it: &ReportItem| it.status == UNKNOWN || it.status == OMITTED_WITH_REASON;
        self.gaps(
            &mut b,
            "Gaps: the 50 paths with overall status unknown or omitted most frequent in objects",
            50,
            true,
            &gap,
        );
        w!(
            b,
            "This is the prioritised gap list: occurrences inside shapes, connectors, groups, pictures and graphic frames. "
        );
        w!(
            b,
            "Factored content (colours, list-style levels...) counts only where an object holds it.\n\n"
        );
        self.gaps(
            &mut b,
            "Gaps by total weight (themes, masters and layouts included)",
            50,
            false,
            &gap,
        );
        self.gaps(
            &mut b,
            "Not shown: the 30 paths most frequent in objects that the read model neither shows nor omits with a reason",
            30,
            true,
            &|it| it.read == UNKNOWN,
        );

        w!(
            b,
            "## Registry\n\n| reader or codec | dimension | status | items | note |\n| --- | --- | --- | ---: | --- |\n"
        );
        for c in &self.claims {
            let (dim, st) = if c.facet.is_empty() {
                (c.dim, c.status)
            } else {
                ("facet", c.facet)
            };
            w!(
                b,
                "| {} | {dim} | {st} | {} | {} |\n",
                c.by,
                c.items,
                c.note
            );
        }
        b.into_bytes()
    }

    /// Lists the n items keep chooses that weigh the most, by the weight in
    /// objects or by the total.
    fn gaps(
        &self,
        b: &mut String,
        title: &str,
        n: usize,
        by_obj: bool,
        keep: &dyn Fn(&ReportItem) -> bool,
    ) {
        let weight = |it: &ReportItem| if by_obj { it.in_obj } else { it.count };
        let mut list: Vec<&ReportItem> = self
            .items
            .iter()
            .filter(|it| keep(it) && weight(it) > 0)
            .collect();
        list.sort_by_key(|it| Reverse(weight(it)));
        list.truncate(n);
        w!(
            b,
            "## {title}\n\n| # | path | weight | object weight | read | write |\n| ---: | --- | ---: | ---: | --- | --- |\n"
        );
        for (i, it) in list.iter().enumerate() {
            w!(
                b,
                "| {} | `{}` | {} | {} | {} | {} |\n",
                i + 1,
                it.path,
                it.count,
                it.in_obj,
                it.read,
                it.write
            );
        }
        w!(b, "\n");
    }

    /// valueDetail lists the enumerated attributes a reader or codec covers
    /// only in part, and the facets.
    pub(crate) fn value_detail(&self, b: &mut String) {
        #[derive(Default)]
        struct Agg<'a> {
            read: BTreeSet<&'a str>,
            write: BTreeSet<&'a str>,
            facets: BTreeMap<&'a str, Vec<&'a str>>,
            count: BTreeMap<&'a str, i64>,
            order: Vec<&'a str>,
            paths: i64,
            /// positions where a plan sets it
            settable: i64,
            /// of those, positions that refuse values outside the enumeration
            validated: i64,
        }
        let mut by_enum: BTreeMap<String, Agg> = BTreeMap::new();
        for it in &self.items {
            if it.values.is_empty() || it.read != READ_MODELLED && !settable(it.write) {
                continue;
            }
            let key = format!(
                "{}/{}",
                last_step_of(parent_of(&it.path)),
                last_step_of(&it.path)
            );
            let a = by_enum.entry(key).or_insert_with(|| Agg {
                order: it.values.iter().map(|v| v.value.as_str()).collect(),
                ..Agg::default()
            });
            a.paths += 1;
            if settable(it.write) {
                a.settable += 1;
                if it.facets.contains(&"validated") {
                    a.validated += 1;
                }
            }
            for v in &it.values {
                let value = v.value.as_str();
                if v.read == READ_MODELLED {
                    a.read.insert(value);
                }
                if settable(v.write) {
                    a.write.insert(value);
                }
                for f in &v.facets {
                    let vs = a.facets.entry(f).or_default();
                    if !vs.contains(&value) {
                        vs.push(value);
                    }
                }
                *a.count.entry(value).or_default() += v.count;
            }
        }
        w!(
            b,
            "Enumerated attributes the tool reads or writes (grouped by element/attribute over all positions): values shown, values settable, and facets.\n\n"
        );
        w!(
            b,
            "A settable attribute is validated when a plan giving a value outside the enumeration fails; otherwise the value is written as given and the file no longer conforms to the schema.\n\n"
        );
        w!(
            b,
            "| attribute | positions | values | shown | settable | validated | facets | values in corpus not settable |\n| --- | ---: | ---: | ---: | ---: | --- | --- | --- |\n"
        );
        for (n, a) in &by_enum {
            let fs: Vec<String> = a
                .facets
                .iter()
                .map(|(f, vs)| format!("{f}: {} ({})", vs.len(), vs.join(" ")))
                .collect();
            let mut missing: Vec<String> = Vec::new();
            for v in &a.order {
                let count = a.count.get(v).copied().unwrap_or_default();
                if count > 0 && !a.write.contains(v) {
                    missing.push(format!("{v} ({count})"));
                }
            }
            if missing.len() > 12 {
                let more = missing.len() - 12;
                missing.truncate(12);
                missing.push(format!("… {more} more"));
            }
            let val = if a.settable == 0 {
                String::new()
            } else if a.validated == a.settable {
                "yes".to_string()
            } else if a.validated == 0 {
                "**no**".to_string()
            } else {
                format!("{} of {} positions", a.validated, a.settable)
            };
            w!(
                b,
                "| `{n}` | {} | {} | {} | {} | {val} | {} | {} |\n",
                a.paths,
                a.order.len(),
                a.read.len(),
                a.write.len(),
                fs.join("; "),
                missing.join(", ")
            );
        }
        w!(b, "\n");
    }

    /// totalWeight sums overall weight and object weight.
    pub(crate) fn total_weight(&self) -> (i64, i64) {
        self.overall
            .0
            .values()
            .fold((0, 0), |(all, obj), t| (all + t.weight, obj + t.obj_weight))
    }
}

/// pct returns n as a percentage of d, or 0 when d is 0.
pub(crate) fn pct(n: i64, d: i64) -> f64 {
    if d == 0 {
        0.0
    } else {
        100.0 * n as f64 / d as f64
    }
}

/// The first n bytes of s, or all of it when it is shorter.
fn first_bytes(s: &str, n: usize) -> Cow<'_, str> {
    String::from_utf8_lossy(&s.as_bytes()[..n.min(s.len())])
}

/// shortCommit returns the 8-character commit from a POI URL, else the URL.
pub(crate) fn short_commit(url: &str) -> Cow<'_, str> {
    match url.split_once("/poi/") {
        Some((_, rest)) if rest.len() >= 8 => first_bytes(rest, 8),
        _ => url.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The path of a file under eval/coverage.
    fn file(name: &str) -> String {
        format!("{}/../../eval/coverage/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    /// The report built from the committed universe, corpus counts,
    /// registry and operation matrix is the committed one; COVERAGE_UPDATE
    /// writes it.
    #[test]
    fn committed_report_is_current() {
        let u = load_universe(&file(UNIVERSE_FILE)).unwrap();
        let c = load_counts(&file(COUNTS_FILE)).unwrap();
        let r = build(&u, &c).unwrap();
        for (name, got) in [
            (REPORT_FILE, marshal_stable(&r).unwrap()),
            (MARKDOWN_FILE, r.markdown()),
        ] {
            if std::env::var_os("COVERAGE_UPDATE").is_some() {
                std::fs::write(file(name), &got).unwrap();
            }
            let want = std::fs::read(file(name)).unwrap();
            let (got, want) = (
                String::from_utf8(got).unwrap(),
                String::from_utf8(want).unwrap(),
            );
            for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
                assert_eq!(g, w, "{name} line {}", i + 1);
            }
            assert!(got == want, "{name}");
        }
    }

    #[test]
    fn files_read_back() {
        let u = load_universe(&file(UNIVERSE_FILE)).unwrap();
        assert!(marshal_stable(&u).unwrap() == std::fs::read(file(UNIVERSE_FILE)).unwrap());
        let c = load_counts(&file(COUNTS_FILE)).unwrap();
        assert!(marshal_stable(&c).unwrap() == std::fs::read(file(COUNTS_FILE)).unwrap());
        let by = u.by_path();
        for p in c.paths.keys() {
            assert!(
                by.contains_key(p.as_str()),
                "{COUNTS_FILE} counts {p}, which is not in {UNIVERSE_FILE}"
            );
        }
        assert_eq!(
            load_counts(&file("absent.json")).unwrap(),
            Counts::default()
        );
        let e = load_universe("absent.json").unwrap_err();
        assert_eq!(e.to_string(), "open absent.json: no such file or directory");
    }

    #[test]
    fn short_commits() {
        assert_eq!(short_commit(SCHEMA_URL), "1243387d");
        assert_eq!(short_commit("x/poi/abc"), "x/poi/abc");
        assert_eq!(short_commit("x"), "x");
    }
}
