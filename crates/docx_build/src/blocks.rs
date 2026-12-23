use crate::*;
use docx_html::{Atom, AtomKind, Item, ItemKind, Opt, ParaAttrs};
use std::rc::Rc;

/// Block is one block of document HTML: a paragraph or a table (exactly
/// one of the two is set).
#[derive(Clone, Default)]
pub struct Block {
    pub para: Option<Para>,
    pub table: Option<Rc<Table>>,
}

/// Table is an HTML table as written: its rows in order and the style
/// read writes for it.
#[derive(Clone, Default)]
pub struct Table {
    pub css: String,
    pub rows: Vec<Row>,
}

/// Row is a table row: its cells in order and its style.
#[derive(Clone, Default)]
pub struct Row {
    pub css: String,
    pub cells: Vec<BuildCell>,
}

/// Cell is a table cell: its spans (1 when not written), its style and its
/// content, paragraphs and nested tables.
///
/// (Go: `Cell`)
#[derive(Clone, Default)]
pub struct BuildCell {
    pub css: String,
    pub colspan: i64,
    pub rowspan: i64,
    pub blocks: Vec<Block>,
}

/// Blocks splits document HTML items into paragraphs and tables, with the
/// paragraph rules of Paragraphs. Table structure must nest as HTML has
/// it: rows in a table, cells in a row, content in a cell.
pub fn blocks(items: &[Item]) -> std::result::Result<Vec<Block>, gostd::Error> {
    collect(items, true)
}

/// frame is an open table during collect: the table, which joins the
/// blocks of the container it sits in when it closes, and whether its
/// last cell is open.
#[derive(Clone, Default)]
pub(crate) struct Frame {
    pub(crate) table: Table,
    pub(crate) in_cell: bool,
    /// around is the text-align of the cell the table is in, align the
    /// open cell's, "" for none: a cell without one has the one around it,
    /// as CSS inherits it.
    pub(crate) around: &'static str,
    pub(crate) align: &'static str,
}

/// container is where the next block goes: the open cell's blocks, or the
/// root; none when a table is open without a cell.
fn container<'a>(root: &'a mut Vec<Block>, stack: &'a mut [Frame]) -> Option<&'a mut Vec<Block>> {
    match stack.last_mut() {
        None => Some(root),
        Some(f) if !f.in_cell => None,
        Some(f) => f
            .table
            .rows
            .last_mut()
            .and_then(|r| r.cells.last_mut())
            .map(|c| &mut c.blocks),
    }
}

/// collect is Blocks; without tables, table structure is refused as
/// Paragraphs refuses it.
pub(crate) fn collect(
    items: &[Item],
    tables: bool,
) -> std::result::Result<Vec<Block>, gostd::Error> {
    // tables: document HTML
    let mut root = Vec::new();
    let mut stack = Vec::new();
    let mut cells = 0; // the w:tc of the closed tables
    // Whether the container's last block is an open paragraph: the parser
    // puts no table structure between a paragraph's open and close.
    let mut open = false;
    for it in items {
        match it.kind {
            ItemKind::ItemParaOpen => {
                let align = stack.last().map_or("", |f: &Frame| f.align);
                let Some(c) = container(&mut root, &mut stack) else {
                    return Err(content_err("a paragraph inside a table goes in a cell"));
                };
                let mut attrs = it.para.as_deref().cloned().unwrap_or_default();
                check_para(&attrs)?;
                align_paragraph(&mut attrs, align);
                c.push(Block {
                    para: Some(Para {
                        attrs,
                        atoms: Vec::new(),
                    }),
                    table: None,
                });
                open = true;
            }
            ItemKind::ItemParaClose => open = false,
            ItemKind::ItemStruct => {
                if !tables {
                    return Err(unsupported("table"));
                }
                structure(&mut stack, &mut root, &mut cells, it)?;
                open = false;
            }
            ItemKind::ItemAtom => {
                let para = container(&mut root, &mut stack)
                    .filter(|_| open)
                    .and_then(|c| c.last_mut())
                    .and_then(|b| b.para.as_mut());
                let Some(para) = para else {
                    return Err(content_err("content outside a paragraph"));
                };
                check_atom(&it.atom, tables)?;
                para.atoms.push(it.atom.clone());
            }
        }
    }
    if !stack.is_empty() {
        return Err(unsupported("table"));
    }
    Ok(root)
}

