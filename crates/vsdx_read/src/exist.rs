use crate::*;
use std::collections::HashMap;
use vsdx_doc::Document;

/// The hint of an address of `kind` (a page or a master) that the drawing
/// `input` does not have: those it has. None for a drawing that cannot be
/// read.
pub fn exist(input: &[u8], kind: vsdx_vsd::Kind) -> Option<String> {
    let (_pkg, d, _) = open_doc(input).ok()?;
    Some(exist_in(&d, kind))
}

/// The hint of an address that names nothing in the drawing `input`: its
/// pages or masters, or the objects of the page or master it names. None
/// for an address of another kind.
pub fn there(input: &[u8], address: &str) -> Option<String> {
    let (container, object) = match address.split_once('/') {
        Some((container, rest)) => (container, Some(rest.split('/').next().unwrap_or(rest))),
        None => (address, None),
    };
    let a = vsdx_vsd::parse(container).ok()?;
    if a.kind != vsdx_vsd::KIND_PAGE && a.kind != vsdx_vsd::KIND_MASTER {
        return None;
    }
    let page = page_model(input, container, &Options::default());
    if page.is_err() {
        return exist(input, a.kind);
    }
    let object = object?;
    let ids: Vec<String> = page
        .ok()?
        .objects
        .borrow()
        .iter()
        .map(|o| o.id.clone())
        .collect();
    if ids.iter().any(|id| short_id(id) == object) {
        return None;
    }
    Some(cli::exist_in(container, "objects", &ids))
}

/// Fails when one of the ids of --ids, as shown (page0/s1) or short (s1),
/// is no object of the page or master p at address.
pub(crate) fn check_ids(p: &vsdx_model::Page, address: &str, ids: &[String]) -> gostd::Result<()> {
    let objects = p.objects.borrow();
    for id in ids {
        if !objects.iter().any(|o| o.id == *id || short_id(&o.id) == id) {
            let all: Vec<&str> = objects.iter().map(|o| o.id.as_str()).collect();
            let err = cli::err!(cli::CODE_NOT_FOUND, "--ids", "no object {id} on {address}");
            return Err(err
                .with_hint(cli::exist_in(address, "objects", &all))
                .into());
        }
    }
    Ok(())
}

/// The error of an address of kind that d's list lacks: err with the hint of
/// those there are, or, when the list cannot be read, unreadable_target.
pub(crate) fn absent(d: &Document, kind: vsdx_vsd::Kind, err: cli::Error) -> gostd::Error {
    let masters = kind == vsdx_vsd::KIND_MASTER;
    match d.unlisted(masters) {
        Some(why) => cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            err.path,
            "the {} cannot be read",
            if masters { "master list" } else { "page list" }
        )
        .with_detail(why)
        .into(),
        None => err.with_hint(exist_in(d, kind)).into(),
    }
}

/// `exist` for an open drawing. Pages that share an ID are told apart as
/// read does (page5, page5~2).
pub(crate) fn exist_in(d: &Document, kind: vsdx_vsd::Kind) -> String {
    if kind == vsdx_vsd::KIND_MASTER {
        let masters = d.masters.borrow();
        let ids: Vec<String> = masters.iter().map(|m| vsdx_vsd::master_id(m.id)).collect();
        return cli::exist("masters", &ids);
    }
    let mut seen = HashMap::new();
    let pages = d.pages.borrow();
    let ids: Vec<String> = pages
        .iter()
        .map(|p| {
            let n = seen.entry(p.id).or_insert(0);
            *n += 1;
            vsdx_vsd::page_id(p.id, *n)
        })
        .collect();
    cli::exist("pages", &ids)
}
