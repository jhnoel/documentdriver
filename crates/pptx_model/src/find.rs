use crate::*;
use ooxml_tree::Node;
use pptx_derive::{PML, child};
use std::collections::HashSet;

/// DefaultLimit is find's default --limit.
pub const DEFAULT_LIMIT: i64 = 10000;

/// RefusedNotes is the NotReplaceable of a match in speaker notes, which
/// slide.set_speaker_notes writes whole.
pub const REFUSED_NOTES: &str = "speaker_notes";

/// FindRequest is a find command.
#[derive(Clone, Debug, Default)]
pub struct FindRequest {
    pub query: String,
    /// casefold.Simple on both sides
    pub ignore_case: bool,
    /// 0: no limit
    pub limit: i64,
}

/// FindResult is find's output.
#[derive(Clone, Debug, Default, godrive::ToJson)]
pub struct FindResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "matches")]
    pub matches: Vec<Match>,
    #[tag(json = "truncated,omitempty")]
    pub truncated: Option<FindCut>,
    #[tag(json = "notes")]
    pub notes: Vec<FindNote>,
}

/// Match is one text that contains the query: the address of its shape or
/// table cell, or its slide for speaker notes, the whole text, and why
/// text.replace refuses the query there ("" when it takes it).
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct Match {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "text")]
    pub text: String,
    #[tag(json = "not_replaceable,omitempty")]
    pub not_replaceable: String,
}

/// FindCut names the last match returned when the limit cut the search.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct FindCut {
    #[tag(json = "after")]
    pub after: String,
}

/// FindNote says what could not be searched, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct FindNote {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "reason")]
    pub reason: String,
}

/// finder is one search: its query folded once when the search ignores
/// case, the limit, the result being filled, and cut, set when the limit
/// stopped the search.
struct Finder<'a> {
    d: &'a Deck,
    limit: i64,
    query: String,
    fold: Option<fn(&str) -> String>,
    res: FindResult,
    cut: bool,
}

impl Deck {
    /// Find searches the text of every slide in presentation order: its
    /// shapes and table cells in paint order, then its speaker notes. A slide
    /// that cannot be read is left out with a note, as Readable leaves it
    /// out.
    pub fn find(&self, base: &str, req: &FindRequest) -> FindResult {
        let mut f = Finder::new(self, base, req);
        f.omitted(&self.unlisted);
        let mut seen = HashSet::new();
        for part in &self.slides {
            if f.cut {
                break;
            }
            if !seen.insert(part) {
                continue;
            }
            match self.read_slide(part) {
                Ok(s) => f.slide(&s),
                Err(err) => f.note(&short_name(part), cli::explain(&err)),
            }
        }
        f.res
    }

    /// FindIn searches the one slide s, as Find searches each.
    pub fn find_in(&self, s: &Slide, base: &str, req: &FindRequest) -> FindResult {
        let mut f = Finder::new(self, base, req);
        f.slide(s);
        f.res
    }
}

impl<'a> Finder<'a> {
    /// newFinder starts a search of d.
    fn new(d: &'a Deck, base: &str, req: &FindRequest) -> Self {
        let fold: Option<fn(&str) -> String> = req.ignore_case.then_some(casefold::simple);
        let mut f = Finder {
            d,
            limit: req.limit,
            query: fold.map_or_else(|| req.query.clone(), |fold| fold(&req.query)),
            fold,
            res: FindResult {
                base: base.into(),
                ..Default::default()
            },
            cut: false,
        };
        f.omitted(&d.package);
        f
    }

    /// slide searches the texts of slide s and then its speaker notes.
    fn slide(&mut self, s: &Slide) {
        for x in s.omitted.borrow().iter() {
            self.note(&s.name, format!("{}: {}", x.prop, x.reason));
        }
        for o in s.objects.borrow().iter() {
            self.object(&format!("{}/{}", s.name, o.id), o);
            if self.cut {
                return;
            }
        }
        match self.d.notes_body(&s.part) {
            Err(err) => self.note(&s.name, format!("notes: {}", cli::explain(&err))),
            Ok((n, _)) if !n.part.is_empty() && !n.shown => {
                self.note(&s.name, format!("notes: {}", n.reason));
            }
            Ok((_, Some((body, _)))) => self.body(&s.name, body, REFUSED_NOTES),
            Ok(_) => {}
        }
    }

    /// object searches the text of the shape or the cells of the table at.
    /// Other objects hold no text a plan can write.
    fn object(&mut self, at: &str, o: &Object) {
        if o.kind == SHAPE {
            if let Some(body) = child(o.node, PML, "txBody") {
                self.body(at, body, "");
            }
        } else if o.type_ == "table" {
            let Some(tbl) = o.node.and_then(pptx_derive::table_elem).flatten() else {
                return;
            };
            let g = pptx_derive::read_table(tbl);
            if let Some(err) = &g.cells_err {
                self.note(at, format!("cells: {err}"));
                return;
            }
            for (i, row) in g.cells.iter().enumerate() {
                for (k, c) in row.iter().enumerate() {
                    if self.cut {
                        return;
                    }
                    if let Some(body) = c.body
                        && !c.merged()
                    {
                        self.body(&format!("{at}/row:{}/cell:{}", i + 1, k + 1), body, "");
                    }
                }
            }
        }
    }

    /// body records the text body at when it contains the query; refused is
    /// why text.replace refuses every match in it, "" when that depends on
    /// the match. A match past the limit is not recorded: it cuts the
    /// search.
    fn body(&mut self, at: &str, body: Node, refused: &str) {
        let Some((text, why)) = pptx_ops_text::find(body, &self.query, self.fold) else {
            return;
        };
        let n = self.res.matches.len();
        if self.limit > 0 && n as i64 >= self.limit {
            let after = self.res.matches[n - 1].at.clone();
            self.note(
                &after,
                format!("search stopped after {n} matches at --limit"),
            );
            self.res.truncated = Some(FindCut { after });
            self.cut = true;
            return;
        }
        let refused = if refused.is_empty() { why } else { refused };
        self.res.matches.push(Match {
            at: at.into(),
            text,
            not_replaceable: refused.into(),
        });
    }

    /// note records what could not be searched.
    fn note(&mut self, at: &str, reason: String) {
        self.res.notes.push(FindNote {
            at: at.into(),
            reason,
        });
    }

    /// omitted records what the deck left out, as the slide list notes it.
    fn omitted(&mut self, om: &[Omission]) {
        for x in om {
            self.note(&x.prop, x.reason.to_string());
        }
    }
}
