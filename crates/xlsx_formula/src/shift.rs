use crate::*;
use gostd::fmt::q;
use gostd::{Error, Result, strings};
use std::borrow::Cow;

/// EditKind is the kind of a structural edit of one sheet.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum EditKind {
    #[default]
    InsertRows = 0,
    DeleteRows = 1,
    InsertCols = 2,
    DeleteCols = 3,
}

/// Edit is a structural edit: Count rows or columns inserted before, or
/// deleted from, index At (1-based) of Sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Edit {
    pub sheet: String,
    pub kind: EditKind,
    pub at: i64,
    pub count: i64,
}

impl Edit {
    /// Inverse is the edit that undoes e: an insert's inverse deletes what it
    /// inserted, and a delete's inverse inserts as many again.
    pub fn inverse(&self) -> Edit {
        let kind = match self.kind {
            EditKind::InsertRows => EditKind::DeleteRows,
            EditKind::DeleteRows => EditKind::InsertRows,
            EditKind::InsertCols => EditKind::DeleteCols,
            EditKind::DeleteCols => EditKind::InsertCols,
        };
        Edit {
            kind,
            ..self.clone()
        }
    }

    /// rows reports whether the edit inserts or deletes rows.
    pub(crate) fn rows(&self) -> bool {
        matches!(self.kind, EditKind::InsertRows | EditKind::DeleteRows)
    }

    /// insert reports whether the edit inserts rows or columns.
    pub(crate) fn insert(&self) -> bool {
        matches!(self.kind, EditKind::InsertRows | EditKind::InsertCols)
    }

    /// limit returns MaxRows for a row edit and MaxCols for a column edit.
    pub(crate) fn limit(&self) -> i64 {
        if self.rows() { MAX_ROWS } else { MAX_COLS }
    }

    /// check returns a *Refusal when the edit is outside the sheet or names no sheet.
    pub(crate) fn check(&self) -> Result<()> {
        let lim = self.limit();
        if self.at < 1 || self.at > lim || self.count < 1 || self.count > lim {
            return Err(Error::of(refuse(
                0,
                format!(
                    "edit outside the sheet: at {}, count {}",
                    self.at, self.count
                ),
            )));
        }
        if !self.insert() && self.at + self.count - 1 > lim {
            return Err(Error::of(refuse(
                0,
                format!("edit outside the sheet: deletes past index {lim}"),
            )));
        }
        if self.sheet.is_empty() {
            return Err(Error::of(refuse(0, "edit names no sheet")));
        }
        Ok(())
    }
}

/// Sheets is where a formula lives: Own is its sheet ("" for a
/// workbook-level defined name, where an unqualified reference has no
/// sheet), and Order is the workbook's sheets in tab order, which says
/// which sheets a 3-D span covers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sheets {
    pub own: String,
    pub order: Vec<String>,
}

impl Sheets {
    /// index returns the position of name in the sheet order, or -1 when absent.
    pub(crate) fn index(&self, name: &str) -> i64 {
        self.order
            .iter()
            .position(|n| strings::equal_fold(n, name))
            .map_or(-1, |i| i as i64)
    }
}