/// structure applies one table token to the open tables; root takes a
/// closed table no other holds. cells counts the cells of the closed ones
/// (tableCells).
pub(crate) fn structure(
    stack: &mut Vec<Frame>,
    root: &mut Vec<Block>,
    cells: &mut i64,
    it: &Item,
) -> std::result::Result<(), gostd::Error> {
    let a = it.table.as_deref().cloned().unwrap_or_default();
    let css = if a.css.ok { a.css.v } else { String::new() };
    match it.struct_.as_str() {
        "table" => {
            if stack.last().is_some_and(|f| !f.in_cell) {
                return Err(content_err("a table inside a table goes in a cell"));
            }
            stack.push(Frame {
                around: stack.last().map_or("", |f| f.align),
                table: Table {
                    css,
                    rows: Vec::new(),
                },
                ..Default::default()
            });
        }
        "/table" => {
            let Some(f) = stack.pop_if(|f| !f.in_cell) else {
                return Err(content_err("</table> closes no table"));
            };
            if f.table.rows.is_empty() {
                return Err(content_err("a table needs at least one row"));
            }
            *cells += table_cells(&f.table);
            if *cells > MAX_TABLE_CELLS {
                return Err(content_err(format!(
                    "the tables have more than {MAX_TABLE_CELLS} cells, counting a cell in every row its rowspan covers"
                )));
            }
            if let Some(c) = container(root, stack) {
                c.push(Block {
                    para: None,
                    table: Some(Rc::new(f.table)),
                });
            }
        }
        "tr" => match stack.last_mut() {
            Some(f) if !f.in_cell => f.table.rows.push(Row {
                css,
                cells: Vec::new(),
            }),
            _ => return Err(content_err("<tr> belongs in a table")),
        },
        "/tr" => match stack.last() {
            Some(f) if !f.in_cell => {
                if f.table.rows.last().is_none_or(|r| r.cells.is_empty()) {
                    return Err(content_err("a table row needs at least one cell"));
                }
            }
            _ => return Err(content_err("</tr> closes no row")),
        },
        "/td" => match stack.last_mut() {
            Some(f) if f.in_cell => f.in_cell = false,
            _ => return Err(content_err("</td> closes no cell")),
        },
        // "td …"
        _ => {
            let Some(f) = stack.last_mut().filter(|f| !f.in_cell) else {
                return Err(content_err("<td> belongs in a table row"));
            };
            let Some(row) = f.table.rows.last_mut() else {
                return Err(content_err("<td> belongs in a table row"));
            };
            let colspan = span("colspan", &a.colspan)?;
            let rowspan = span("rowspan", &a.rowspan)?;
            f.align = text_align(&css).unwrap_or(f.around);
            row.cells.push(BuildCell {
                css,
                colspan,
                rowspan,
                blocks: Vec::new(),
            });
            f.in_cell = true;
        }
    }
    Ok(())
}

/// textAlign is the text-align of a style, none when it has none a
/// paragraph takes (a cell's tableCSS refuses that).
fn text_align(css: &str) -> Option<&'static str> {
    if !ascii::lower(css).contains("text-align") {
        return None;
    }
    let decls = docx_html::declarations(css).ok()?;
    let d = decls.iter().find(|d| d.name == "text-align")?;
    TEXT_ALIGNS.into_iter().find(|v| *v == d.value)
}

/// alignedCSS gives a paragraph in a cell of text-align align that
/// alignment, unless its own style gives one.
fn align_paragraph(a: &mut ParaAttrs, align: &str) {
    if !align.is_empty() && text_align(&a.css.v).is_none() {
        a.css = docx_html::some(format!("{};text-align:{align}", a.css.v));
    }
}

/// maxTableCells is the most cells the tables of one HTML may have as
/// tableCells counts them: a short HTML with large rowspans asks for the
/// square of its length.
const MAX_TABLE_CELLS: i64 = 1_000_000;

