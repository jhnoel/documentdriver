use crate::*;
use docx_html::{ListAttrs, escape_attr};
use gostd::errorf;
use gostd::fmt::q;
use std::collections::{BTreeMap, BTreeSet, HashSet};

impl Lists {
    /// Join takes paras, the list paragraphs of one story's html in document
    /// order, against numbering, the document's numbering. Every list whose
    /// data-list names a defined list joins it (Apply then gives its
    /// paragraphs that w:numId, or nothing when the paragraph's style gives
    /// it that membership already, as a style read shows on a list item
    /// can); the others are returned, in order, for Plan. A joining list
    /// that differs from what read shows is an AttributeError.
    pub fn join(
        &mut self,
        paras: &[docx_html::ParaAttrs],
        numbering: &docx_model::Numbering,
    ) -> std::result::Result<Vec<docx_html::ListAttrs>, gostd::Error> {
        let story: Vec<ListAttrs> = paras.iter().map(|p| p.list.v.clone()).collect();
        let defined = defined_lists(&story, numbering)?;
        let (joined, rest): (Vec<ListAttrs>, Vec<ListAttrs>) = story
            .into_iter()
            .partition(|a| a.key.ok && defined.contains(&a.key.v));
        if joined.is_empty() {
            return Ok(rest);
        }
        let infos = list_infos(&joined, numbering)?;
        let mut seen = HashSet::new();
        for (a, info) in joined.iter().zip(&infos) {
            if seen.insert(a.id) {
                check_join(a, info)?;
            }
        }
        self.join = joined.into_iter().map(|a| a.key.v).collect();
        self.styled = style_lists(paras, &self.join, numbering)?;
        Ok(rest)
    }
}

/// checkJoin checks list a, which joins the defined list its data-list
/// names, against info, what read shows for its first paragraph (none:
/// the definition has no level a.Level).
pub(crate) fn check_join(
    a: &docx_html::ListAttrs,
    info: &JoinInfo,
) -> std::result::Result<(), gostd::Error> {
    let refuse = |attr: &str, msg: String| -> std::result::Result<(), gostd::Error> {
        let msg = msg
            + "; a list sent back joins the list of its data-list as read shows it, and list.set changes a list's levels";
        Err(AttributeError {
            attr: attr.into(),
            msg,
            source: String::new(),
        }
        .into())
    };
    let (level, key, text) = (a.level + 1, &a.key.v, &a.level_text);
    let Some(info) = info else {
        return refuse(
            "data-level",
            format!("{level}: list {key} has no level {level}"),
        );
    };
    if info.format != a.format {
        return refuse(
            format_attr(&a.format),
            format!(
                "list {key} is {} at level {level} and this list is {}",
                info.format, a.format
            ),
        );
    }
    if text.ok && !info.has_level_text {
        return refuse(
            "data-level-text",
            format!(
                "{}: level {level} of list {key} stores no level text",
                q(&text.v)
            ),
        );
    }
    if text.ok && info.level_text != text.v {
        return refuse(
            "data-level-text",
            format!(
                "{}: level {level} of list {key} has the level text {}",
                q(&text.v),
                q(&info.level_text)
            ),
        );
    }
    if a.start_set && i64::from(a.start) != info.value {
        let next = info.value;
        return refuse(
            "start",
            format!(
                "{}: this list continues list {key}, whose next number at level {level} here is {next}: write start=\"{next}\" or leave start out",
                a.start
            ),
        );
    }
    Ok(())
}

/// formatAttr names the attribute a list's format came from as read
/// writes it: type for the formats type spells (decimal, letters,
/// Roman numerals), data-format for the others (a <ul> is bullet).
pub(crate) fn format_attr(format: &str) -> &'static str {
    match format {
        "decimal" | "lowerLetter" | "upperLetter" | "lowerRoman" | "upperRoman" => "type",
        _ => "data-format",
    }
}

/// joinInfo is what read shows for a joining list's paragraph: none
/// when its level is not defined.
pub(crate) type JoinInfo = Option<docx_model::ListInfo>;

