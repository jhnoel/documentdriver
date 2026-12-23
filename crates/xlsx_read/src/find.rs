use crate::*;
use gostd::Result;
use plan::refused;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use xlsx_model::Entry;
use xlsx_sheet::{RawCell, Row, ScanOptions};

/// FindRequest is find's arguments and flags.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FindRequest {
    /// Query is the text searched for; "" matches every cell that has
    /// text in the view (as docx's find matches every paragraph).
    pub query: String,
    /// IgnoreCase is --ignore-case: both sides through casefold.Simple.
    pub ignore_case: bool,
    /// Sheet is --sheet ("" for every worksheet in tab order, hidden ones
    /// included).
    pub sheet: String,
    /// View is model.ViewValues (default) or model.ViewFormulas.
    pub view: xlsx_model::View,
    /// Limit is the most matches; 0 is no limit. internal/xlsx/cli passes
    /// DefaultLimit when --limit is absent.
    pub limit: i64,
}

/// Find is `xlsx find <file> <query>`.
///
/// Values view: a cell matches when model.Value.MatchText of its value
/// (after converter.value: dates, booleans and numbers as read prints
/// them) contains the query. Shared strings are searched first (survey
/// R12): on the first t="s" cell of the search, one SST.Each pass
/// records the matching item indexes in a bitset (1 bit per item); a
/// t="s" cell then matches by its index's bit, and only matching items
/// are decoded again (SST.Text) for the match's value. A search that
/// meets no t="s" cell never reads the sst.
///
/// Formulas view: a cell matches when its display formula ("=" +
/// Display, a shared child written out: converter.formulaText) contains
/// the query; cells without a formula never match, and spill members
/// (which have none) never match. The sst is never read.
///
/// Matches are in tab order, then row-major order. Each worksheet is
/// scanned with sheet.Scan (the whole sheet as the band) and forgotten
/// after. Without --sheet, a sheet that cannot be read is skipped with a
/// NotePart note at its address; non-worksheets are skipped silently
/// (the summary notes them). With --sheet, the errors are Cells'
/// (not_found, unreadable_target; a non-worksheet: no matches and a
/// NoteSheetKind note).
///
/// Limit: when a match beyond the first Limit is found the search stops
/// (at any cell, not a row boundary: a match is one cell) without it;
/// Truncated.After is the last match returned and a NoteTruncated note
/// says so. Exactly Limit matches is not a cut.
///
/// Errors: openBook's; --sheet's; nothing else.
pub fn find(
    input: &(impl opc::Input + ?Sized),
    req: &FindRequest,
    opt: &Options,
) -> Result<FindResult> {
    let b = open_book(&input.shared(), opt)?;
    let res = search(&b, req, opt, false);
    b.close();
    res
}

/// search is Find of the open book. With decode_all it reads the value of
/// every cell, which changes nothing but the time it takes.
fn search(b: &Rc<Book>, req: &FindRequest, opt: &Options, decode_all: bool) -> Result<FindResult> {
    let folded = if req.ignore_case {
        casefold::simple(&req.query)
    } else {
        req.query.clone()
    };
    let f = Rc::new(Finder {
        book: b.clone(),
        req: req.clone(),
        matches: RefCell::default(),
        truncated: RefCell::default(),
        in_number: folded
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'.' | b'e' | b'+' | b'-')),
        folded,
        decode_all,
        bs: OnceCell::new(),
        headers: RefCell::default(),
        cut: Cell::new(false),
        bytes: Cell::new(0),
        max_bytes: opt.max_output(),
    });
    if !req.sheet.is_empty() {
        let t = b.resolve("", &req.sheet);
        b.err().map_err(over_limit)?;
        if let Some(sh) = t?.sheet {
            f.scan_sheet(sh)?;
        }
    } else {
        for sh in &b.sheets {
            f.scan_sheet(sh)?;
            if f.cut.get() {
                break;
            }
        }
    }
    let notes = b.notes.list();
    b.err().map_err(over_limit)?;
    Ok(FindResult {
        base: b.base.clone(),
        matches: f.matches.take(),
        truncated: f.truncated.take(),
        notes,
    })
}

