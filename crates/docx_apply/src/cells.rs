use crate::*;
use docx_model::is_w;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// The cells of a changed table that need no comparison. A table is one
// block, so a change of one cell makes every paragraph of the table a
// candidate (candidates), which both renders then hold. The render of a
// cell is a function of the cell alone, beyond what narrow.rs lists as
// reaching across the document: PartCtx::render_table gives a cell's
// blocks to render_block_list with nothing of the table, and whether it
// shows the cell at all (hidden_cells) follows from the rows and the
// cells' properties. So the paragraphs of a cell read the same on both
// sides when
//
//   - the table is the same outside its cells, and each cell's properties
//     are (TableFacts::frame);
//   - the cell has the same bytes and addresses on both sides;
//   - none of its paragraphs is numbered.
//
// The other cells are rendered without these. One thing still spans the
// table: the front end reads the markup of the whole, and when it refuses
// it, every paragraph is judged by its bytes (shown_elements). It may
// refuse for the sake of a cell left out here, so narrow_changes takes
// this comparison only when the two ways of judging agree.

/// CellFact is one cell of a table: the hash of its addresses and bytes
/// (paraIds left out), and the addresses.
struct CellFact {
    node: Node,
    key: Sum,
    addrs: Vec<String>,
}

/// TableFacts are a table's cells, in the order the render has them, and
/// the hash of the rest of it.
struct TableFacts {
    frame: Sum,
    cells: Vec<CellFact>,
}

/// table_facts reads the TableFacts of table t of d.
fn table_facts(d: &docx_model::Document, index: &docx_model::ParaIDIndex, t: Node) -> TableFacts {
    let rows = docx_view::table_cells(t);
    let at: HashMap<Node, usize> = rows.iter().flatten().enumerate().map(|(i, c)| (*c, i)).collect();
    let mut frame = ReadHash::new();
    write_outside(&mut frame, t, &at);
    let mut cells = Vec::with_capacity(at.len());
    for row in rows {
        frame.write(format!("\0row {}", row.len()).as_bytes());
        for node in row {
            frame.write(b"\0cell");
            if let Some(properties) = docx_model::child_w(node, "tcPr") {
                frame.write(node_text(d.xml.doc, properties).as_bytes());
            }
            let mut addrs = Vec::new();
            node.walk(&mut |n| {
                if is_w(n, "p") {
                    addrs.extend(index.ids.get(&n).map(|id| id.id.clone()));
                }
                true
            });
            let mut h = ReadHash::new();
            for a in &addrs {
                h.write(a.as_bytes());
                h.write(&[0]);
            }
            write_xml_text(&mut h, &node_text(d.xml.doc, node), &mut |_| {});
            cells.push(CellFact { node, key: h.sum(), addrs });
        }
    }
    TableFacts { frame: frame.sum(), cells }
}

/// SameCells are the cells of both documents whose paragraphs read the
/// same, and the candidates that are in none of them.
pub(crate) struct SameCells {
    pub(crate) cells: HashSet<Node>,
    pub(crate) cand: HashSet<String>,
}