/// Shift rewrites the references in src that a row or column insert or
/// delete on e.Sheet moves, and copies every other byte verbatim; a
/// reference left in place keeps its text. Sheet names match ignoring
/// case. src should lex cleanly (Validate); Invalid tokens are copied.
///
/// Rules (assumptions for excel-smoke to check; docs/design.md, xlsx,
/// Formulas):
///   - Insert: a coordinate at or after At moves by Count; an area's ends
///     move independently, so an area spanning At grows.
///   - Delete: a reference wholly inside the deleted rows or columns
///     becomes #REF! (after its prefix, so Sheet2!A1 becomes Sheet2!#REF!);
///     an area that overlaps them partly is clipped to what remains.
///   - Absolute and relative coordinates move alike.
///   - Whole columns do not change on a row edit, nor whole rows on a
///     column edit.
///   - An area whose far end is the last row (column) keeps it there: it
///     reads "to the end of the sheet".
///   - A coordinate on e.Sheet that would pass row 1,048,576 or column
///     XFD refuses.
///   - References into another workbook ("[1]Sheet1!A1") are never
///     changed, nor is one whose sheet is gone ("#REF!A1").
///   - A shift whose output would lex into other tokens than the ones
///     written refuses: in the malformed "#N/D1" ("#", N, "/", D1; no
///     error constant of ECMA-376 Part 1 §18.17.2), D1 moved to AL1
///     would read as the constant #N/A and the name L1.
///   - A 3-D reference whose span holds e.Sheet refuses when the edit
///     would move it; so does an unqualified reference when the formula
///     has no own sheet, and a span whose ends are not in Order.
///
/// The error is a *Refusal.
pub fn shift(src: &str, sh: &Sheets, e: &Edit) -> Result<String> {
    e.check()?;
    let toks = lex(src);
    let mut err = None;
    let (text, changed, same) = rewrite(&toks, &mut |i, t| {
        if err.is_some() || t.kind != Kind::Ref || after_ref_error(&toks, i) {
            return Cow::Borrowed(t.text);
        }
        shift_token(t, sh, e).unwrap_or_else(|e| {
            err = Some(e);
            Cow::Borrowed(t.text)
        })
    });
    if let Some(err) = err {
        return Err(err);
    }
    if !changed {
        return Ok(src.to_string());
    }
    if !same {
        return Err(Error::of(refuse(
            0,
            format!("shifted formula {} would read as another formula", q(&text)),
        )));
    }
    Ok(text)
}

/// afterRefError reports whether token i stands right after #REF!, which
/// took the place of its sheet ("#REF!$A$1:$B$2", as Excel writes a name
/// of a deleted sheet): it names no cell of any sheet.
pub(crate) fn after_ref_error(toks: &[Token], i: i64) -> bool {
    i > 0 && {
        let before = &toks[i as usize - 1];
        before.kind == Kind::Error && strings::equal_fold(before.text, "#REF!")
    }
}

/// shiftToken returns the text of a Ref token after the edit.
pub(crate) fn shift_token<'a>(t: &Token<'a>, sh: &Sheets, e: &Edit) -> Result<Cow<'a, str>> {
    let unchanged = Ok(Cow::Borrowed(t.text));
    let Some((pre, body)) = split_qualified(t.text) else {
        return unchanged;
    };
    let r = match parse_ref_body(body) {
        Some((r, false)) if !pre.has_book => r,
        _ => return unchanged,
    };
    let (nr, gone, past) = shift_range(r, e);
    if past.is_none() && !gone && nr == r {
        return unchanged;
    }
    // The reference would change: is it on the edited sheet?
    if pre.three_d() {
        let (lo, hi) = (sh.index(&pre.first), sh.index(&pre.last));
        let at = sh.index(&e.sheet);
        if lo < 0 || hi < 0 {
            let msg = format!(
                "3-D reference {} names a sheet not in the workbook",
                q(t.text)
            );
            return Err(Error::of(refuse(t.pos, msg)));
        }
        if at >= lo.min(hi) && at <= lo.max(hi) {
            return Err(Error::of(refuse(
                t.pos,
                format!("3-D reference {} spans sheet {}", q(t.text), q(&e.sheet)),
            )));
        }
        return unchanged;
    }
    if pre.has_sheet() {
        if !strings::equal_fold(&pre.first, &e.sheet) {
            return unchanged;
        }
    } else {
        if sh.own.is_empty() {
            let msg = format!(
                "reference {} has no sheet and the formula has none",
                q(t.text)
            );
            return Err(Error::of(refuse(t.pos, msg)));
        }
        if !strings::equal_fold(&sh.own, &e.sheet) {
            return unchanged;
        }
    }
    if let Some(past) = past {
        return Err(Error::of(Refusal { pos: t.pos, ..past }));
    }
    let mut out = pre.text;
    if gone {
        out.push_str("#REF!");
    } else {
        nr.write(&mut out);
    }
    Ok(Cow::Owned(out))
}

