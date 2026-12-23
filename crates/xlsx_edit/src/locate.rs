use crate::*;
use gostd::bail;
use ooxml_xmlscan::Kind;

gostd::sentinel! {
    /// errLex is returned when the bytes at a position are not a node: the
    /// source is not the well-formed part the caller indexed.
    pub(crate) fn err_lex = "edit: worksheet bytes are not where the index says"
}

/// child is one top-level element of the worksheet root.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Child {
    pub(crate) local: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// layout is where things are in one worksheet text.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Layout {
    /// prefix is the root's prefix with its colon ("x:"), "" for the
    /// default namespace; new elements are written with it. ns is the
    /// root's namespace (Transitional or Strict).
    pub(crate) prefix: String,
    pub(crate) ns: String,
    /// decls are the root's namespace declarations as written
    /// (` xmlns="…" xmlns:r="…"`), for checking a fragment in its scope.
    pub(crate) decls: String,
    /// contentStart and contentEnd bound the root's content: from the end
    /// of its start tag to the start of its end tag.
    pub(crate) content_start: i64,
    pub(crate) content_end: i64,
    /// children are the root's element children in document order.
    pub(crate) children: Vec<Child>,
    /// sd is sheetData's index in children; sdEmpty says it is an
    /// empty-element tag; sdInner and sdInnerEnd bound its content when
    /// it is not.
    pub(crate) sd: i64,
    pub(crate) sd_empty: bool,
    pub(crate) sd_inner: i64,
    pub(crate) sd_inner_end: i64,
}

/// locateLayout finds the layout of src, whose index is ix: the root, its
/// top-level children, and sheetData (whose rows are skipped by jumping
/// from the last indexed row's start to its end). It reads the head, the
/// last row and the tail only.
pub(crate) fn locate_layout(src: &str, ix: &xlsx_sheet::Index) -> gostd::Result<Layout> {
    let mut l = Layout {
        sd: -1,
        ..Default::default()
    };
    let mut i = 0;
    let root = loop {
        let n = ooxml_xmlscan::next(src, i).map_err(|_| err_lex())?;
        if n.is_element() {
            break n;
        }
        i = n.end;
    };
    if root.kind == Kind::EmptyTag {
        bail!(wrap err_lex(); "{}: the worksheet root is empty", err_lex());
    }
    let name = root.name(src);
    l.prefix = name[..name.len() - root.local(src).len()].to_string();
    if let Some(a) = ooxml_xmlscan::find_attr(src, root, &xmlns_for(&l.prefix)) {
        l.ns = a.value(src).into_owned();
    }
    for a in ooxml_xmlscan::attrs(src, root) {
        let n = a.name(src);
        if n == "xmlns" || n.starts_with("xmlns:") {
            // In its own quotes: the value may hold the other kind.
            let q = a.quote(src) as char;
            l.decls += &format!(" {n}={q}{}{q}", a.raw(src));
        }
    }
    l.content_start = root.end;
    i = root.end;
    loop {
        let n = ooxml_xmlscan::next(src, i).map_err(|_| err_lex())?;
        match n.kind {
            Kind::EndTag => {
                l.content_end = n.start;
                if l.sd < 0 {
                    bail!(wrap err_lex(); "{}: the worksheet has no sheetData", err_lex());
                }
                return Ok(l);
            }
            Kind::StartTag | Kind::EmptyTag => {
                let mut c = Child {
                    local: n.local(src).to_string(),
                    start: n.start,
                    end: 0,
                };
                if c.local == "sheetData" && l.sd < 0 {
                    l.sd = l.children.len() as i64;
                    c.end = sheet_data_end(src, n, ix, &mut l)?;
                } else {
                    c.end = ooxml_xmlscan::element_end(src, n).map_err(|_| err_lex())?.1;
                }
                i = c.end;
                l.children.push(c);
            }
            _ => i = n.end,
        }
    }
}

/// xmlnsFor returns the namespace declaration name for a tag prefix ("xmlns:x", or "xmlns" when empty).
pub(crate) fn xmlns_for(prefix: &str) -> String {
    match prefix.strip_suffix(':') {
        None => "xmlns".to_string(),
        Some(p) => format!("xmlns:{p}"),
    }
}