/// finder is one Find's state: the book, the request, the result being
/// filled, and the shared strings' match bitset. The bitset is built once
/// per Find, on the first t="s" cell of any sheet, and lives across
/// sheets (the sst's item indexes are the same for every sheet).
pub(crate) struct Finder {
    pub(crate) book: Rc<Book>,
    pub(crate) req: FindRequest,
    /// matches and truncated are the result's.
    pub(crate) matches: RefCell<Vec<Match>>,
    pub(crate) truncated: RefCell<Option<FindCut>>,
    /// folded is the query, through casefold.Simple when IgnoreCase.
    pub(crate) folded: String,
    /// in_number says a number's text can hold folded.
    pub(crate) in_number: bool,
    /// decode_all turns passes off.
    pub(crate) decode_all: bool,
    /// bs is the set of matching shared-string indexes, once built (an
    /// unreadable sst leaves it empty).
    pub(crate) bs: OnceCell<Bitset>,
    /// headers are the header rows of the tables of the sheet being
    /// searched, once a text cell of it matched.
    pub(crate) headers: RefCell<Option<Vec<[i64; 4]>>>,
    /// cut says the limit stopped the search: no further sheet is scanned.
    pub(crate) cut: Cell<bool>,
    /// bytes is the size of the matches so far; max_bytes the output
    /// budget (Options.maxOutput).
    pub(crate) bytes: Cell<i64>,
    pub(crate) max_bytes: i64,
}

impl Finder {
    /// scanSheet searches one worksheet. With --sheet an unreadable sheet is
    /// the command's error; without, it is skipped with a NotePart note. A
    /// non-worksheet is skipped silently without --sheet, and with --sheet is
    /// an empty result with a NoteSheetKind note.
    pub(crate) fn scan_sheet(self: &Rc<Self>, sh: &SheetInfo) -> Result<()> {
        let one = !self.req.sheet.is_empty();
        let id = xlsx_model::sheet_id(&sh.name);
        if sh.kind != SheetKind::Worksheet {
            if one {
                let reason = format!("a {} has no cells to read", sheet_kind_word(sh.kind));
                self.book
                    .notes
                    .add(xlsx_model::NOTE_SHEET_KIND, &id, &reason);
            } else if sh.kind == SheetKind::MissingSheet {
                self.book
                    .notes
                    .add(xlsx_model::NOTE_PART, &id, "the sheet cannot be read");
            }
            return Ok(());
        }
        let text = self.book.sheet_text(sh);
        self.book.err().map_err(over_limit)?;
        let scanned = match text {
            Err(err) => Err(err),
            Ok(text) => {
                let (f, conv) = (self.clone(), new_converter(&self.book, &sh.name));
                let opt = ScanOptions {
                    from: 1,
                    to: xlsx_formula::MAX_ROWS,
                    row: Some(Rc::new(move |sr: &Row| f.row(&conv, sr))),
                    ..ScanOptions::default()
                };
                let scanned = text.text().and_then(|text| xlsx_sheet::scan(text, &opt));
                self.book.err().map_err(over_limit)?;
                scanned.map(drop)
            }
        };
        self.book.forget(sh);
        self.headers.take();
        if let Err(err) = scanned {
            if one {
                return Err(unreadable("--sheet", &sh.name, Some(&err)));
            }
            self.book
                .notes
                .add(xlsx_model::NOTE_PART, &id, "the sheet cannot be read");
        }
        Ok(())
    }

