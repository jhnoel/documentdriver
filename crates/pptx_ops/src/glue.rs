//! Glue: what a connector's end is attached to, "s12:3" or "s12:top".
use crate::*;
use gostd::fmt::q;
use gostd::{Result, bail, errorf, strconv};
use pptx_derive::Site;
use pptx_ops_edit as edit;
use pptx_ops_edit::{Ref, check_attr};
use pptx_ops_prop as prop;

/// How many sites an error lists.
const SITE_LIST_MAX: usize = 20;

/// How much nearer the middle of a side, in EMU, a site must be than one
/// with a lower number to be the one the side names.
const NEARER: f64 = 1.0;

/// Glue is a glue reference taken apart.
enum Glue<'a> {
    None,
    End(End<'a>),
}

/// End is the object and the site of a glue reference.
struct End<'a> {
    /// The slide of a full address, slide1 or $name.
    slide: Option<&'a str>,
    /// The object, "s12", "$name", or the "#17" read shows for an id that
    /// names no single object.
    obj: &'a str,
    site: At<'a>,
}

/// At is the place on the object: a side's name or the site's number.
enum At<'a> {
    Side(&'a str),
    Site(&'a str),
}

/// parse_glue takes a glue reference apart, without judging the names in it.
fn parse_glue(s: &str) -> Result<Glue<'_>> {
    if s == "none" {
        return Ok(Glue::None);
    }
    let Some((obj, site)) = s.rsplit_once(':') else {
        bail!(
            "{}: want object:site, such as s12:3, s12:top or $cache:1, or none",
            q(s)
        );
    };
    let (slide, obj) = match obj.split_once('/') {
        Some((slide, obj)) => (Some(slide), obj),
        None => (None, obj),
    };
    let site = if geom::is_side(site) {
        At::Side(site)
    } else {
        At::Site(site)
    };
    Ok(Glue::End(End { slide, obj, site }))
}

/// check_glue checks a glue reference's syntax and site number; the object
/// it names resolves when the operation runs.
pub(crate) fn check_glue(s: &str) -> Result<()> {
    let Glue::End(end) = parse_glue(s)? else {
        return Ok(());
    };
    if let At::Site(site) = end.site
        && let Err(err) = check_attr("a:CT_Connection", "idx", site)
    {
        bail!(wrap err; "{} is not a site of {}: want its number, from 0, or its side: top, right, bottom or left", q(site), end.obj);
    }
    if let Some(raw) = end.obj.strip_prefix('#') {
        if let Err(err) = check_attr("a:CT_Connection", "id", raw) {
            bail!(wrap err; "{} is not an object's id", q(raw));
        }
        return Ok(());
    }
    // An alias stands alone; a full address names the object by its id.
    let alias = end.slide.is_none() && edit::parse_alias(end.obj).is_some();
    if !alias && !edit::valid_object_id(end.obj) {
        bail!(
            "{}: {} is not an object on the connector's slide; want object:site as {} shows it, such as s12:3, s12~2:3 or $cache:1, or none",
            q(s),
            q(end.obj),
            cli::spell("pptx", "read")
        );
    }
    Ok(())
}

impl Compiler {
    /// glue checks the names in the glue reference the field holds: an alias
    /// must be an object's, defined by an earlier operation, and the object
    /// on the connector's own slide.
    pub(crate) fn glue(&mut self, field: &str, spec: &Opt<String>, slide: &str) {
        let Ok(Glue::End(end)) = parse_glue(&spec.v) else {
            return;
        };
        let at = match end.slide {
            _ if !spec.set || check_glue(&spec.v).is_err() => return,
            Some(on) => format!("{on}/{}", end.obj),
            None if end.obj.starts_with('$') => end.obj.to_string(),
            None => return,
        };
        let Some((on, _)) = self.addr(field, &at, true) else {
            return;
        };
        // Whether an alias of a slide names the same slide is known when
        // the operation runs.
        if on != slide && !on.starts_with('$') && !slide.starts_with('$') {
            self.fail(field, other_slide(&at, &on));
        }
    }
}

/// other_slide says that a connector is not glued to the object at, which
/// is on the slide on.
fn other_slide(at: &str, on: &str) -> String {
    format!("{at} is on {on}; a connector is glued to an object of its own slide")
}

/// Glued is a glue reference resolved on the slide.
pub(crate) struct Glued {
    pub end: prop::GlueEnd,
    /// The site it names, or why it is not known.
    pub site: Result<Site>,
}