/// definedLists returns the data-list values of story that name a list
/// the numbering defines: a w:num with at least one level read can show.
pub(crate) fn defined_lists(
    story: &[docx_html::ListAttrs],
    numbering: &docx_model::Numbering,
) -> std::result::Result<BTreeSet<String>, gostd::Error> {
    let mut probe = Vec::new();
    let mut asked = HashSet::new();
    for a in story {
        if !a.key.ok || !asked.insert(&a.key.v) {
            continue;
        }
        probe.extend((0..MAX_LEVELS).map(|level| ListAttrs {
            key: a.key.clone(),
            level,
            ..Default::default()
        }));
    }
    if probe.is_empty() {
        return Ok(BTreeSet::new());
    }
    let infos = list_infos(&probe, numbering)?;
    Ok(probe
        .into_iter()
        .zip(infos)
        .filter(|(_, info)| info.is_some())
        .map(|(a, _)| a.key.v)
        .collect())
}

/// styleLists returns, for each paragraph style of the joining paragraphs
/// of paras (their data-list in join), the list membership read shows for
/// a paragraph of that style alone, as membershipKey spells it; a style
/// that gives none is left out.
pub(crate) fn style_lists(
    paras: &[docx_html::ParaAttrs],
    join: &BTreeSet<String>,
    numbering: &docx_model::Numbering,
) -> std::result::Result<BTreeMap<String, String>, gostd::Error> {
    let mut styles: Vec<String> = Vec::new();
    let mut p_prs = Vec::new();
    let mut seen = HashSet::new();
    for p in paras {
        let s = style_of(p);
        let key = &p.list.v.key;
        if s.is_empty() || seen.contains(&s) || !key.ok || !join.contains(&key.v) {
            continue;
        }
        p_prs.push(format!(r#"<w:pStyle w:val="{}"/>"#, escape_attr(&s)));
        seen.insert(s.clone());
        styles.push(s);
    }
    if styles.is_empty() {
        return Ok(BTreeMap::new());
    }
    let infos = shown_lists(&p_prs, numbering)?;
    Ok(styles
        .into_iter()
        .zip(infos)
        .filter_map(|(s, info)| info.map(|i| (s, membership_key(&i.id, i.level))))
        .collect())
}

/// membershipKey is a list membership, w:numId and level, as styleLists
/// keys it.
pub(crate) fn membership_key(num_id: &str, level: u32) -> String {
    format!("{num_id}/{level}")
}

/// listInfos returns what read shows for each of paras, list paragraphs
/// with a data-list, written in order as one story whose paragraphs carry
/// only their w:numPr.
pub(crate) fn list_infos(
    paras: &[docx_html::ListAttrs],
    numbering: &docx_model::Numbering,
) -> std::result::Result<Vec<JoinInfo>, gostd::Error> {
    let p_prs: Vec<String> = paras
        .iter()
        .map(|a| {
            format!(
                r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr>"#,
                a.level,
                escape_attr(&a.key.v)
            )
        })
        .collect();
    shown_lists(&p_prs, numbering)
}

/// shownLists returns what read shows for a story of one paragraph per
/// pPrs entry, in order, each holding only that w:pPr content: read's
/// own count, model.Numbering.ListInfo.
pub(crate) fn shown_lists(
    p_prs: &[String],
    numbering: &docx_model::Numbering,
) -> std::result::Result<Vec<JoinInfo>, gostd::Error> {
    let mut b = format!(r#"<w:hdr xmlns:w="{}">"#, docx_model::NSW);
    for p in p_prs {
        b.push_str("<w:p><w:pPr>");
        b.push_str(p);
        b.push_str("</w:pPr></w:p>");
    }
    b.push_str("</w:hdr>");
    let doc = ooxml_tree::parse(b.as_bytes())
        .map_err(|err| errorf!(wrap err; "build: a story's list paragraphs: {err}"))?;
    let root = doc
        .root()
        .ok_or_else(|| gostd::errors::new("build: a story's list paragraphs: no root element"))?;
    let ps = docx_model::paragraphs_in(root);
    if ps.len() != p_prs.len() {
        return Err(errorf!(
            "build: a story's list paragraphs: {} of {}",
            ps.len(),
            p_prs.len()
        ));
    }
    let mut shown = numbering.list_info(root, docx_model::View::Current);
    Ok(ps.iter().map(|p| shown.remove(&p.node)).collect())
}