    /// row is sheet.Scan's callback: convert and test each cell of the row in
    /// column order, adding the matches. It returns sheet.ErrStopRows when the
    /// limit cuts.
    pub(crate) fn row(&self, conv: &Converter, sr: &Row) -> Result<()> {
        conv.ix.replace(sr.index.clone());
        for rc in &sr.cells {
            let mut val = String::new();
            let text = if self.req.view == xlsx_model::VIEW_FORMULAS {
                let formula = conv.formula_text(rc);
                if formula.is_empty() || !self.match_(&formula) {
                    continue;
                }
                let entry = Entry {
                    formula,
                    ..Entry::default()
                };
                entry.append_json(&mut val, xlsx_model::VIEW_FORMULAS);
                entry.formula
            } else if !self.decode_all && self.passes(conv, rc) {
                continue;
            } else {
                match self.cell_value(conv, rc) {
                    Some(v) if self.match_(&v.match_text()) => {
                        v.append_json(&mut val);
                        v.match_text().into_owned()
                    }
                    _ => continue,
                }
            };
            let found = Match {
                at: xlsx_model::cell(&conv.sheet, rc.row, rc.col),
                text,
                value: RawJSON(val.into_bytes()),
                not_replaceable: self.not_replaceable(conv, rc),
            };
            if self.add(found) {
                return Err(xlsx_sheet::err_stop_rows());
            }
        }
        Ok(())
    }

    /// not_replaceable is why text.replace would not change the text of a
    /// cell, in the order it finds out (xlsx_ops, run_text_replace.rs); ""
    /// when it would.
    fn not_replaceable(&self, conv: &Converter, rc: &RawCell) -> &'static str {
        if rc.f.present || rc.in_ > 0 {
            return refused::FORMULA;
        }
        let shared = match &*rc.t {
            "s" if rc.has_v => true,
            "inlineStr" if rc.has_is => false,
            _ => return refused::NOT_TEXT,
        };
        let mut headers = self.headers.borrow_mut();
        let headers = headers.get_or_insert_with(|| self.header_rows(&conv.sheet));
        let in_header = |[r1, c1, r2, c2]: &[i64; 4]| {
            (*r1..=*r2).contains(&rc.row) && (*c1..=*c2).contains(&rc.col)
        };
        if headers.iter().any(in_header) {
            return refused::TABLE_HEADER;
        }
        let rich = if shared {
            let index = xlsx_sml::parse_index(&rc.v);
            let sst = self.book.sst();
            sst.zip(index)
                .is_some_and(|(sst, i)| sst.rich(i).unwrap_or(false))
        } else {
            rc.rich
        };
        if rich { refused::RICH_TEXT } else { "" }
    }

    /// header_rows are the header rows of the tables of sheet name, each as
    /// its first row and column and its last ones.
    fn header_rows(&self, name: &str) -> Vec<[i64; 4]> {
        let sheet = self.book.sheets.iter().find(|s| s.name == name);
        self.book
            .tables(sheet)
            .iter()
            .filter(|t| t.header_rows > 0)
            .map(|t| {
                let (r1, c1, r2, c2) = t.ref_.bounds();
                [r1, c1, r2.min(r1 + t.header_rows - 1), c2]
            })
            .collect()
    }

    /// passes reports whether a cell's stored text alone tells that its value
    /// does not match and that reading it notes nothing: most cells, whose
    /// value is then never made.
    fn passes(&self, conv: &Converter, rc: &RawCell) -> bool {
        let short = |s: &str| s.len() as i64 <= xlsx_model::MAX_TEXT;
        match &*rc.t {
            "" | "n" if rc.has_v => {
                let known = if self.in_number {
                    xlsx_model::is_shown_number(&rc.v)
                } else {
                    xlsx_model::is_plain_number(&rc.v)
                };
                known && !contains(&rc.v, &self.folded) && conv.shows_number(rc)
            }
            "str" if rc.has_v => short(&rc.v) && !self.match_(&xlsx_sml::unescape_x(&rc.v)),
            "inlineStr" if rc.has_is => {
                short(&rc.is) && !self.match_(&xlsx_sml::unescape_x(&rc.is))
            }
            _ => false,
        }
    }

    /// cellValue is a cell's value in the values view. A t="s" cell is decided
    /// by the bitset first: converter.value (which decodes the item) runs only
    /// for a set bit, so a non-matching item is never decoded. A search that
    /// meets no t="s" cell never reads the sst (survey R12).
    pub(crate) fn cell_value(&self, conv: &Converter, rc: &RawCell) -> Option<xlsx_model::Value> {
        if rc.t == "s" {
            let bs = self.bs.get_or_init(|| self.build());
            if !rc.has_v || !bs.has(xlsx_sml::parse_index(&rc.v)?) {
                return None;
            }
        }
        conv.value(rc)
    }

    /// build indexes the shared strings' matching items in one SST.Each pass,
    /// once per Find (casefold.Simple on both sides when IgnoreCase).
    pub(crate) fn build(&self) -> Bitset {
        let Some(sst) = self.book.sst() else {
            return Bitset::default();
        };
        let mut bs = new_bitset(sst.len());
        let each = sst.each(&mut |i, text| {
            if self.match_(text) {
                bs.set(i);
            }
            Ok(())
        });
        match each {
            Ok(()) => bs,
            // Each reports only the callback's error, and the callback always
            // returns nil. OpenSST scanned the same text, so the tokenizer
            // cannot fail here; leave the bitset empty (no item matches).
            Err(_) => Bitset::default(),
        }
    }

    /// match reports whether text contains the query, folding text first when
    /// the search ignores case.
    pub(crate) fn match_(&self, text: &str) -> bool {
        if self.req.ignore_case {
            contains(&casefold::simple(text), &self.folded)
        } else {
            contains(text, &self.folded)
        }
    }

    /// add records a match, and reports whether the limit cuts the search (the caller stops the scan).
    pub(crate) fn add(&self, found: Match) -> bool {
        let size = (found.at.len() + found.text.len() + found.value.0.len() + 40) as i64;
        let n = self.matches.borrow().len();
        let by_limit = self.req.limit > 0 && n as i64 >= self.req.limit;
        let by_size = self.bytes.get() + size > self.max_bytes;
        if (by_limit || by_size) && n > 0 {
            let after = self
                .matches
                .borrow()
                .last()
                .map(|m| m.at.clone())
                .unwrap_or_default();
            let why = if by_limit {
                "at --limit".into()
            } else {
                format!("at the {} MiB output limit", self.max_bytes >> 20)
            };
            self.book.notes.add(
                xlsx_model::NOTE_TRUNCATED,
                &after,
                &format!("search stopped after {n} matches {why}"),
            );
            self.truncated.replace(Some(FindCut { after }));
            self.cut.set(true);
            return true;
        }
        // A first match larger than the budget is still returned: one cell
        // is bounded by model.MaxText and MaxFormula.
        self.bytes.set(self.bytes.get() + size);
        self.matches.borrow_mut().push(found);
        false
    }
}