/// shiftRange applies the edit to one range on the edited sheet. gone
/// means the range was wholly deleted.
pub(crate) fn shift_range(r: Range, e: &Edit) -> (Range, bool, Option<Refusal>) {
    if e.rows() && r.kind == RangeKind::Cols || !e.rows() && r.kind == RangeKind::Rows {
        return (r, false, None);
    }
    let lim = e.limit();
    let get = |c: FormulaCell| if e.rows() { c.row } else { c.col };
    let set = |c: &mut FormulaCell, v: i64| {
        if e.rows() {
            c.row = v;
        } else {
            c.col = v;
        }
    };
    let (a, b) = (get(r.from), get(r.to));
    let (lo, hi) = order(a, b);
    let single = r.kind == RangeKind::Cells && r.single;
    let (nlo, nhi);
    if e.insert() {
        let moved = |v: i64| if v >= e.at { v + e.count } else { v };
        nlo = moved(lo);
        nhi = if !single && hi == lim { lim } else { moved(hi) };
        if nlo > lim || nhi > lim {
            return (
                r,
                false,
                Some(refuse(
                    0,
                    format!("the edit moves a reference past {}", limit_name(e)),
                )),
            );
        }
    } else {
        let (first, last) = (e.at, e.at + e.count - 1);
        if lo >= first && hi <= last {
            return (r, true, None);
        }
        nlo = if lo < first {
            lo
        } else if lo <= last {
            first
        } else {
            lo - e.count
        };
        nhi = if !single && hi == lim {
            lim
        } else if hi > last {
            hi - e.count
        } else if hi >= first {
            first - 1
        } else {
            hi
        };
    }
    let mut r = r;
    let (from, to) = if single {
        (nlo, nlo)
    } else if a <= b {
        (nlo, nhi)
    } else {
        (nhi, nlo)
    };
    set(&mut r.from, from);
    set(&mut r.to, to);
    (r, false, None)
}

/// limitName returns "row 1,048,576" for row edits and "column XFD" otherwise.
pub(crate) fn limit_name(e: &Edit) -> &'static str {
    if e.rows() {
        "row 1,048,576"
    } else {
        "column XFD"
    }
}

/// Rename rewrites every sheet prefix in src that names old (ignoring
/// case), the ends of 3-D spans included, to name, quoting it when it
/// needs quotes (NeedsQuote: R10's re-quoting of names that look like
/// references) and dropping quotes only the old name needed; quotes no
/// name of the prefix needed are kept ('Sheet1'! stays quoted), and a
/// span written with its ends quoted apart stays so. References into
/// other workbooks, unqualified references and every other byte are
/// unchanged. Text in string literals (INDIRECT("Old!A1")) is not a
/// reference and is not changed.
pub fn rename(src: &str, old: &str, name: &str) -> String {
    let toks = lex(src);
    // The plain form first; when it would read differently (a span's
    // first end joining the token before it), 3-D spans after ":" quoted
    // apart.
    let pass = |apart: bool| {
        rewrite(&toks, &mut |i, t| {
            if matches!(t.kind, Kind::Ref | Kind::Name | Kind::Func) {
                return rename_token(
                    t.text,
                    old,
                    name,
                    i > 0 && toks[i as usize - 1].text == ":",
                    apart,
                );
            }
            Cow::Borrowed(t.text)
        })
    };
    let (mut text, mut changed, same) = pass(false);
    if !same {
        (text, changed, _) = pass(true);
    }
    if !changed {
        return src.to_string();
    }
    text
}

/// renameToken renames the sheet prefix in text to name when it names old
/// ignoring case. afterColon and apart are as for spanPrefix.
pub(crate) fn rename_token<'a>(
    text: &'a str,
    old: &str,
    name: &str,
    after_colon: bool,
    apart: bool,
) -> Cow<'a, str> {
    let (pre, rest) = match split_qualified(text) {
        Some((pre, rest)) if pre.has_sheet() && !pre.has_book => (pre, rest),
        _ => return Cow::Borrowed(text),
    };
    let hit_first = strings::equal_fold(&pre.first, old);
    let hit_last = !pre.last.is_empty() && strings::equal_fold(&pre.last, old);
    if !hit_first && !hit_last {
        return Cow::Borrowed(text);
    }
    let first = if hit_first { name } else { &pre.first };
    let last = if hit_last { name } else { &pre.last };
    if !after_colon {
        // After ":" a span's quotes may be the context's, not a choice
        // (A:'Jan':'Mar'! keeps A:Jan from reading as columns): there
        // the prefix is written afresh.
        if let Some((wa, wb)) = split_apart(&pre) {
            let ends = |keep: bool| {
                (
                    renamed_end(wa, &pre.first, first, hit_first, keep),
                    renamed_end(wb, &pre.last, last, hit_last, keep),
                )
            };
            let (mut a, mut b) = ends(apart);
            if !a.starts_with('\'') && !b.starts_with('\'') {
                // Both ends bare would make it a bare span (Jan:Mar!),
                // which a later rename writes as one quoted span: the
                // quotes stay, so that the form does.
                (a, b) = ends(true);
            }
            if (a.starts_with('\'') || !needs_quote(first))
                && (b.starts_with('\'') || !needs_quote(last))
            {
                return Cow::Owned(format!("{a}:{b}!{rest}"));
            }
        }
    }
    let mut p = sheet_prefix(first, last);
    if !p.starts_with('\'')
        && !needs_quote(first)
        && (last.is_empty() || !needs_quote(last))
        && quoted_by_choice(&pre)
        && (!after_colon || last.is_empty())
    {
        p = quoted_prefix(first, last);
    }
    if after_colon && !last.is_empty() && (apart || p.starts_with('\'')) {
        p = quoted_apart(first, last);
    }
    Cow::Owned(p + rest)
}

