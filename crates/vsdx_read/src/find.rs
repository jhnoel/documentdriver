use crate::*;
use gostd::fmt::q;
use gostd::json::Value;
use gostd::{Error, Result};
use std::cell::Ref;
use std::rc::Rc;
use vsdx_doc::{Document, PageEntry as DocPage};
use vsdx_inherit::Resolver;

/// FindRequest is a find command.
#[derive(Clone, Default)]
pub struct FindRequest {
    pub query: String,
    /// casefold.Simple on both sides
    pub ignore_case: bool,
    pub page: String,
    /// 0: no limit
    pub limit: i64,
    /// Checkpoint, when not nil, is passed to model.VisitPage's
    /// Checkpoint: the memory gate's mark inside the streamed page
    /// walk (chunk RM2). The CLI leaves it nil.
    pub checkpoint: Option<Checkpoint>,
}

/// FindResult is find's output.
#[derive(Clone, Default, godrive::ToJson)]
pub struct FindResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "matches")]
    pub matches: Vec<Match>,
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<cli::Truncated>,
    #[tag(json = "notes")]
    pub notes: Vec<Note>,
}

/// Why text.replace refuses a match whatever it touches: it is in a
/// shape data row, or in the text of a container, list or callout. That of
/// a picture, a guide or another object gives the object's kind.
pub const REFUSED_SHAPE_DATA: &str = "shape_data";
pub const REFUSED_CONTAINER: &str = "container";

/// Match is one match: the shape (its text matched) or the shape data
/// row (its value matched), and that text as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Match {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "text")]
    pub text: String,
    /// Why text.replace refuses the match, "" when it takes it.
    #[tag(json = "not_replaceable,omitempty")]
    pub not_replaceable: String,
}

/// Find searches the shapes' effective text and shape data values of
/// every page in pages.xml order (or one page), one page tree at a time.
/// The empty query matches every shape with text and every row with a
/// value. Chunk R3.
pub fn find(input: &[u8], base: &str, req: &FindRequest) -> Result<FindResult> {
    let (_, d, r) = open_doc(input)?;
    let mut f = Finder {
        folded: if req.ignore_case {
            casefold::simple(&req.query)
        } else {
            req.query.clone()
        },
        req: req.clone(),
        res: FindResult {
            base: base.into(),
            ..FindResult::default()
        },
        cut: false,
    };
    f.res
        .notes
        .extend(d.notes.borrow().iter().cloned().map(Note::from));
    if !req.page.is_empty() {
        let e = find_page(&d, &req.page)?;
        f.scan_page(&d, &r, &e, true)?;
    } else {
        for e in d.pages.borrow().iter() {
            if f.cut {
                break;
            }
            f.scan_page(&d, &r, e, false)?;
        }
    }
    f.res.notes.extend(r.notes().into_iter().map(Note::from));
    Ok(f.res)
}

/// XML returns the exact source bytes of the addressed shape (page or
/// master shape), its nested shapes included, or of the contents of the
/// addressed page or master.
pub fn xml(input: &[u8], address: &str) -> Result<Vec<u8>> {
    let a = vsdx_vsd::parse(address)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "", err.to_string()))?;
    let whole = a.kind == vsdx_vsd::KIND_PAGE || a.kind == vsdx_vsd::KIND_MASTER;
    if a.kind != vsdx_vsd::KIND_SHAPE && !whole {
        return Err(no_object(address));
    }
    let in_master = a.in_master || a.kind == vsdx_vsd::KIND_MASTER;
    let (_, d, r) = open_doc(input)?;
    let o = vsdx_model::Options::default();
    let no_container = || match d.unlisted(in_master) {
        Some(_) => absent(
            &d,
            if in_master {
                vsdx_vsd::KIND_MASTER
            } else {
                vsdx_vsd::KIND_PAGE
            },
            cli::Error::default(),
        ),
        None if whole => {
            let kind = if in_master { "master" } else { "page" };
            cli::err!(cli::CODE_NOT_FOUND, "", "no {kind} {address}: not found").into()
        }
        None => no_object(address),
    };
    let bytes = |contents: Result<ooxml_tree::Document>, what: &str| {
        let contents = contents.map_err(|err| unreadable("", what, &err))?;
        let root = contents.root().ok_or_else(|| no_object(address))?;
        Ok(root.bytes())
    };
    let page = if in_master {
        let m = d.master(a.container).ok_or_else(no_container)?;
        if whole {
            return bytes(d.master_contents(a.container), "the master cannot be read");
        }
        vsdx_model::build_master(Some(&d), &r, Some(&m), &o)
            .map_err(|err| unreadable("", "the master cannot be read", &err))?
    } else {
        let e = page_entry(&d, a.container, a.page_dup).ok_or_else(no_container)?;
        if whole {
            return bytes(d.page_contents(Some(&e)), "the page cannot be read");
        }
        vsdx_model::build_page(Some(&d), &r, Some(&e), &o)
            .map_err(|err| unreadable("", "the page cannot be read", &err))?
    };
    let node = page
        .objects
        .borrow()
        .iter()
        .filter(|o| o.id == address)
        .find_map(|o| o.node.get());
    node.map(|n| n.bytes()).ok_or_else(|| no_object(address))
}

