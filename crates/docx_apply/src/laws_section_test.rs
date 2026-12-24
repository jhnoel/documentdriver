//! The laws of section.set_margins, section.set_layout and
//! section.set_first_page: the five laws of the laws crate over the body's
//! sections, in each change mode, and the change-mode law (direct equals
//! track with its revisions accepted).
use crate::laws_test::*;
use docx_model as model;
use gostd::rand::Rand;
use laws::{ModeClass, ModeSuite, Private, Report, Suite, Target};
use ooxml_tree::Node;

/// SectionLaw is one section property as a law suite: how a section's
/// w:sectPr shows it, and the operation that sets it.
pub(crate) struct SectionLaw<V> {
    name: &'static str,
    /// read is the property of a section's w:sectPr; None leaves the
    /// section out (a value the operation cannot write back as read).
    read: fn(Node) -> Option<V>,
    /// guarded reports whether the operation refuses a section with a
    /// pending property change in a mode: such sections are left out.
    guarded: fn(&str) -> bool,
    show: fn(&V) -> String,
    /// op is the operation (JSON) that sets the section at an address.
    op: fn(&str, &V) -> String,
    vary: fn(&mut Rand, &V) -> V,
}

/// section_of is the 1-based number of the section whose w:sectPr is e, or
/// 0.
fn section_of(e: Node) -> usize {
    if !model::is_w(e, "sectPr") {
        return 0;
    }
    let body = std::iter::successors(e.parent(), |p| p.parent())
        .filter(|&p| model::is_w(p, "body"))
        .last();
    let Some(body) = body else { return 0 };
    let own = |c: Node| match c {
        c if model::is_w(c, "p") || model::is_w(c, "tbl") => model::find_sect_pr(c),
        c => Some(c).filter(|&c| model::is_w(c, "sectPr")),
    };
    body.children_seq()
        .filter_map(own)
        .position(|s| s == e)
        .map_or(0, |i| i + 1)
}

/// apply_ops applies operations (JSON) as one plan in mode.
pub(crate) fn apply_ops(src: &str, dst: &str, mode: &str, ops: &[String]) -> gostd::Result<()> {
    run_plan(src, dst, mode, &format!("[{}]", ops.join(",")))
}

impl<V: Clone + Default> SectionLaw<V> {
    /// suite is the property's law suite in mode.
    pub(crate) fn suite(&'static self, mode: &'static str) -> Suite<'static, V, String> {
        Suite {
            name: format!("{} {mode}", self.name),
            read: Box::new(move |path| {
                let d = model::open_document(&read_file(path))?;
                if d.xml.body().is_none() {
                    return Err(gostd::errorf!("no body"));
                }
                let part = d.pkg.document_part_name();
                let pending = |s| {
                    model::child_w(s, "sectPrChange")
                        .is_some_and(|c| model::attr_or(c, "author") != LAW_AUTHOR)
                };
                let sections = docx_view::sect_pr_nodes(&d.xml).into_iter().enumerate();
                let open = sections.filter(|&(_, s)| !((self.guarded)(mode) && pending(s)));
                Ok(open
                    .filter_map(|(i, s)| {
                        Some((
                            Target {
                                part: part.clone(),
                                addr: format!("section:{}", i + 1),
                            },
                            (self.read)(s)?,
                        ))
                    })
                    .collect())
            }),
            show: Box::new(self.show),
            set: Box::new(|t, v| (self.op)(&t.addr, v)),
            vary: Box::new(|rng, _, v| (self.vary)(rng, v)),
            apply: Box::new(move |src, dst, ops| apply_ops(src, dst, mode, ops)),
            refused: Box::new(refused),
            units: docx_edit::units(),
            owns: Box::new(|t, e| format!("section:{}", section_of(e)) == t.addr),
            fail: Box::new(|| (self.op)("section:999", &V::default())),
            undo: None,
            sticky: None,
            budget: 0,
        }
    }

    /// check runs the five laws in both change modes on every input and
    /// fails unless they read targets values.
    fn check(&'static self, seed: u64, targets: usize) {
        let mut reports = Vec::new();
        for input in law_inputs() {
            let stored = stored_section_ids(&input);
            reports.extend(
                [laws::TRACK, laws::DIRECT].map(|mode| self.suite(mode).check(&stored.path, seed)),
            );
        }
        let sum = |f: fn(&Report) -> usize| reports.iter().map(f).sum::<usize>();
        assert_eq!(
            [
                sum(|r| r.unreadable),
                sum(|r| r.targets),
                sum(|r| r.inverse_ok)
            ],
            [0, targets, targets],
            "{}: {reports:?}",
            self.name
        );
        assert!(
            sum(|r| r.sequence_pairs) > 0 && sum(|r| r.atomic_stages) > 0,
            "{}: {reports:?}",
            self.name
        );
    }
}

