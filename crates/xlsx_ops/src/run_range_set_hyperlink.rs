use crate::*;
use gostd::fmt::q;
use std::collections::HashSet;
use std::rc::Rc;
use xlsx_model::cell_key;

/// RangeSetHyperlink is range.set_hyperlink.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeSetHyperlink {
    #[tag(
        json = "at",
        doc = "The cell or area the link covers: Budget!A1, Budget!B2:C3 (as read lists it in hyperlinks)."
    )]
    pub at: RangeAddress,
    #[tag(
        json = "url",
        doc = "An http, https, mailto or tel URL: https://example.com/docs. The url the link at at already stores is kept as read shows it, whatever its scheme."
    )]
    pub url: Option<String>,
    #[tag(
        json = "location",
        doc = "Without url, a place in the workbook: a sheet-qualified cell or range (Budget!A1) or a defined name; $ is allowed. The location a link already stores is kept whatever it names. With url, a place in the target (a fragment)."
    )]
    pub location: Option<String>,
    #[tag(
        json = "display",
        doc = "The link's display text attribute; the cell's value is not changed."
    )]
    pub display: Option<String>,
    #[tag(
        json = "tooltip",
        doc = "The text shown when the pointer rests on the link."
    )]
    pub tooltip: Option<String>,
}

/// opRangeSetHyperlink is range.set_hyperlink's entry in the operation table.
pub(crate) fn op_range_set_hyperlink() -> OpDef {
    OpDef {
        rules: set_hyperlink_rules(),
        refuses: vec![
        no("a range that cuts a hyperlink (one that covers cells inside and outside it)").detail("the link's range"),
        no("a new url that is not absolute, has no host (http, https), has a space, or has another scheme than http, https, mailto and tel (javascript:, file:, a relative path)").code(cli::CODE_INVALID_OPERATION).at("url"),
        no("a url in a Strict workbook").at("url"),
        no("a new location naming a sheet or defined name the workbook does not have").code(cli::CODE_NOT_FOUND).at("location"),
        no("hyperlinks that cannot be read").unreadable(),
    ],
        ..new_op::<RangeSetHyperlink>(
            "range.set_hyperlink",
            "Links a cell or area to a URL or to a place in the workbook, replacing the hyperlinks inside it. The cells' values are not changed. An entry of read's hyperlinks sent back writes nothing.",
        )
    }
}