/// tableCells is the number of w:tc table t is written with, without its
/// nested tables': one for each row a cell covers.
fn table_cells(t: &Table) -> i64 {
    let rows = t.rows.iter().rev().zip(1..);
    rows.flat_map(|(row, left)| row.cells.iter().map(move |c| c.rowspan.min(left)))
        .sum()
}

/// span reads a colspan or rowspan: 1 when absent, else a count from 1 to
/// MaxGridColumns (a rowspan past the table's end stops at its last row).
pub(crate) fn span(name: &str, v: &Opt<String>) -> std::result::Result<i64, gostd::Error> {
    if !v.ok {
        return Ok(1);
    }
    let limit = if name == "colspan" {
        MAX_GRID_COLUMNS
    } else {
        MAX_ROWSPAN
    };
    match gostd::strconv::atoi(&v.v) {
        Ok(n) if (1..=limit).contains(&n) => Ok(n),
        _ => Err(content_err(format!(
            "{name} must be a whole number from 1 to {limit}"
        ))),
    }
}

/// maxRowspan bounds a rowspan as written (HTML's own limit).
pub(crate) const MAX_ROWSPAN: i64 = 65534;

/// checkPara refuses a paragraph open tag a new paragraph cannot carry.
pub(crate) fn check_para(a: &ParaAttrs) -> std::result::Result<(), gostd::Error> {
    if a.break_ins.ok || a.break_del.ok {
        return Err(content_err(
            "revision markup is not content: the engine records revisions",
        ));
    }
    if a.num.ok {
        return Err(content_err(
            "list markers are computed from the numbering part, never written",
        ));
    }
    if a.list.ok {
        if a.list.v.continuation {
            return Err(content_err(
                "a list item of several paragraphs cannot be written: give each paragraph its own <li>",
            ));
        }
        if a.list.v.level > 8 {
            return Err(content_err("DOCX lists support at most nine levels"));
        }
    }
    // read writes a heading's own style as its data-style (the class
    // here), which is the tag's and changes nothing.
    if a.tag != "p"
        && a.class.ok
        && a.class.v
            != style_of(&ParaAttrs {
                tag: a.tag.clone(),
                ..Default::default()
            })
    {
        let attr = a.style_attr().to_string();
        let msg = format!(
            "<{}> takes its style from the tag; {attr} is only for <p>",
            a.tag
        );
        return Err(AttributeError {
            attr,
            msg,
            source: String::new(),
        }
        .into());
    }
    Ok(())
}