/// noObject reports that address names no object, in pptx's form: the
/// short id and the page or master it sits on ("no object s9999 on
/// page0"), or the plain not-found form when the address has no
/// container to name.
pub(crate) fn no_object(address: &str) -> Error {
    match address.rsplit_once('/') {
        Some((container, id)) if !container.is_empty() => {
            cli::err!(cli::CODE_NOT_FOUND, "", "no object {id} on {container}").into()
        }
        _ => cli::err!(cli::CODE_NOT_FOUND, "", "no object {address}: not found").into(),
    }
}

/// unreadable is the unreadable_target error at path whose message is msg
/// and whose detail is err's text.
pub(crate) fn unreadable(path: &str, msg: &str, err: &Error) -> Error {
    cli::Error {
        detail: vsdx_doc::why(err),
        cause: Some(err.clone()),
        ..cli::Error::new(cli::CODE_UNREADABLE_TARGET, path, msg)
    }
    .into()
}

/// What a reader reads: the bytes of a drawing, or a package opened from
/// them, which is read as if opened again but without a second copy of the
/// parts it already read.
#[derive(Clone, Copy)]
pub enum Input<'a> {
    Bytes(&'a [u8]),
    Package(&'a opc::Package),
}

impl<'a> From<&'a [u8]> for Input<'a> {
    fn from(b: &'a [u8]) -> Input<'a> {
        Input::Bytes(b)
    }
}

impl<'a> From<&'a Vec<u8>> for Input<'a> {
    fn from(b: &'a Vec<u8>) -> Input<'a> {
        Input::Bytes(b)
    }
}

/// open_input returns the package of input, for reading only.
fn open_input(input: Input) -> Result<Rc<opc::Package>> {
    match input {
        Input::Bytes(b) => opc::open_bytes(b, opc::default_limits()),
        // Reading edits no tree, so every read shares one of each part.
        Input::Package(p) => Ok(p.read_again()),
    }
}

/// openDoc opens the package in input, its document structure and the
/// inheritance resolver over it, as Document does.
pub(crate) fn open_doc<'a>(
    input: impl Into<Input<'a>>,
) -> Result<(Rc<opc::Package>, Rc<Document>, Rc<Resolver>)> {
    let pkg = open_input(input.into()).map_err(|err| gostd::errorf!(wrap err; "vsdx: {err}"))?;
    let d = vsdx_doc::open(&pkg)?; // its errors already carry one "vsdx:" prefix
    let r = vsdx_inherit::new(&d);
    Ok((pkg, d, r))
}

/// findPage resolves req.Page to the page entry it names, counting
/// duplicate page IDs as read addresses them (page5, page5~2). A page
/// address that parses to anything else, or names no page, is
/// not_found.
pub(crate) fn find_page<'a>(d: &'a Document, page: &str) -> Result<Ref<'a, DocPage>> {
    let a = vsdx_vsd::parse(page)
        .map_err(|err| cli::Error::new(cli::CODE_NOT_FOUND, "--page", err.to_string()))?;
    if a.kind == vsdx_vsd::KIND_PAGE
        && let Some(e) = page_entry(d, a.container, a.page_dup)
    {
        return Ok(e);
    }
    let err = cli::err!(
        cli::CODE_NOT_FOUND,
        "--page",
        "no page {} in the drawing's page list",
        q(page)
    );
    Err(absent(d, vsdx_vsd::KIND_PAGE, err))
}

/// pageEntry returns the dup-th page of d with stored ID id (1 for the
/// first), and None when there is none: the entry in d itself, as the
/// model tells equal entries apart by their place.
pub(crate) fn page_entry(d: &Document, id: u32, dup: i64) -> Option<Ref<'_, DocPage>> {
    Ref::filter_map(d.pages.borrow(), |pages| {
        page_index(pages, id, dup).map(|i| &pages[i])
    })
    .ok()
}