/// quotedByChoice reports whether prefix pre was written in quotes that
/// none of its sheet names needs ('Sheet1'!): a rename keeps them, so
/// that renaming there and back restores the text whenever the
/// intermediate name needs no quotes either. Quotes a name needed are
/// not kept for a new name that needs none.
pub(crate) fn quoted_by_choice(pre: &Prefix) -> bool {
    pre.quoted && !needs_quote(&pre.first) && (pre.last.is_empty() || !needs_quote(&pre.last))
}

/// splitApart returns the two ends of a 3-D span prefix written with its
/// ends quoted apart ('Jan':'Mar'!, or one end bare: Jan:'My Sheet'!),
/// each as written; ok is false for any other prefix ('Jan:Mar'!,
/// Jan:Mar!, a single sheet).
pub(crate) fn split_apart(pre: &Prefix) -> Option<(&str, &str)> {
    if !pre.three_d() || !pre.quoted || pre.has_book {
        return None;
    }
    let body = strings::trim_suffix(&pre.text, "!");
    let e = sheet_part(body, 0, &mut Seen::default()) as usize;
    if e == 0 || body.as_bytes().get(e) != Some(&b':') {
        return None;
    }
    Some((&body[..e], &body[e + 1..]))
}

/// renamedEnd returns one end of a span written apart after a rename:
/// written as it was when it was not renamed (renamed false), else name,
/// quoted when it needs quotes or when the end was quoted though its old
/// name (was) needed none, or when keep asks to keep the quotes it had
/// (Rename's second pass, when a bare end ran into the other: 'S':A!
/// renamed back to S:A! would read as the columns S:A). renameToken
/// writes the span afresh instead when an end left bare needs quotes
/// ('S':0! renamed).
pub(crate) fn renamed_end(
    written: &str,
    was: &str,
    name: &str,
    renamed: bool,
    keep: bool,
) -> String {
    if !renamed {
        return written.to_string();
    }
    if needs_quote(name) || written.starts_with('\'') && (keep || !needs_quote(was)) {
        return format!("'{}'", name.replace('\'', "''"));
    }
    name.to_string()
}