/// same_cells finds the cells of the changed tables of in_ and out that
/// need no comparison (the rules at the top of this file), or None when
/// there are none. cand are the candidates.
pub(crate) fn same_cells(in_: &Rc<docx_model::Document>, out: &Rc<docx_model::Document>, before: &DocFacts, after: &DocFacts, cand: &HashSet<String>) -> Option<SameCells> {
    let n = before.blocks.len();
    if n != after.blocks.len() {
        return None; // no telling which table was which
    }
    let changed = [changed_blocks(before, after), changed_blocks(after, before)];
    let blocks = [docx_view::body_blocks(in_), docx_view::body_blocks(out)];
    let mut same = SameCells { cells: HashSet::new(), cand: cand.clone() };
    for i in (0..n).filter(|&i| changed.iter().all(|c| c[i]) && blocks.iter().all(|b| is_w(b[i], "tbl"))) {
        let b = table_facts(in_, &in_.para_ids(), blocks[0][i]);
        let a = table_facts(out, &out.para_ids(), blocks[1][i]);
        if b.frame != a.frame {
            continue;
        }
        let numbered: HashSet<&String> = before.blocks[i].numbered.iter().chain(&after.blocks[i].numbered).collect();
        for (b, a) in b.cells.iter().zip(&a.cells) {
            if b.key == a.key && !b.addrs.iter().any(|id| numbered.contains(id)) {
                same.cells.extend([b.node, a.node]);
                for id in &b.addrs {
                    same.cand.remove(id);
                }
            }
        }
    }
    (!same.cells.is_empty()).then_some(same)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// open is the document whose body holds content, and its facts.
    fn open(content: &str) -> (Rc<docx_model::Document>, DocFacts) {
        let main = format!(
            r#"<w:document xmlns:w="{}" xmlns:w14="{}"><w:body>{content}</w:body></w:document>"#,
            docx_model::NSW,
            docx_model::NSW14
        );
        let rels = format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{}" Target="word/document.xml"/></Relationships>"#,
            ooxml_ctypes::REL_OFFICE_DOCUMENT
        );
        let zip = opc::build_zip_of([("_rels/.rels", rels.as_bytes()), ("word/document.xml", main.as_bytes())]).unwrap();
        let d = docx_model::open_document(&zip).unwrap();
        let facts = read_facts(&d);
        (d, facts)
    }

    /// p is a paragraph with address id, properties and text.
    fn p(id: u32, properties: &str, text: &str) -> String {
        format!(r#"<w:p w14:paraId="{id:08X}"><w:pPr>{properties}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
    }

    /// table is a table of rows of cells, each its properties and content.
    fn table(rows: &[&[(&str, String)]]) -> String {
        let cell = |(properties, content): &(&str, String)| format!("<w:tc><w:tcPr>{properties}</w:tcPr>{content}</w:tc>");
        let row = |cells: &&[(&str, String)]| format!("<w:tr>{}</w:tr>", cells.iter().map(cell).collect::<String>());
        format!("<w:tbl><w:tblPr/>{}</w:tbl>", rows.iter().map(row).collect::<String>())
    }

    /// judged compares two bodies without the same cells, with them and by
    /// the full comparison, demands one answer, and returns the changed
    /// addresses and whether the comparison without them gave it.
    fn judged(before: &str, after: &str) -> (Vec<String>, bool) {
        let ((b, bf), (a, af)) = (open(before), open(after));
        let opt = docx_view::Options::default();
        let (cand, _) = candidates(&bf, &af).unwrap();
        let few = same_cells(&b, &a, &bf, &af, &cand).and_then(|s| compare_candidates(&b, &a, &bf, &af, &s.cand, &s.cells, &opt).unwrap());
        let used = few.is_some();
        let all = compare_candidates(&b, &a, &bf, &af, &cand, &HashSet::new(), &opt).unwrap();
        let found = narrow_changes(&b, &a, &bf, &af, &cand, &opt).unwrap();
        let (paras, rendered) = paragraphs_by_id(&a, &opt).unwrap();
        let (changed, deleted) = paragraph_changes(&paragraphs_by_id(&b, &opt).unwrap().0, &paras);
        let markup = docx_view::affected_markup_of(&rendered, &a, &changed);
        for n in few.into_iter().chain(all).chain(found) {
            assert_eq!((&n.changed, &n.deleted), (&changed, &deleted), "{after}");
            assert_eq!(docx_view::affected_markup_of(&n.rendered, &a, &changed), markup, "{after}");
        }
        (changed, used)
    }

    /// grid is a table of four cells whose first says text and whose last
    /// holds other, between two paragraphs.
    fn grid(text: &str, properties: &str, other: &str) -> String {
        let rows = table(&[
            &[(properties, p(1, "", text)), ("", p(2, "", "b"))],
            &[("<w:vMerge/>", p(3, "", "c") + &p(4, "", "d")), ("", other.to_string())],
        ]);
        p(8, "", "above") + &rows + &p(9, "", "below")
    }

    #[test]
    fn only_a_changed_cell_is_compared() {
        let last = p(5, "", "e");
        let got = judged(&grid("a", "", &last), &grid("x", "", &last));
        assert_eq!(got, (vec!["00000001".to_string()], true));
        // The paragraph beside the table is judged as it was.
        let got = judged(&grid("a", "", &last), &grid("a", "", &last).replace("above", "over"));
        assert_eq!(got, (vec!["00000008".to_string()], true));
        // A table in the changed cell, and one in a cell left out.
        let nested = table(&[&[("", p(6, "", "in")), ("", p(7, "", "side"))]]) + &p(5, "", "e");
        assert_eq!(judged(&grid("a", "", &nested), &grid("x", "", &nested)).0, ["00000001"]);
        let got = judged(&grid("a", "", &nested), &grid("a", "", &nested.replace("side", "out")));
        assert_eq!(got, (vec!["00000007".to_string()], true));
    }

    #[test]
    fn a_change_of_the_table_compares_all_of_it() {
        let last = p(5, "", "e");
        // The merge hides the cell below, whose own bytes are the same.
        let got = judged(&grid("a", "", &last), &grid("a", r#"<w:vMerge w:val="restart"/>"#, &last));
        assert!(!got.1 && got.0.contains(&"00000003".to_string()), "{got:?}");
        // So does a row more.
        let more = grid("a", "", &last).replace("</w:tbl>", &format!("<w:tr><w:tc>{}</w:tc></w:tr></w:tbl>", p(6, "", "f")));
        assert_eq!(judged(&grid("a", "", &last), &more), (vec!["00000006".to_string()], false));
    }

    #[test]
    fn a_text_box_shows_the_whole_table() {
        let text_box = |text: &str| {
            // The paragraph that holds the box shows a change too.
            format!(r#"<w:p w14:paraId="0000000A"><w:r><w:t>{text}</w:t><w:pict><w:txbxContent>{}</w:txbxContent></w:pict></w:r></w:p>"#, p(6, "", text))
        };
        let got = judged(&grid("a", "", &text_box("in")), &grid("a", "", &text_box("out")));
        assert!(got.0.contains(&"00000006".to_string()) && !got.1, "{got:?}");
    }

    #[test]
    fn a_cell_the_front_end_refuses() {
        // Tables nested past the depth the HTML front end takes: the whole
        // table is judged by bytes, and an attribute read does not show is
        // a change.
        let bad = (0..40).fold(p(5, "", "e"), |content, _| table(&[&[("", content)]]));
        let marked = grid("a", "", &bad).replace(r#"w14:paraId="00000001""#, r#"w14:paraId="00000001" w:rsidR="00AB""#);
        assert_eq!(judged(&grid("a", "", &bad), &marked), (vec!["00000001".to_string()], false));
        assert_eq!(judged(&grid("a", "", &bad), &grid("x", "", &bad)), (vec!["00000001".to_string()], true));
    }

    #[test]
    fn numbered_paragraphs_are_compared() {
        let item = |id, text| p(id, r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#, text);
        let got = judged(&grid("a", "", &item(5, "one")), &grid("x", "", &item(5, "one")));
        assert_eq!(got.0, ["00000001"]);
    }
}