/// checkAtom refuses content a new paragraph cannot carry; images only in
/// document HTML (create, which places them through Options.Image).
pub(crate) fn check_atom(a: &Atom, document: bool) -> std::result::Result<(), gostd::Error> {
    if a.ins.ok || a.del.ok || (a.kind == AtomKind::AtomChar && a.fmt_pending.ok) {
        return Err(content_err(
            "revision markup is not content: the engine records revisions",
        ));
    }
    match a.kind {
        AtomKind::AtomImage if !document => Err(unsupported("img")),
        AtomKind::AtomMilestone => Err(unsupported("comment-start")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use docx_html::TableAttrs;

    /// Items of a script: "p" opens a paragraph, "/p" closes it, "=x" is
    /// text, any other word a table token.
    fn items(script: &str) -> Vec<Item> {
        script
            .split(' ')
            .map(|w| match w {
                "p" => Item {
                    kind: ItemKind::ItemParaOpen,
                    para: Some(Rc::new(ParaAttrs {
                        tag: "p".into(),
                        ..Default::default()
                    })),
                    ..Default::default()
                },
                "/p" => Item {
                    kind: ItemKind::ItemParaClose,
                    ..Default::default()
                },
                _ => match w.strip_prefix('=') {
                    Some(t) => Item {
                        kind: ItemKind::ItemAtom,
                        atom: Atom {
                            text: t.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    None => Item {
                        kind: ItemKind::ItemStruct,
                        struct_: w.into(),
                        table: Some(Rc::new(TableAttrs::default())),
                        ..Default::default()
                    },
                },
            })
            .collect()
    }

    /// Blocks as "x" for a paragraph's text and "[a|b/c]" for a table.
    fn shown(blocks: &[Block]) -> String {
        let one = |b: &Block| match &b.table {
            Some(t) => {
                let rows: Vec<_> = t
                    .rows
                    .iter()
                    .map(|r| {
                        r.cells
                            .iter()
                            .map(|c| shown(&c.blocks))
                            .collect::<Vec<_>>()
                            .join("|")
                    })
                    .collect();
                format!("[{}]", rows.join("/"))
            }
            None => b
                .para
                .iter()
                .flat_map(|p| &p.atoms)
                .map(|a| a.text.as_str())
                .collect(),
        };
        blocks.iter().map(one).collect::<Vec<_>>().join(",")
    }

    #[test]
    fn nesting() {
        let nested = "p =a /p table tr td p =b =c /p table tr td /td /tr /table p =d /p /td td /td /tr tr td /td /tr /table p =e /p";
        assert_eq!(shown(&blocks(&items(nested)).unwrap()), "a,[bc,[],d|/],e");
    }

    #[test]
    fn refusals() {
        for (script, want) in [
            ("table /table", "a table needs at least one row"),
            ("table tr /tr", "a table row needs at least one cell"),
            ("table /tr", "a table row needs at least one cell"),
            ("table tr table", "a table inside a table goes in a cell"),
            ("table tr p", "a paragraph inside a table goes in a cell"),
            ("table td", "<td> belongs in a table row"),
            ("tr", "<tr> belongs in a table"),
            ("/tr", "</tr> closes no row"),
            ("/td", "</td> closes no cell"),
            ("table tr td /table", "</table> closes no table"),
            ("table tr td /td /tr", "<table>: not supported here yet"),
            ("=x", "content outside a paragraph"),
            ("p =x /p =y", "content outside a paragraph"),
        ] {
            let err = blocks(&items(script)).err().unwrap();
            assert_eq!(err.to_string(), want, "{script}");
            assert!(err.is(&err_content()));
        }
        assert_eq!(
            paragraphs(&items("table")).err().unwrap().to_string(),
            "<table>: not supported here yet"
        );
    }

    #[test]
    fn spans() {
        let v = |s: &str| Opt {
            v: s.to_string(),
            ok: true,
        };
        assert_eq!(span("colspan", &Opt::default()).unwrap(), 1);
        assert_eq!(span("colspan", &v("63")).unwrap(), 63);
        assert_eq!(span("rowspan", &v("65534")).unwrap(), 65534);
        for (name, s, limit) in [
            ("colspan", "64", 63),
            ("colspan", "0", 63),
            ("rowspan", "65535", 65534),
            ("rowspan", "x", 65534),
        ] {
            assert_eq!(
                span(name, &v(s)).err().unwrap().to_string(),
                format!("{name} must be a whole number from 1 to {limit}")
            );
        }
    }

    /// The tables of one HTML have at most MAX_TABLE_CELLS cells together,
    /// where a cell counts once for each row it covers.
    #[test]
    fn table_cell_limit() {
        // rows rows of one cell spanning to the end: rows*(rows+1)/2 cells.
        let tables = |sizes: &[usize]| {
            let mut out = Vec::new();
            for &rows in sizes {
                out.extend(items("table"));
                for _ in 0..rows {
                    let mut row = items("tr td /td /tr");
                    row[1].table = Some(Rc::new(TableAttrs {
                        rowspan: Opt {
                            v: "65534".into(),
                            ok: true,
                        },
                        ..Default::default()
                    }));
                    out.extend(row);
                }
                out.extend(items("/table"));
            }
            out
        };
        assert_eq!(blocks(&tables(&[1000, 900])).unwrap().len(), 2); // 905950
        for sizes in [&[1414][..], &[1000, 1000]] {
            let err = blocks(&tables(sizes)).err().unwrap();
            assert_eq!(
                err.to_string(),
                "the tables have more than 1000000 cells, counting a cell in every row its rowspan covers"
            );
            assert!(err.is(&err_content()));
        }
    }
}