/// quotedPrefix writes the prefix for sheet first or the span first:last
/// quoted as one ('Jan:Mar'!), "!" included, for names that hold no ":".
pub(crate) fn quoted_prefix(first: &str, last: &str) -> String {
    let mut p = format!("'{}", first.replace('\'', "''"));
    if !last.is_empty() {
        p.push(':');
        p.push_str(&last.replace('\'', "''"));
    }
    p.push_str("'!");
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    const ORDER: [&str; 5] = ["Jan", "Feb", "Mar", "Other", "My Sheet"];

    fn sheets(own: &str, order: &[&str]) -> Sheets {
        Sheets {
            own: own.into(),
            order: order.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn edit(sheet: &str, kind: EditKind, at: i64, count: i64) -> Edit {
        Edit {
            sheet: sheet.into(),
            kind,
            at,
            count,
        }
    }

    #[test]
    fn shifts() {
        let own = sheets("Feb", &ORDER);
        let ins = |at, n| edit("Feb", EditKind::InsertRows, at, n);
        let del = |at, n| edit("Feb", EditKind::DeleteRows, at, n);
        let ins_c = |at, n| edit("Feb", EditKind::InsertCols, at, n);
        let del_c = |at, n| edit("Feb", EditKind::DeleteCols, at, n);
        for (src, e, want) in [
            ("A1+A5", ins(3, 2), "A1+A7"),
            ("$A$5*A$5", ins(5, 1), "$A$6*A$6"),
            ("SUM(A2:A10)", ins(5, 3), "SUM(A2:A13)"),
            ("SUM(A5:A10)", ins(5, 3), "SUM(A8:A13)"),
            ("SUM(A2:A4)", ins(5, 3), "SUM(A2:A4)"),
            ("A:A+3:4", ins(1, 1), "A:A+4:5"),
            ("A1:A1048576", ins(2, 1), "A1:A1048576"),
            ("Jan!A1048576+A5", ins(2, 1), "Jan!A1048576+A6"),
            ("Mar:Other!A1048576+A5", ins(2, 1), "Mar:Other!A1048576+A6"),
            ("feb!A5+Jan!A5", ins(1, 1), "feb!A6+Jan!A5"),
            (
                "'My Sheet'!A5",
                edit("my sheet", EditKind::InsertRows, 1, 1),
                "'My Sheet'!A6",
            ),
            ("[1]Feb!A5", ins(1, 1), "[1]Feb!A5"),
            ("\"A5\"&Rate&T[Col]", ins(1, 1), "\"A5\"&Rate&T[Col]"),
            ("Jan:Mar!A1", ins(5, 1), "Jan:Mar!A1"),
            (
                "Jan:Feb!A9",
                edit("Mar", EditKind::InsertRows, 1, 1),
                "Jan:Feb!A9",
            ),
            ("a5 + B5", ins(1, 1), "A6 + B6"),
            ("A5", del(5, 1), "#REF!"),
            ("Feb!A5:B6", del(5, 2), "Feb!#REF!"),
            ("A6", del(2, 3), "A3"),
            ("SUM(A2:A10)", del(5, 2), "SUM(A2:A8)"),
            ("SUM(A5:A10)", del(3, 4), "SUM(A3:A6)"),
            ("SUM(A2:A6)", del(5, 4), "SUM(A2:A4)"),
            ("SUM(A10:A2)", del(5, 2), "SUM(A8:A2)"),
            ("3:5", del(4, 1), "3:4"),
            ("A5:A1048576", del(1, 2), "A3:A1048576"),
            ("C1+A1", ins_c(2, 1), "D1+A1"),
            ("B:C", del_c(2, 1), "B:B"),
            ("B1", del_c(2, 1), "#REF!"),
            ("3:3", ins_c(1, 1), "3:3"),
            ("Sheet2!#REF!+A1", ins(1, 1), "Sheet2!#REF!+A2"),
        ] {
            assert_eq!(shift(src, &own, &e).unwrap(), want, "{src:?} {e:?}");
        }
    }

    #[test]
    fn refuses_shifts() {
        for (src, sh, e, reason) in [
            (
                "A1048576",
                sheets("S", &[]),
                edit("S", EditKind::InsertRows, 1, 1),
                "past row",
            ),
            (
                "XFD1",
                sheets("S", &[]),
                edit("S", EditKind::InsertCols, 1, 1),
                "past column",
            ),
            (
                "Jan:Mar!A5",
                sheets("S", &ORDER),
                edit("Feb", EditKind::InsertRows, 1, 1),
                "spans",
            ),
            (
                "Jan:Nope!A5",
                sheets("S", &ORDER),
                edit("Feb", EditKind::InsertRows, 1, 1),
                "not in the workbook",
            ),
            (
                "A5",
                sheets("", &[]),
                edit("Feb", EditKind::InsertRows, 1, 1),
                "no sheet",
            ),
            (
                "A5",
                sheets("S", &[]),
                edit("S", EditKind::InsertRows, 0, 1),
                "outside",
            ),
            (
                "A5",
                sheets("S", &[]),
                edit("S", EditKind::DeleteRows, MAX_ROWS, 2),
                "outside",
            ),
            // "#N/D1" is no error constant (ECMA-376 Part 1 §18.17.2): it lexes
            // as "#", N, "/", D1. Shifting D1 to AL1 would write "#N/AL1",
            // which reads as the constant #N/A and the name L1.
            (
                "#N/D1",
                sheets("S", &[]),
                edit("S", EditKind::InsertCols, 4, 34),
                "would read",
            ),
        ] {
            let err = shift(src, &sh, &e).unwrap_err();
            let refusal = err.downcast_ref::<Refusal>().unwrap();
            assert!(refusal.reason.contains(reason), "{src:?}: {err}");
        }
        // An unqualified reference the edit leaves alone needs no sheet.
        let e = edit("Feb", EditKind::InsertRows, 5, 1);
        assert_eq!(
            shift("A1+Feb!A1", &sheets("", &[]), &e).unwrap(),
            "A1+Feb!A1"
        );
    }

    // An insert followed by its inverse is the identity on every
    // reference, and a delete followed by its inverse is too when no
    // reference touches the deleted lines.
    #[test]
    fn inverse_restores() {
        let sh = sheets("Feb", &ORDER);
        for src in [
            "SUM(A1:C9)+B5*$D$7-Feb!E3:E8/'My Sheet'!A1",
            "2:4+B:B",
            "A1048576:B1048576",
            "Jan!A3+Mar!C9",
            "INDEX(A1:A1048576,5)",
            "XFD5+A5:XFD5",
            "{1,2}+T[#All]+\"A1\"",
        ] {
            for kind in [EditKind::InsertRows, EditKind::InsertCols] {
                for at in [1, 2, 3, 5, 9, 1000] {
                    for n in [1, 3] {
                        let e = edit("Feb", kind, at, n);
                        // Off the grid: refused, no inverse to check.
                        if let Ok(got) = shift(src, &sh, &e) {
                            assert_eq!(shift(&got, &sh, &e.inverse()).unwrap(), src, "{e:?}");
                        }
                    }
                }
            }
        }
        let e = edit("Feb", EditKind::DeleteRows, 20, 4);
        let src = "SUM(A1:A10)+B30+C40:C50";
        let got = shift(src, &sh, &e).unwrap();
        assert_eq!(shift(&got, &sh, &e.inverse()).unwrap(), src);
    }

    // Shift rewrites only the references it moves; an unmoved one keeps
    // its spelling, leading zeros and lowercase included.
    #[test]
    fn keeps_unmoved_spelling() {
        for (src, want, at) in [("A01+b2+Z0001", "A01+b2+AA1", 5), ("A01+b2", "B1+C2", 1)] {
            let e = edit("Budget", EditKind::InsertCols, at, 1);
            assert_eq!(shift(src, &sheets("Budget", &[]), &e).unwrap(), want);
        }
    }

    #[test]
    fn renames() {
        for (src, old, new, want) in [
            ("Feb!A1+feb!B2+A3", "Feb", "Qtr", "Qtr!A1+Qtr!B2+A3"),
            ("Feb!A1", "Feb", "My Sheet", "'My Sheet'!A1"),
            ("'My Sheet'!A1", "my sheet", "Plain", "Plain!A1"),
            ("Feb!A1", "Feb", "A1", "'A1'!A1"),
            ("Feb!A1", "Feb", "R1C1", "'R1C1'!A1"),
            ("Feb!A1", "Feb", "Bob's", "'Bob''s'!A1"),
            ("Jan:Feb!A1", "Feb", "Q 1", "'Jan:Q 1'!A1"),
            ("Feb!Rate+Feb!#REF!", "Feb", "Qtr", "Qtr!Rate+Qtr!#REF!"),
            ("[1]Feb!A1", "Feb", "Q1", "[1]Feb!A1"),
            ("INDIRECT(\"Feb!A1\")", "Feb", "Q1", "INDIRECT(\"Feb!A1\")"),
            ("Febr!A1", "Feb", "Q1", "Febr!A1"),
            // After "rate_a:" (a name, then the range operator) a span quoted
            // as a whole would read back as the span rate_a:'Jan:Q 1' and
            // swallow the name; each end is quoted apart instead (FuzzShift
            // seeds dfa56f2bf1fb36ef, 3b7486f07c7ff3c9).
            ("rate_a:Jan:Feb!A1", "Feb", "Q 1", "rate_a:'Jan':'Q 1'!A1"),
            ("rate_a:2024:Feb!A1", "Feb", "Mar", "rate_a:'2024':'Mar'!A1"),
            ("rate_a:Jan:Feb!A1", "Feb", "Mar", "rate_a:Jan:Mar!A1"),
            ("rate_a:'Jan':'Q 1'!A1", "Q 1", "Feb", "rate_a:Jan:Feb!A1"),
            // A bare first end that would join the token before it (A:Jan
            // reads as the columns A:JAN) is quoted apart too.
            ("A:Gone:A!A", "Gone", "Jan", "A:'Jan':'A'!A"),
            ("A:Gone:Mar!A1", "Gone", "Feb", "A:'Feb':'Mar'!A1"),
            ("Feb!A1", "Feb", "Q1", "'Q1'!A1"),
            (
                "'Sheet1'!$A$1:$T$63",
                "Sheet1",
                "Hunt Tmp",
                "'Hunt Tmp'!$A$1:$T$63",
            ),
            ("'Sheet1'!A1", "Sheet1", "Tmp", "'Tmp'!A1"),
            ("'Sheet1'!A1+Sheet1!B1", "Sheet1", "Tmp", "'Tmp'!A1+Tmp!B1"),
            (
                "'Other'!A1+Sheet1!B1+'Other'!Rate",
                "Sheet1",
                "X",
                "'Other'!A1+X!B1+'Other'!Rate",
            ),
            (
                "'time (pnrst)':'time (misc) - last'!B1:B1",
                "time (misc) - last",
                "Hunt Tmp",
                "'time (pnrst)':'Hunt Tmp'!B1:B1",
            ),
            ("'Jan:Mar'!A1", "Mar", "Apr", "'Jan:Apr'!A1"),
            ("'Jan':'Mar'!A1", "Mar", "Apr", "'Jan':'Apr'!A1"),
            (
                "SUM('Jan:Mar'!A1)",
                "Jan",
                "My Sheet",
                "SUM('My Sheet:Mar'!A1)",
            ),
            ("'Sheet1'!A1", "Sheet1", "Bob's", "'Bob''s'!A1"),
            // Quotes the old name needed go when the new one needs none.
            ("'My Sheet'!A1", "My Sheet", "Plain", "Plain!A1"),
            ("'Q 1'!A1", "Q 1", "A1", "'A1'!A1"),
        ] {
            assert_eq!(rename(src, old, new), want, "{src:?} {old:?} {new:?}");
        }
    }

    // Renaming A to B and B back to A restores the bytes whenever the
    // reference spells A as the sheet does and B can keep the quoting A
    // was written with.
    #[test]
    fn renames_there_and_back() {
        for (src, a, b) in [
            ("'Sheet1'!$A$1:$T$63*2", "Sheet1", "Tmp"),
            ("Sheet1!A1+'Sheet1'!B2", "Sheet1", "Tmp"),
            ("Feb!A1+'My Sheet'!B2", "Feb", "Q 1"),
            ("Feb!A1+'My Sheet'!B2", "My Sheet", "Q 1"),
            ("Feb!A1+'My Sheet'!B2", "My Sheet", "Plain"),
            (
                "SUM('time (pnrst)':'time (misc) - last'!B1:B1)",
                "time (misc) - last",
                "Hunt Tmp",
            ),
            (
                "SUM('time (pnrst)':'time (misc) - last'!B1:B1)",
                "time (pnrst)",
                "Tmp",
            ),
            ("SUM('Jan:Mar'!A1)+'Jan':'Mar'!B2", "Mar", "Apr"),
            ("SUM('Jan:Mar'!A1)+'Jan':'Mar'!B2", "Jan", "Qx"),
            ("rate_a:Jan:Feb!A1", "Feb", "Q 1"),
            ("rate_a:'Jan':'Q 1'!A1", "Q 1", "Feb2"),
            ("A:Gone:Mar!A1", "Gone", "Feb"),
        ] {
            let there = rename(src, a, b);
            assert_ne!(there, src);
            assert_eq!(rename(&there, b, a), src, "{there:?}");
        }
    }

    // A reference whose sheet is #REF! stays while the others of its
    // formula move.
    #[test]
    fn after_a_ref_error() {
        let e = edit("S", EditKind::InsertRows, 5, 1);
        for (src, own, want) in [
            ("#REF!$A$10:$B$20", "", "#REF!$A$10:$B$20"),
            ("#REF!A10+A10", "S", "#REF!A10+A11"),
            ("S!$A$10,#REF!$A$10", "", "S!$A$11,#REF!$A$10"),
            ("#N/A+A10", "S", "#N/A+A11"),
        ] {
            assert_eq!(shift(src, &sheets(own, &["S"]), &e).unwrap(), want, "{src}");
        }
    }
}