impl Spec for RangeSetHyperlink {
    /// Run writes one <hyperlink ref=at> to the sheet's hyperlinks element
    /// (created where the schema puts it), replacing every hyperlink whose
    /// range lies inside at; one whose range crosses at is operation_failed
    /// (LinksInside). With url it names an external hyperlink relationship:
    /// the replaced link's own when that already targets url, else a new
    /// one. A url other than the one the link at at's range already
    /// targets is new and must pass SafeLinkURL (invalid_operation at url,
    /// rulings F3 and R5); the stored one is kept whatever it is (R4). A
    /// relationship a replaced link named that nothing else in the
    /// sheet names any more is removed. Writing the hyperlink read shows
    /// (one link with at's range and the same fields) is a no-op. Without
    /// url, a new location must name a sheet the workbook has or a defined
    /// name; the location the link at at's range already stores is kept as
    /// it is, whatever it names (contract section 10: a dangling link the
    /// input had never blocks a change to its display or tooltip).
    /// Changed: the range.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let (xml, list) = sheet_links(&s)?;
        let inside = links_inside(&list.links, &s.name(), a.r1, a.c1, a.r2, a.c2)?;
        let mut want = LinkSpec {
            ref_: cell_key(a.r1, a.c1),
            rid: String::new(),
            location: self.location.clone().unwrap_or_default(),
            display: self.display.clone().unwrap_or_default(),
            tooltip: self.tooltip.clone().unwrap_or_default(),
        };
        if !a.single {
            want.ref_ = format!("{}:{}", want.ref_, cell_key(a.r2, a.c2));
        }
        let url = self.url.as_deref().unwrap_or_default();
        let exact = inside
            .iter()
            .map(|&i| &list.links[i as usize])
            .find(|h| h.area.bounds() == (a.r1, a.c1, a.r2, a.c2));
        if url.is_empty() && exact.is_none_or(|h| h.location != want.location) {
            want.location = quoted_location(&want.location);
        }
        let mut reuse = None;
        if let Some(h) = exact {
            if link_target(&s, &h.rid)?.is_some_and(|target| target == url) {
                reuse = Some(&h.rid);
            }
            let same = h.location == want.location
                && h.display == want.display
                && h.tooltip == want.tooltip
                && (url.is_empty() && h.rid.is_empty() || reuse.is_some());
            if same && inside.len() == 1 {
                return Ok(());
            }
        }
        if !url.is_empty() && reuse.is_none() && !safe_link_url(url) {
            let msg = format!(
                "url {}: a new link target must be an absolute http, https, mailto or tel URL without spaces or control characters (a target with no scheme, such as a relative or drive path, is refused); the url the link at at already stores is kept",
                q(url)
            );
            return Err(refuse(cli::CODE_INVALID_OPERATION, "url", msg).into());
        }
        let kept = exact.is_some_and(|h| h.location == want.location);
        if url.is_empty() && !kept {
            check_location(env, &want.location)?;
        } else if !url.is_empty() && s.strict() {
            return Err(refuse(
                cli::CODE_OPERATION_FAILED,
                "url",
                "the tool does not write URL hyperlinks in a Strict workbook",
            )
            .into());
        }
        if let Some(rid) = reuse {
            want.rid = rid.clone();
        } else if !url.is_empty() {
            want.rid = s.add_hyperlink_rel(url).map_err(link_rels_err)?;
        }
        let mut head = "";
        if !xml.is_empty()
            && let Ok(t) = ooxml_xmlscan::next(&xml, 0)
        {
            head = &xml[t.start as usize..t.end as usize];
        }
        let (prefix, ns) = rel_prefix(&[&format!("<w{}>", s.root_declarations()), head]);
        let elem = link_element(&s.prefix(), &prefix, &ns, &want, false)?;
        let wrapped = link_element(&s.prefix(), &prefix, &ns, &want, true)?;
        let out = splice_links(&xml, &list, &inside, &elem, &wrapped)?;
        s.set_element("hyperlinks", &out)?;
        drop_unused_link_rels(&s, &list, &inside, &want.rid)?;
        env.changed_facts(
            &a.sheet,
            [a.r1, a.c1, a.r2, a.c2],
            xlsx_model::Shows::HYPERLINKS,
        );
        Ok(())
    }
}

/// sheetLinks returns s's hyperlinks element as it stands ("" for none)
/// and its links. One that sheet.ReadHyperlinks cannot read (two
/// elements, a child other than hyperlink) makes the op's target
/// unreadable.
pub(crate) fn sheet_links(
    s: &xlsx_edit::Sheet,
) -> std::result::Result<(String, xlsx_sheet::HyperlinkList), gostd::Error> {
    let xml = s
        .element("hyperlinks")
        .map_err(|err| from_edit(err, "at"))?
        .unwrap_or_default();
    if xml.is_empty() {
        return Ok(Default::default());
    }
    let list = xlsx_sheet::read_hyperlinks(&xml, &s.root_declarations()).map_err(|err| {
        let msg = format!(
            "{} hyperlinks cannot be edited safely",
            xlsx_model::sheet_id(&s.name())
        );
        Rejection {
            detail: err.to_string(),
            ..refuse(cli::CODE_UNREADABLE_TARGET, "at", msg)
        }
    })?;
    Ok((xml, list))
}

/// linkTarget returns the target of relationship rid when it is an
/// external hyperlink relationship (None otherwise, and for rid "").
pub(crate) fn link_target(
    s: &xlsx_edit::Sheet,
    rid: &str,
) -> std::result::Result<Option<String>, gostd::Error> {
    if rid.is_empty() {
        return Ok(None);
    }
    let r = s.rel(rid).map_err(link_rels_err)?;
    Ok(
        r.filter(|r| r.external() && ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_HYPERLINK))
            .map(|r| r.target),
    )
}

/// linkRelsErr is the sheet's relationships failing to parse, or a new
/// relationships part that the content types cannot register: the op's
/// target cannot be edited safely.
pub(crate) fn link_rels_err(err: gostd::Error) -> gostd::Error {
    if err.find::<opc::ContentTypesError>().is_some() {
        return from_edit(err, "at");
    }
    Rejection {
        detail: err.to_string(),
        ..refuse(
            cli::CODE_UNREADABLE_TARGET,
            "at",
            "the sheet's relationships cannot be read",
        )
    }
    .into()
}