/// contains is text.contains(part), which prepares a search each time, for
/// the many short texts of cells.
fn contains(text: &str, part: &str) -> bool {
    let (t, p) = (text.as_bytes(), part.as_bytes());
    let Some((&first, rest)) = p.split_first() else {
        return true;
    };
    if t.len() > 64 {
        return text.contains(part);
    }
    let Some(last) = t.len().checked_sub(p.len()) else {
        return false;
    };
    (0..=last).any(|i| t[i] == first && t[i + 1..].starts_with(rest))
}

/// bitset is the set of matching shared-string indexes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Bitset(pub Vec<u64>);

/// newBitset returns a bitset sized for n indexes, all clear.
pub(crate) fn new_bitset(n: i64) -> Bitset {
    Bitset(vec![0; (n as usize).div_ceil(64)])
}

impl Bitset {
    /// set marks index i in the bitset.
    pub(crate) fn set(&mut self, i: i64) {
        self.0[i as usize / 64] |= 1 << (i % 64);
    }

    /// has reports whether index i is marked in the bitset.
    pub(crate) fn has(&self, i: i64) -> bool {
        i >= 0
            && self
                .0
                .get(i as usize / 64)
                .is_some_and(|w| w & (1 << (i % 64)) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures_test::*;
    use xlsx_model::{VIEW_FORMULAS, VIEW_VALUES};

    /// find_book has two sheets of values and formulas, and one hidden.
    fn find_book() -> Vec<u8> {
        let mut f = values_book();
        f.sheets.push(FxSheet {
            name: "Calc",
            rows: FORMULA_ROWS.into(),
            ..FxSheet::default()
        });
        let hidden = r#"<row r="1"><c r="A1" t="inlineStr"><is><t>ΣΑΣ Item</t></is></c><c r="B1" t="s"><v>0</v></c></row>"#;
        f.sheets.push(FxSheet {
            name: "Hidden",
            state: "hidden",
            rows: hidden.into(),
            ..FxSheet::default()
        });
        f.zip()
    }

    /// req is a request for query in the values view, at the default limit.
    fn req(query: &str) -> FindRequest {
        FindRequest {
            query: query.into(),
            view: VIEW_VALUES,
            limit: DEFAULT_LIMIT,
            ..FindRequest::default()
        }
    }

    /// matches are the matches as "cell=value" strings.
    fn matches(res: &FindResult) -> Vec<String> {
        res.matches
            .iter()
            .map(|m| format!("{}={}", m.at, String::from_utf8_lossy(&m.value.0)))
            .collect()
    }

    /// notes is the number of the result's notes of kind.
    fn notes(res: &FindResult, kind: &str) -> usize {
        res.notes.iter().filter(|n| n.kind == kind).count()
    }

    #[test]
    fn contains_as_str() {
        let long = "ab".repeat(40) + "c";
        for text in ["", "a", "aab", "abcabd", "ΣΑΣ", &long] {
            for part in ["", "a", "b", "ab", "abd", "aabb", "Σ", "ΑΣ", "bc", "abab"] {
                assert_eq!(
                    contains(text, part),
                    text.contains(part),
                    "{text:?} {part:?}"
                );
            }
        }
    }

    /// both searches input for query with passes and without, demands the
    /// same result, and returns the number of matches.
    fn both(input: &Rc<Vec<u8>>, query: &str, ignore_case: bool, limit: i64) -> usize {
        let req = FindRequest {
            ignore_case,
            limit,
            ..req(query)
        };
        let [fast, slow] = [false, true].map(|decode_all| {
            let b = open_book(input, &Options::default()).unwrap();
            let res = search(&b, &req, &Options::default(), decode_all).unwrap();
            b.close();
            (matches(&res), res.notes, res.truncated)
        });
        assert_eq!(
            fast, slow,
            "query {query:?}, ignore case {ignore_case}, limit {limit}"
        );
        fast.0.len()
    }

    /// decoding_book has rows on one sheet, and the styles and shared strings
    /// of values_book.
    fn decoding_book(rows: String) -> Rc<Vec<u8>> {
        let book = values_book();
        Rc::new(
            Fx {
                sheets: vec![FxSheet {
                    name: "S",
                    rows,
                    ..FxSheet::default()
                }],
                ..book
            }
            .zip(),
        )
    }

    /// Skipping the cells whose stored text tells that they do not match
    /// finds and notes what reading every value does: each listed cell in
    /// every style, for each listed query.
    #[test]
    fn passes_changes_nothing() {
        let cells = include_str!("../testdata/find/cells.txt");
        let styles = ["", "0", "1", "2", "3", "4", "5", "6", "7", "99", "x"];
        let mut rows = String::new();
        for line in cells.lines() {
            let (attrs, content) = line.split_once('|').unwrap();
            rows += "<row>";
            for s in styles {
                let s = if s.is_empty() {
                    String::new()
                } else {
                    format!(r#" s="{s}""#)
                };
                rows += &format!("<c{s}{attrs}>{content}</c>");
            }
            rows += "</row>";
        }
        let input = decoding_book(rows);
        let (mut found, mut none) = (0, 0);
        for query in include_str!("../testdata/find/queries.txt").lines() {
            for ignore_case in [false, true] {
                let n = both(&input, query, ignore_case, 0);
                (found, none) = (found + n, none + usize::from(n == 0));
            }
            if query.len() == 1 {
                both(&input, query, false, 3);
            }
        }
        assert!(
            found > 10_000 && none > 5,
            "{found} matches, {none} queries without"
        );
    }

    /// The same for made-up numbers, searched for pieces of them.
    #[test]
    fn passes_changes_nothing_in_numbers() {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut below = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) % n
        };
        let (mut rows, mut texts) = (String::new(), Vec::new());
        for _ in 0..200 {
            rows += "<row>";
            for _ in 0..10 {
                let sign = ["", "", "", "-", "+"][below(5) as usize];
                let digits = 1 + below(18);
                let mut text: String = (0..digits)
                    .map(|_| char::from(b"0012345678999"[below(13) as usize]))
                    .collect();
                if below(3) > 0 {
                    text.insert(below(digits + 1) as usize, '.');
                }
                let exp = ["", "", "", "", "E", "e-", "E+0"][below(7) as usize];
                if !exp.is_empty() {
                    text += &format!("{exp}{}", below(25));
                }
                let text = format!("{sign}{text}");
                rows += &format!(r#"<c s="{}"><v>{text}</v></c>"#, below(8));
                texts.push(text);
            }
            rows += "</row>";
        }
        let input = decoding_book(rows);
        let mut found = 0;
        for _ in 0..200 {
            let text = &texts[below(texts.len() as u64) as usize];
            let from = below(text.len() as u64) as usize;
            let to = from + 1 + below((text.len() - from) as u64) as usize;
            found += both(&input, &text[from..to], below(2) == 0, 0);
        }
        assert!(found > 5_000, "{found}");
    }

    #[test]
    fn queries() {
        let input = find_book();
        let fold = |query: &str| FindRequest {
            ignore_case: true,
            ..req(query)
        };
        let formulas = |query: &str| FindRequest {
            view: VIEW_FORMULAS,
            ..req(query)
        };
        let items: &[&str] = &[
            r#"Values!A1="Item""#,
            r#"Hidden!A1="ΣΑΣ Item""#,
            r#"Hidden!B1="Item""#,
        ];
        let cases: Vec<(&str, FindRequest, &[&str])> = vec![
            ("shared string", req("Item"), items),
            (
                "rich text and inline",
                req("alue"),
                &[r#"Values!B1="Value ""#],
            ),
            ("case", req("item"), &[]),
            ("ignore case", fold("iTEM"), items),
            ("simple folding", fold("σας"), &items[1..2]),
            ("number text", req("120"), &["Values!A2=1200"]),
            ("exponent", req("1e-7"), &["Values!C2=1e-7"]),
            (
                "date text",
                req("2024-03-01T13"),
                &[
                    r#"Values!B4={"date":"2024-03-01T13:30:00"}"#,
                    r#"Values!B5={"date":"2024-03-01T13:30:00"}"#,
                ],
            ),
            (
                "time",
                req("13:30"),
                &[
                    r#"Values!B4={"date":"2024-03-01T13:30:00"}"#,
                    r#"Values!C4={"time":"13:30:00"}"#,
                    r#"Values!B5={"date":"2024-03-01T13:30:00"}"#,
                    r#"Values!C5={"time":"13:30:00"}"#,
                ],
            ),
            ("bool", req("true"), &["Values!A3=true", "Calc!B4=true"]),
            (
                "error",
                req("#DIV"),
                &[
                    r##"Values!D3={"error":"#DIV/0!"}"##,
                    r##"Calc!D1={"error":"#DIV/0!"}"##,
                ],
            ),
            (
                "text form",
                req("=not"),
                &[r#"Values!C1={"text":"=not formula"}"#],
            ),
            (
                "one sheet",
                FindRequest {
                    sheet: "sheet:hidden".into(),
                    ..req("Item")
                },
                &items[1..],
            ),
            (
                "limit",
                FindRequest {
                    limit: 2,
                    ..req("Item")
                },
                &items[..2],
            ),
            ("formulas", formulas("B3"), &[r#"Calc!A3="=B3*2""#]),
            (
                "formula display form",
                formulas("E5#"),
                &[r##"Calc!D2="=SUM(E5#)""##],
            ),
            (
                "formula equals sign",
                formulas("=@"),
                &[r#"Calc!C2="=@A1:A3""#],
            ),
            ("stored prefix not matched", formulas("_xlfn"), &[]),
            (
                "formula ignore case",
                FindRequest {
                    ignore_case: true,
                    ..formulas("xlookup")
                },
                &[r#"Calc!B1="=XLOOKUP(1,A:A,B:B)""#],
            ),
        ];
        for (name, request, want) in cases {
            let res = find(&input, &request, &Options::default()).unwrap();
            assert_eq!(matches(&res), want, "{name}");
            let after = (name == "limit").then_some("Hidden!A1");
            assert_eq!(
                res.truncated.as_ref().map(|c| c.after.as_str()),
                after,
                "{name}"
            );
        }
    }

    /// The empty query matches every cell with a value; exactly the limit's
    /// matches is not a cut, one more is.
    #[test]
    fn empty_query_and_exact_limit() {
        let input = big_book(3, 2).zip();
        for (limit, want, after) in [
            (DEFAULT_LIMIT, 6, None),
            (6, 6, None),
            (5, 5, Some("Big!A3")),
        ] {
            let res = find(
                &input,
                &FindRequest { limit, ..req("") },
                &Options::default(),
            )
            .unwrap();
            assert_eq!(res.matches.len(), want, "limit {limit}");
            assert_eq!(
                res.truncated.as_ref().map(|c| c.after.as_str()),
                after,
                "limit {limit}"
            );
        }
    }

    /// A search that meets no t="s" cell never reads the shared strings
    /// (survey R12): a broken sst gives no note.
    #[test]
    fn skips_sst() {
        let input = Fx {
            sst_raw: "<sst",
            ..big_book(3, 2)
        }
        .zip();
        for view in [VIEW_VALUES, VIEW_FORMULAS] {
            let res = find(
                &input,
                &FindRequest { view, ..req("1") },
                &Options::default(),
            )
            .unwrap();
            assert!(res.notes.is_empty(), "{:?}", res.notes);
        }
    }

    /// Unreadable and non-worksheet sheets without --sheet are skipped (a
    /// note for the unreadable one); with --sheet they are the cell read's
    /// errors.
    #[test]
    fn sheets() {
        let input = address_book().zip();
        let on = |sheet: &str| {
            find(
                &input,
                &FindRequest {
                    sheet: sheet.into(),
                    ..req("x")
                },
                &Options::default(),
            )
        };
        let res = find(&input, &req("Total"), &Options::default()).unwrap();
        assert_eq!(matches(&res), [r#"Budget!A4="Total""#]);
        assert_eq!(
            notes(&res, xlsx_model::NOTE_PART),
            2,
            "Gone and Broken: {:?}",
            res.notes
        );
        for (sheet, code) in [
            ("sheet:Gone", cli::CODE_UNREADABLE_TARGET),
            ("sheet:Broken", cli::CODE_UNREADABLE_TARGET),
            ("sheet:Nope", cli::CODE_NOT_FOUND),
            ("Budget", cli::CODE_INVALID_OPERATION),
        ] {
            let err = on(sheet).err().unwrap();
            let got = err.with_as::<cli::Error, _>(|e| (e.code.to_string(), e.path.to_string()));
            assert_eq!(
                got,
                Some((code.to_string(), "--sheet".to_string())),
                "{sheet}: {err}"
            );
        }
        let res = on("sheet:Chart1").unwrap();
        assert!(
            res.matches.is_empty() && notes(&res, xlsx_model::NOTE_SHEET_KIND) == 1,
            "{:?}",
            res.notes
        );
    }

    #[test]
    fn bitset() {
        let mut bs = new_bitset(65);
        bs.set(0);
        bs.set(64);
        assert_eq!(
            [-1, 0, 1, 63, 64, 65, 127, 128, i64::MAX].map(|i| bs.has(i)),
            [false, true, false, false, true, false, false, false, false]
        );
        assert!(!Bitset::default().has(0));
    }
}
