use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use xlsx_formula::Kind;

/// SpanMoved reports whether formula text has a 3-D reference
/// ("Jan:Mar!B2") whose span covers other sheets in order after than in
/// before (each the workbook's sheet names in tab order): a sheet moved
/// into, out of or across the span changes what it refers to, so its
/// cached value is stale. A span naming a sheet not in the workbook, and
/// one into another workbook, refers to nothing either way.
pub fn span_moved(text: &str, before: &[String], after: &[String]) -> bool {
    if !text.contains(':') || !text.contains('!') {
        return false;
    }
    xlsx_formula::lex(text)
        .iter()
        .filter(|t| t.kind == Kind::Ref)
        .any(|t| match xlsx_formula::split_qualified(t.text) {
            Some((p, _)) if !p.has_book && p.three_d() => span_of(&p, before) != span_of(&p, after),
            _ => false,
        })
}

/// spanOf is the set of sheet names (case-folded) a span from p.First to
/// p.Last covers in order, empty when an end is not in it.
pub(crate) fn span_of(p: &xlsx_formula::Prefix, order: &[String]) -> BTreeSet<String> {
    let folded: Vec<String> = order.iter().map(|n| casefold::simple(n)).collect();
    let last = |name: &str| {
        let name = casefold::simple(name);
        folded.iter().rposition(|n| *n == name)
    };
    match (last(&p.first), last(&p.last)) {
        (Some(a), Some(b)) => folded[a.min(b)..=a.max(b)].iter().cloned().collect(),
        _ => BTreeSet::new(),
    }
}

/// SpanMovedInSheet reports whether any cell formula of worksheet src
/// (its whole text) is SpanMoved. A byte prefilter for "!" skips a sheet
/// with no qualified reference.
pub fn span_moved_in_sheet(
    src: &str,
    before: &[String],
    after: &[String],
) -> std::result::Result<bool, gostd::Error> {
    if !src.contains('!') {
        return Ok(false);
    }
    let moved = Rc::new(Cell::new(false));
    let (seen, before, after) = (moved.clone(), before.to_vec(), after.to_vec());
    let row = move |row: &xlsx_sheet::Row| {
        if row
            .cells
            .iter()
            .any(|c| c.f.present && span_moved(&c.f.text, &before, &after))
        {
            seen.set(true);
            return Err(xlsx_sheet::err_stop_rows());
        }
        Ok(())
    };
    let opt = xlsx_sheet::ScanOptions {
        from: 1,
        to: xlsx_formula::MAX_ROWS,
        row: Some(Rc::new(row)),
        ..Default::default()
    };
    match xlsx_sheet::scan(src, &opt) {
        Err(e) if !e.is(&xlsx_sheet::err_stop_rows()) => Err(e),
        _ => Ok(moved.get()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Which moves change what a 3-D span covers.
    #[test]
    fn moved_spans() {
        let order = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        for (text, after, want) in [
            ("SUM(Jan:Mar!B2)", "Jan Feb Mar Sum", false),
            ("SUM(Jan:Mar!B2)", "Feb Jan Mar Sum", true),
            ("SUM(Jan:Mar!B2)", "Jan Mar Feb Sum", true),
            ("SUM(Jan:Mar!B2)", "Jan Feb Sum Mar", true),
            ("SUM(Jan:Mar!B2)", "Sum Jan Feb Mar", false),
            ("SUM(Jan:Mar!B2)", "Mar Feb Jan Sum", false),
            ("SUM('jan:mar'!B2)", "Feb Jan Mar Sum", true),
            ("SUM(Jan!B2:Mar!B2)", "Feb Jan Mar Sum", false),
            ("SUM([1]Jan:Mar!B2)", "Feb Jan Mar Sum", false),
            ("SUM(Jan:Apr!B2)", "Feb Jan Mar Sum", false),
            ("\"Jan:Mar!B2\"", "Feb Jan Mar Sum", false),
        ] {
            assert_eq!(
                span_moved(text, &order("Jan Feb Mar Sum"), &order(after)),
                want,
                "{text} after {after}"
            );
        }
    }
}