/// sheetDataEnd returns the end of the sheetData element whose start tag
/// is n, filling l's sheetData fields. Its rows are not lexed: the scan
/// resumes at the end of the last indexed row (or at the start of the
/// content when there is none) and must meet only text, comments and
/// sheetData's end tag; a row the index does not hold (one Scan skipped)
/// is errLex.
pub(crate) fn sheet_data_end(
    src: &str,
    n: ooxml_xmlscan::Token,
    ix: &xlsx_sheet::Index,
    l: &mut Layout,
) -> gostd::Result<i64> {
    if n.kind == Kind::EmptyTag {
        l.sd_empty = true;
        return Ok(n.end);
    }
    l.sd_inner = n.end;
    let mut i = n.end;
    let k = ix.rows();
    if k > 0 {
        let (_, _, off) = ix.row(k - 1);
        let r = ooxml_xmlscan::next(src, off).map_err(|_| err_lex())?;
        i = ooxml_xmlscan::element_end(src, r).map_err(|_| err_lex())?.1;
    }
    loop {
        let c = ooxml_xmlscan::next(src, i).map_err(|_| err_lex())?;
        match c.kind {
            Kind::EndTag => {
                l.sd_inner_end = c.start;
                return Ok(c.end);
            }
            Kind::StartTag | Kind::EmptyTag => {
                bail!(wrap err_lex(); "{}: sheetData holds an element the index skipped", err_lex())
            }
            _ => i = c.end,
        }
    }
}

impl Layout {
    /// element returns the top-level children named local, in order.
    pub(crate) fn element(&self, local: &str) -> Vec<&Child> {
        self.children.iter().filter(|c| c.local == local).collect()
    }

    /// insertPoint returns where a new top-level element named local goes:
    /// the start of the first existing child the worksheet's schema order
    /// puts after it, else the end of the root's content. Children the order
    /// does not know (foreign elements) do not move the point.
    pub(crate) fn insert_point(&self, local: &str) -> gostd::Result<i64> {
        let Some(want) = worksheet_rank(local) else {
            bail!("edit: {local} is not a worksheet child");
        };
        let after = self
            .children
            .iter()
            .find(|c| worksheet_rank(&c.local).is_some_and(|r| r > want));
        Ok(after.map_or(self.content_end, |c| c.start))
    }
}

/// rowSpan is one located row.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RowSpan {
    pub(crate) num: i64,
    /// the start tag is src[start:tagEnd]
    pub(crate) start: i64,
    pub(crate) tag_end: i64,
    pub(crate) end: i64,
    /// an empty-element tag
    pub(crate) empty: bool,
    /// content bounds (innerStart == inner when empty)
    pub(crate) inner_start: i64,
    pub(crate) inner: i64,
}

/// cellSpan is one located cell of a row.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CellSpan {
    pub(crate) col: i64,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// findRow returns the position in ix of row num and whether it is there;
/// when it is not, the position is where it would be inserted.
pub(crate) fn find_row(ix: &xlsx_sheet::Index, num: i64) -> (i64, bool) {
    let n = ix.rows();
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let m = lo + (hi - lo) / 2;
        if ix.row(m).0 >= num {
            hi = m;
        } else {
            lo = m + 1;
        }
    }
    (lo, lo < n && ix.row(lo).0 == num)
}

/// locateRow returns the span of the i-th indexed row of src.
pub(crate) fn locate_row(src: &str, ix: &xlsx_sheet::Index, i: i64) -> gostd::Result<RowSpan> {
    let (num, _, off) = ix.row(i);
    let n = ooxml_xmlscan::next(src, off).map_err(|_| err_lex())?;
    if !n.is_element() || n.local(src) != "row" {
        return Err(err_lex());
    }
    let (content_end, end) = ooxml_xmlscan::element_end(src, n).map_err(|_| err_lex())?;
    Ok(RowSpan {
        num,
        start: n.start,
        tag_end: n.end,
        end,
        empty: n.kind == Kind::EmptyTag,
        inner_start: n.end,
        inner: content_end,
    })
}

/// rowChildren returns the element children of row r: its cells, with
/// their columns, and the start of the first child that is not a cell
/// (extLst), or r.inner when there is none. A cell's column is its r
/// attribute, or the one after the previous cell's when r is absent, as
/// sheet.Scan counts.
pub(crate) fn row_children(src: &str, r: RowSpan) -> gostd::Result<(Vec<CellSpan>, i64)> {
    let mut cells = Vec::new();
    let mut other = r.inner;
    let mut prev = 0;
    let mut i = r.inner_start;
    while i < r.inner {
        let n = ooxml_xmlscan::next(src, i).map_err(|_| err_lex())?;
        if !n.is_element() {
            i = n.end;
            continue;
        }
        let (_, end) = ooxml_xmlscan::element_end(src, n).map_err(|_| err_lex())?;
        i = end;
        if n.local(src) != "c" {
            if other == r.inner {
                other = n.start;
            }
            continue;
        }
        let mut col = prev + 1;
        if let Some(a) = ooxml_xmlscan::find_attr(src, n, "r") {
            let v = a.value(src);
            let Some(c) = xlsx_formula::parse_cell(&v) else {
                bail!(wrap err_lex(); "{}: cell address {}", err_lex(), gostd::fmt::q(&v));
            };
            col = c.col;
        }
        cells.push(CellSpan {
            col,
            start: n.start,
            end,
        });
        prev = col;
    }
    Ok((cells, other))
}