/// pageIndex returns the place in pages of the dup-th one with stored ID
/// id.
pub(crate) fn page_index(pages: &[DocPage], id: u32, dup: i64) -> Option<usize> {
    let nth = usize::try_from(dup).ok()?.checked_sub(1)?;
    pages
        .iter()
        .enumerate()
        .filter(|(_, e)| e.id == id)
        .nth(nth)
        .map(|(i, _)| i)
}

/// finder is one Find's state: the request, the result being filled, the
/// query folded once when the search ignores case, and cut, which says
/// the limit stopped the search.
pub(crate) struct Finder {
    pub(crate) req: FindRequest,
    pub(crate) res: FindResult,
    pub(crate) folded: String,
    pub(crate) cut: bool,
}

impl Finder {
    /// scanPage streams one page through model.VisitPage and matches its
    /// objects in paint order (a shape before its shape data rows),
    /// dropping each object after it is visited: Find holds no page
    /// tree and no model between pages, only the matches already
    /// recorded. With single set, a page that cannot be read is the
    /// command's error (unreadable_target); otherwise it is skipped
    /// with a note. The page's notes are merged at the place the
    /// --limit cut note (if any) was added, as the BuildPage scan
    /// recorded them before matching.
    pub(crate) fn scan_page(
        &mut self,
        d: &Rc<Document>,
        r: &Rc<Resolver>,
        e: &DocPage,
        single: bool,
    ) -> Result<()> {
        let note_start = self.res.notes.len();
        let o = vsdx_model::Options {
            checkpoint: self.req.checkpoint.clone(),
            ..Default::default()
        };
        let page_notes = match vsdx_model::visit_page(
            Some(d),
            r,
            Some(e),
            &o,
            Some(&mut |o| self.visit(r, o)),
        ) {
            Ok(notes) => notes,
            Err(err) if single => {
                return Err(unreadable("--page", "the page cannot be read", &err));
            }
            Err(err) => {
                let at = vsdx_model::page_sheet(Some(d), r, Some(e))
                    .id
                    .borrow()
                    .clone();
                self.res.notes.push(Note {
                    at,
                    reason: format!("unreadable: {}", vsdx_doc::why(&err)),
                });
                return Ok(());
            }
        };
        // Without a cut nothing was added since, and this appends.
        self.res.notes.splice(
            note_start..note_start,
            page_notes.into_iter().map(Note::from),
        );
        Ok(())
    }

    /// visit matches the text and then the shape data values of o, and
    /// reports whether the search goes on.
    fn visit(&mut self, r: &Resolver, o: &vsdx_model::Object) -> bool {
        if self.cut {
            return false;
        }
        if o.has_text.get() {
            let text = o.text.borrow().clone();
            if self.match_(&text) {
                let refused = self.refused(r, o);
                if self.add(&o.id, &text, refused) {
                    return false;
                }
            }
        }
        let props = o.props.borrow().clone();
        for pr in &props {
            let text = prop_text(pr);
            if !text.is_empty() && self.match_(&text) && self.add(&pr.id, &text, REFUSED_SHAPE_DATA)
            {
                return false;
            }
        }
        true
    }

    /// refused is why text.replace refuses the query in the text of o,
    /// which contains it: the object's kind, or what the first match a
    /// replacement cannot keep touches; "" when it takes them all.
    fn refused(&self, r: &Resolver, o: &vsdx_model::Object) -> &'static str {
        let Some(node) = o.node.get() else { return "" };
        match node.attr("Type").as_deref() {
            Some(vsdx_vsd::SHAPE_TYPE_FOREIGN) if o.kind == vsdx_model::PICTURE => {
                return "picture";
            }
            Some(vsdx_vsd::SHAPE_TYPE_FOREIGN | vsdx_vsd::SHAPE_TYPE_GUIDE) => return "other",
            _ => {}
        }
        let shape = vsdx_inherit::text_shape_of(node);
        if !vsdx_inherit::structure_type(r, Some(&shape)).is_empty() {
            return REFUSED_CONTAINER;
        }
        let Some(text) = r.text(Some(&shape)).0 else {
            return "";
        };
        let fold = self.req.ignore_case.then_some(casefold::simple as _);
        vsdx_text::find(&vsdx_text::parse(text).0, &self.folded, fold)
            .into_iter()
            .find_map(|m| m.err())
            .unwrap_or_default()
    }

    /// match reports whether text contains the query, folding text first
    /// when the search ignores case.
    pub(crate) fn match_(&self, text: &str) -> bool {
        if !self.req.ignore_case {
            return text.contains(&self.folded);
        }
        casefold::simple(text).contains(&self.folded)
    }

    /// add records a match at at with text, and reports whether the limit
    /// cuts the search. A match beyond the first Limit is not recorded:
    /// the cut names the last match returned, and exactly Limit matches is
    /// not a cut.
    pub(crate) fn add(&mut self, at: &str, text: &str, refused: &str) -> bool {
        let n = self.res.matches.len();
        if self.req.limit > 0
            && n as i64 >= self.req.limit
            && let Some(last) = self.res.matches.last()
        {
            let after = last.at.clone();
            self.res.truncated = Some(cli::Truncated::after(&after));
            self.res.notes.push(Note {
                at: after,
                reason: cli::cut_note(n, cli::AT_LIMIT),
            });
            self.cut = true;
            return true;
        }
        self.res.matches.push(Match {
            at: at.into(),
            text: text.into(),
            not_replaceable: refused.into(),
        });
        false
    }
}