/// dropUnusedLinkRels removes the relationship of each link at the
/// indexes removed from list that no link left and no other element of
/// the sheet names (keep is the id the new link uses, "" for none). A
/// relationship of another type, or one the sheet does not have, is
/// left. Cost: one pass over the links and one over the sheet's other
/// elements, whatever the number removed.
pub(crate) fn drop_unused_link_rels(
    s: &xlsx_edit::Sheet,
    list: &xlsx_sheet::HyperlinkList,
    removed: &[i64],
    keep: &str,
) -> std::result::Result<(), gostd::Error> {
    if removed.is_empty() {
        return Ok(());
    }
    let gone: HashSet<i64> = removed.iter().copied().collect();
    let mut left = HashSet::from([keep, ""]);
    left.extend(
        list.links
            .iter()
            .enumerate()
            .filter(|(j, _)| !gone.contains(&(*j as i64)))
            .map(|(_, h)| h.rid.as_str()),
    );
    let mut outside = None;
    for &i in removed {
        let rid = list.links[i as usize].rid.as_str();
        if !left.insert(rid) {
            continue; // named by a link left, or done: once per id
        }
        if outside.is_none() {
            match s.attr_values_outside("hyperlinks") {
                Ok(values) => outside = Some(values),
                Err(_) => return Ok(()), // what names a relationship is unknown: keep them all
            }
        }
        if outside.as_ref().is_some_and(|o| o.contains_key(rid)) {
            continue;
        }
        if link_target(s, rid)?.is_none() {
            continue;
        }
        s.remove_rel(rid).map_err(link_rels_err)?;
    }
    Ok(())
}

/// plain_range returns loc without the "$" of its range, the text after
/// the last "!"; the sheet name keeps its own.
fn plain_range(loc: &str) -> String {
    let (sheet, range) = loc.split_at(loc.rfind('!').map_or(0, |i| i + 1));
    sheet.to_string() + &range.replace('$', "")
}

/// quoted_location is loc with its sheet's name in quotes when it is given
/// without those Excel needs (Tab1!A1, which it reads as two cells).
fn quoted_location(loc: &str) -> String {
    match (xlsx_model::parse_ref(&plain_range(loc)), loc.rfind('!')) {
        (Ok(r), Some(i)) if !loc.starts_with('\'') && !xlsx_formula::reads_bare(&r.sheet) => {
            xlsx_formula::quote_sheet(&r.sheet) + &loc[i..]
        }
        _ => loc.to_string(),
    }
}

/// checkLocation checks a location written without a url: a reference
/// to a range of a sheet the workbook has (model.ParseRef of it
/// without the "$" of its range, which Excel stores), or the name of
/// a defined name it has (ignoring case). A reference whose sheet is
/// missing, or a name the workbook does not define, is not_found; a
/// text with "!" that is not a reference is invalid_operation; both
/// at location.
pub(crate) fn check_location(env: &Env, loc: &str) -> std::result::Result<(), gostd::Error> {
    if let Ok(r) = xlsx_model::parse_ref(&plain_range(loc))
        && r.kind == xlsx_model::REF_RANGE
    {
        if env.ws.sheet_ref(&r.sheet).is_none() {
            return Err(refuse(
                cli::CODE_NOT_FOUND,
                "location",
                format!("the workbook has no sheet {}", q(&r.sheet)),
            )
            .into());
        }
        return Ok(());
    }
    if loc.contains('!') {
        let msg = "location must be a sheet-qualified cell or range, such as Budget!A1, or a defined name";
        return Err(refuse(cli::CODE_INVALID_OPERATION, "location", msg).into());
    }
    let names = env
        .ws
        .defined_names()
        .map_err(|err| from_edit(err, "location"))?;
    if names
        .iter()
        .any(|n| gostd::strings::equal_fold(&n.name, loc))
    {
        return Ok(());
    }
    Err(refuse(
        cli::CODE_NOT_FOUND,
        "location",
        format!("the workbook has no sheet range or defined name {}", q(loc)),
    )
    .into())
}