/// section_mode_suite is a section operation's change-mode law for one
/// plan: direct equals track with its revisions accepted, and a refusal in
/// one mode only is a documented guard (another author's pending section
/// change in track mode, any pending change in direct mode).
///
/// An operation on a body's implicit final section adds the body's
/// w:sectPr, which Word cannot track: rejecting keeps it, empty, where the
/// input had none. An empty w:sectPr means what none does, so read's
/// "implicit" marker is not compared.
pub(crate) fn section_mode_suite(class: ModeClass, ops: &str) -> ModeSuite<'static> {
    ModeSuite {
        project: Box::new(|path| Ok(project_no_source(path)?.replace(r#""implicit":true,"#, ""))),
        guarded: Some(Box::new(|_, e| {
            refusal(e).is_some_and(|d| d.message.contains("pending property change"))
        })),
        ..mode_suite(ops, class, ops)
    }
}

/// check_modes runs the change-mode law of each plan on every input.
fn check_modes(plans: &[&str]) {
    for input in law_inputs() {
        for ops in plans {
            section_mode_suite(ModeClass::AcceptAuthored, ops).check(&input);
        }
    }
}

/// stored_section_ids is a private copy of src with its repaired paragraph
/// ids stored, as any writing plan stores them: the untargeted law then
/// sees only what the operation changed.
pub(crate) fn stored_section_ids(src: &str) -> Private {
    let copy = laws::private(src);
    let source = gostd::hash::sha256(&read_file(src));
    let mut opened = None;
    let tx = plan::begin(
        &copy.path,
        &mut |pkg| {
            let ws =
                docx_edit::new(pkg, docx_edit::Options { source }).expect("the law inputs open");
            opened = Some(ws.clone());
            ws
        },
        &[],
    )
    .unwrap();
    let ws = opened.expect("begin opens the workspace");
    let (part, uri) = (ws.document_part().to_string(), &docx_edit::w14().uris[0]);
    let mut missing = model::XML {
        doc: ws.tree(&part).unwrap(),
    }
    .all_paragraphs();
    missing.retain(|p| p.attr_ns(uri, "paraId").is_none());
    if missing.is_empty() {
        tx.rollback();
        return copy;
    }
    ws.core()
        .ensure_root_namespace(&part, "w14", uri, true)
        .unwrap();
    for p in missing {
        if let Some(id) = ws.para_id(p) {
            ws.core().repair(&part, p, "w14:paraId", &id.id).unwrap();
        }
    }
    tx.commit()
        .unwrap_or_else(|e| panic!("{src}: storing the repaired ids: {e}"));
    copy
}

/// MARGIN_NAMES are a section's page margins, in the order Margins holds
/// them.
const MARGIN_NAMES: [&str; 7] = [
    "top", "right", "bottom", "left", "header", "footer", "gutter",
];

/// Margins are a section's seven page margins in twips.
pub(crate) type Margins = [i64; 7];

/// pts is a length in twips as points.
fn pts(twips: i64) -> String {
    gostd::strconv::format_float(twips as f64 / 20.0, 'f', -1, 64)
}

/// MAX_TWIPS is the longest page measure an operation writes.
const MAX_TWIPS: i64 = 31680;

/// MARGIN_LAW is section.set_margins.
pub(crate) static MARGIN_LAW: SectionLaw<Margins> = SectionLaw {
    name: "section.set_margins",
    guarded: |mode| mode == laws::TRACK,
    read: |sect| {
        let mar = model::child_w(sect, "pgMar")?;
        let mut m = Margins::default();
        for (v, name) in m.iter_mut().zip(MARGIN_NAMES) {
            *v = model::twips_measure(&model::attr(mar, name)?)
                .filter(|x| (0..=MAX_TWIPS).contains(x))?;
        }
        Some(m)
    },
    show: |m| format!("{m:?}"),
    op: |addr, m| {
        let fields: String = MARGIN_NAMES
            .iter()
            .zip(m)
            .map(|(name, &v)| format!(r#","{name}":{}"#, pts(v)))
            .collect();
        format!(r#"{{"op":"section.set_margins","at":"{addr}"{fields}}}"#)
    },
    vary: |rng, m| {
        let mut m = *m;
        let k = rng.int_n(7) as usize;
        let d = 20 * (1 + rng.int_n(20));
        m[k] += if m[k] >= 31000 { -d } else { d };
        m
    },
};

/// section.set_margins keeps its laws on every input.
#[test]
fn section_margins_laws() {
    MARGIN_LAW.check(1, 7);
    check_modes(&[
        r#"[{"op":"section.set_margins","top":30,"left":90.5}]"#,
        r#"[{"op":"section.set_margins","at":"section:final","gutter":12}]"#,
    ]);
}

/// PageSize is a section's page width and height in twips and its
/// orientation.
#[derive(Clone, Copy, Default)]
struct PageSize {
    w: i64,
    h: i64,
    landscape: bool,
}

/// LAYOUT_LAW is section.set_layout.
static LAYOUT_LAW: SectionLaw<PageSize> = SectionLaw {
    name: "section.set_layout",
    guarded: |_| true,
    read: |sect| {
        let num = |n: Option<Node>, local: &str, def: i64| match model::attr(n, local) {
            Some(v) => v.parse::<i64>().ok(),
            None => Some(def),
        };
        let size = model::child_w(sect, "pgSz")?;
        let (w, h) = (num(Some(size), "w", -1)?, num(Some(size), "h", -1)?);
        let landscape = match model::attr_or(size, "orient").as_ref() {
            "" | "portrait" => false,
            "landscape" => true,
            _ => return None,
        };
        let page = 1..=MAX_TWIPS;
        if !page.contains(&w) || !page.contains(&h) || if landscape { w < h } else { w > h } {
            return None;
        }
        // The operation refuses columns that do not fit: leave such
        // sections out, and those with columns of their own widths.
        let (mar, cols) = (model::child_w(sect, "pgMar"), model::child_w(sect, "cols"));
        if cols.is_some_and(|c| model::child_w(c, "col").is_some()) {
            return None;
        }
        // A value that is no number counts as 0 here.
        let part = |n, local, def| num(n, local, def).unwrap_or(0);
        let area = w - part(mar, "left", 1440) - part(mar, "right", 1440) - part(mar, "gutter", 0);
        let gaps = part(cols, "space", 720) * (part(cols, "num", 1) - 1).max(0);
        (area > 0 && gaps < area).then_some(PageSize { w, h, landscape })
    },
    show: |p| format!("{}x{} {}", p.w, p.h, p.landscape),
    op: |addr, p| {
        let (w, h) = if p.w == 0 { (12240, 15840) } else { (p.w, p.h) };
        let orientation = if p.landscape { "landscape" } else { "portrait" };
        format!(
            r#"{{"op":"section.set_layout","at":"{addr}","width":{},"height":{},"orientation":"{orientation}"}}"#,
            pts(w),
            pts(h)
        )
    },
    vary: |rng, p| {
        let (mut p, d) = (*p, 20 * (1 + rng.int_n(20)));
        let side = if p.landscape { &mut p.w } else { &mut p.h };
        *side = (*side + d).min(MAX_TWIPS);
        p
    },
};

/// section.set_layout keeps its laws on every input.
#[test]
fn section_layout_laws() {
    LAYOUT_LAW.check(2, 6);
    check_modes(&[
        r#"[{"op":"section.set_layout","orientation":"landscape","columns":2,"break_type":"continuous"}]"#,
        r#"[{"op":"section.set_layout","at":"section:final","page_size":"a4","page_number_format":"lowerRoman","page_number_start":3}]"#,
    ]);
}

/// FIRST_PAGE_LAW is section.set_first_page.
static FIRST_PAGE_LAW: SectionLaw<bool> =
    SectionLaw {
        name: "section.set_first_page",
        guarded: |_| true,
        read: |sect| {
            Some(model::child_w(sect, "titlePg").is_some_and(|t| {
                !matches!(model::attr_or(t, "val").as_ref(), "0" | "false" | "off")
            }))
        },
        show: bool::to_string,
        op: |addr, on| format!(r#"{{"op":"section.set_first_page","at":"{addr}","enabled":{on}}}"#),
        vary: |_, on| !on,
    };

/// section.set_first_page keeps its laws on every input.
#[test]
fn section_first_page_laws() {
    FIRST_PAGE_LAW.check(3, 8);
    check_modes(&[
        r#"[{"op":"section.set_first_page","enabled":true}]"#,
        r#"[{"op":"section.set_first_page","at":"section:final","enabled":true}]"#,
        r#"[{"op":"section.set_first_page","enabled":false}]"#,
        r#"[{"op":"section.set_first_page","at":"section:final","enabled":false}]"#,
    ]);
}

/// break_type of a new boundary is how the section after it starts; the one
/// before it starts as the section it was split from did.
#[test]
fn boundary_break_type() {
    let (dir, src) = write_docx(r#"<w:p w14:paraId="0000000A"/><w:p w14:paraId="0000000B"/>"#);
    let start = r#"[{"op":"section.set_layout","at":"section:1","break_type":"continuous"}]"#;
    run_plan(&src, &src, laws::DIRECT, start).unwrap();
    let out = dir.file("out.docx");
    for (rest, want) in [
        ("", ["continuous", "continuous"]),
        (r#","break_type":"odd_page""#, ["continuous", "oddPage"]),
    ] {
        let op = format!(r#"[{{"op":"section.set_boundary","at":"0000000A"{rest}}}]"#);
        run_plan(&src, &out, laws::DIRECT, &op).unwrap();
        let xml = main_xml(&out);
        let types: Vec<&str> = (xml.split(r#"<w:type w:val=""#).skip(1))
            .filter_map(|s| s.split('"').next())
            .collect();
        assert_eq!(types, want, "{op}");
    }
}