impl Tx {
    /// glue_end resolves the glue reference s, as a plan's field (from_glue
    /// or to_glue) gives it for a connector of the slide, to the site as the
    /// file holds it. held is the glue the connector has: its number stays
    /// valid whatever sites the object has. An object the slide lacks, a
    /// site the object lacks and a side without one are not_found at field.
    pub(crate) fn glue_end(
        &self,
        field: &str,
        slide: &str,
        s: &str,
        held: Option<&prop::GlueEnd>,
    ) -> Result<Option<Glued>> {
        let end = match parse_glue(s).map_err(|e| errorf!(wrap e; "glue {e}"))? {
            Glue::None => return Ok(None),
            Glue::End(end) => end,
        };
        // A negative site is a schema fault checkFields records: kept where
        // the connector holds it.
        let number = match end.site {
            At::Side(_) => None,
            At::Site(n) => match strconv::atoi(n) {
                Ok(n) => Some(n),
                Err(_) => bail!("glue {}: site {} is not a site's number", q(s), q(n)),
            },
        };
        if let Some(raw) = end.obj.strip_prefix('#') {
            // A glue id as the views show it when it names no single object
            // (dangling or shared): written as is.
            let (Some(site), false) = (number, raw.is_empty()) else {
                bail!("glue {}: want an id and a site's number", q(s));
            };
            return Ok(Some(Glued {
                end: prop::GlueEnd {
                    raw_id: raw.into(),
                    site,
                    ..Default::default()
                },
                site: Err(errorf!("{} names no single object", end.obj)),
            }));
        }
        let part = self.slide_part(slide)?;
        let on = end.slide.unwrap_or(slide);
        let r = self.resolve_at(field, on, end.obj)?;
        if opc::part_key(&r.part()) != opc::part_key(&part) {
            let msg = other_slide(&written(on, end.obj), &edit::slide_name(&r.part()));
            return Err(cli::Error::new(cli::CODE_INVALID_OPERATION, field, msg).into());
        }
        let raw_id = self.ws.glue_id(&r)?;
        let short = r.short();
        let sites = self.sites(&r);
        let found = match end.site {
            At::Side(side) => nearest(&sites, side),
            At::Site(_) => usize::try_from(number.unwrap_or(-1))
                .ok()
                .and_then(|n| sites.list.get(n).copied())
                .ok_or(()),
        };
        let lacks = |what: String| {
            let e = cli::Error::new(cli::CODE_NOT_FOUND, field, format!("{short} has no {what}"));
            gostd::Error::from(e.with_hint(sites.shown()))
        };
        let (site, found) = match (found, end.site) {
            (Ok(found), _) => (found.index, Ok(found)),
            (Err(()), At::Side(side)) => {
                return Err(lacks(format!("connection site on its {side}")));
            }
            (Err(()), At::Site(n)) => {
                let site = number.unwrap_or_default();
                let holds = held.is_some_and(|h| h.raw_id == raw_id && h.site == site);
                // Without a list of sites, whether there is one is unknown.
                if !holds && sites.why.is_empty() {
                    return Err(lacks(format!("connection site {n}")));
                }
                (site, Err(errorf!("{short}: {}", sites.shown())))
            }
        };
        Ok(Some(Glued {
            end: prop::GlueEnd {
                raw_id,
                site,
                short,
            },
            site: found,
        }))
    }

    /// sites returns the connection sites of the object r.
    fn sites(&self, r: &Ref) -> Sites {
        let read = self.ws.peek(r);
        match read.and_then(|h| prop::sites(&h)) {
            Ok((list, box_)) => Sites {
                list,
                box_,
                why: String::new(),
            },
            Err(err) => Sites {
                why: err.to_string(),
                ..Default::default()
            },
        }
    }
}

/// Sites are the connection sites of an object, or why they are not known.
#[derive(Default)]
struct Sites {
    list: Vec<Site>,
    box_: geom::GeomBox,
    why: String,
}

impl Sites {
    /// shown says which sites the object has, each with its number and the
    /// side it is on: "it has 0 top, 1 left, 4".
    fn shown(&self) -> String {
        if !self.why.is_empty() {
            return format!("its sites are not known: {}", self.why);
        }
        if self.list.is_empty() {
            return "it has no connection sites".into();
        }
        let shown = self.list.iter().take(SITE_LIST_MAX);
        let list: Vec<String> = shown
            .map(|s| match geom::side(&self.box_, s.pt) {
                Some((side, _)) => format!("{} {side}", s.index),
                None => s.index.to_string(),
            })
            .collect();
        let mut text = format!("it has {}", list.join(", "));
        if self.list.len() > list.len() {
            text += &format!(" and {} more", self.list.len() - list.len());
        }
        text
    }
}

/// nearest returns the site nearest the middle of the side, the lower
/// number of two as near.
fn nearest(sites: &Sites, side: &str) -> std::result::Result<Site, ()> {
    let mut best: Option<(f64, Site)> = None;
    for s in &sites.list {
        if let Some((on, off)) = geom::side(&sites.box_, s.pt)
            && on == side
            && best.is_none_or(|(b, _)| off < b - NEARER)
        {
            best = Some((off, *s));
        }
    }
    best.map(|(_, s)| s).ok_or(())
}