/// propText returns a shape data row's value as read prints it, without
/// JSON quoting: a string itself, a number in its shortest decimal
/// form, a boolean true or false, and a date its stored text. A row
/// with no value gives "".
pub(crate) fn prop_text(p: &vsdx_model::Prop) -> String {
    match &p.value {
        Value::String(v) => v.clone(),
        Value::Float(v) => vsdx_vsd::format_inches(*v),
        Value::Bool(v) => v.to_string(),
        Value::Object(v) => v
            .get("date")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page is found by its stored ID and which duplicate it is.
    #[test]
    fn duplicate_pages() {
        let page = |id| DocPage {
            id,
            ..Default::default()
        };
        let d = Document::default();
        d.pages.replace(vec![page(5), page(0), page(5)]);
        let place = |id, dup| {
            page_entry(&d, id, dup).map(|e| {
                d.pages
                    .borrow()
                    .iter()
                    .position(|have| std::ptr::eq(have, &*e))
                    .unwrap()
            })
        };
        assert_eq!(place(5, 1), Some(0));
        assert_eq!(place(5, 2), Some(2));
        assert_eq!(place(5, 3), None);
        assert_eq!(place(5, 0), None);
        assert_eq!(place(7, 1), None);
    }

    /// The message names the short id and its container.
    #[test]
    fn no_object_messages() {
        assert_eq!(
            no_object("page0/s9999").to_string(),
            "not_found: no object s9999 on page0"
        );
        assert_eq!(
            no_object("page0").to_string(),
            "not_found: no object page0: not found"
        );
        assert_eq!(
            no_object("/s1").to_string(),
            "not_found: no object /s1: not found"
        );
    }

    /// Exactly limit matches is not a cut; one more names the last kept.
    #[test]
    fn limit_cuts() {
        let req = FindRequest {
            query: "a".into(),
            limit: 2,
            ..Default::default()
        };
        let mut f = Finder {
            folded: req.query.clone(),
            req,
            res: FindResult::default(),
            cut: false,
        };
        assert!(!f.add("page0/s1", "a", "") && !f.add("page0/s2", "a", "") && !f.cut);
        assert!(f.add("page0/s3", "a", "") && f.cut);
        assert_eq!(f.res.matches.len(), 2);
        assert_eq!(f.res.truncated, Some(cli::Truncated::after("page0/s2")));
        assert_eq!(
            f.res.notes[0].reason,
            "search stopped after 2 matches at --limit"
        );
    }

    /// The reads of one open package share the tree of a part.
    #[test]
    fn reads_of_a_package_share_its_trees() {
        let part = |name: &str, body: &str| opc::ZipMember {
            name: name.into(),
            body: body.into(),
        };
        let zip = opc::build_zip(&[
            part(
                "[Content_Types].xml",
                "<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'>\
                 <Default Extension='xml' ContentType='application/xml'/></Types>",
            ),
            part("a.xml", "<a/>"),
        ]);
        let p = opc::open_bytes(&zip.unwrap(), opc::default_limits()).unwrap();
        let root = || {
            let pkg = open_input(Input::Package(&p)).unwrap();
            pkg.part("a.xml").unwrap().tree().unwrap().root().unwrap()
        };
        assert!(root() == root());
    }

    /// Values are matched as read prints them, without quotes.
    #[test]
    fn prop_texts() {
        let text = |value| {
            prop_text(&vsdx_model::Prop {
                value,
                ..Default::default()
            })
        };
        assert_eq!(text(Value::Float(0.1)), "0.1");
        assert_eq!(text(Value::Float(1500.0)), "1500");
        assert_eq!(text(Value::Bool(false)), "false");
        assert_eq!(
            text(Value::Object(
                [("date".to_string(), Value::from("2024-05-01"))].into()
            )),
            "2024-05-01"
        );
        assert_eq!(text(Value::Null), "");
    }
}
