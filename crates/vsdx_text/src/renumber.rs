use crate::*;

/// Renumber returns b and f with the Character and Paragraph rows
/// numbered as Visio writes them: in text order from 0, a new row
/// where the format changes from the run (or paragraph) before, so
/// each row covers one contiguous stretch and no row is used twice.
/// A run before any cp marker (CP -1) and a paragraph before any pp
/// marker (PP -1) take row 0, as Visio reads them.
///
/// LibreOffice's Visio import (libvisio VSDXMLParserBase::readText)
/// applies a shape's rows by character counts in row order, not by the
/// markers, so a row used for two stretches, or rows out of order in
/// the text, put formatting on the wrong characters; every Visio-
/// authored text of the corpus is numbered this way
/// (docs/vsdx-design.md, Text runs). Field and break runs are runs
/// like any other. b is not changed; the returned body shares no
/// slices with it.
pub fn renumber(b: &Body, f: &Formats) -> (Body, Formats) {
    let mut out = Body {
        terminated: b.terminated,
        paras: Vec::with_capacity(b.paras.len()),
    };
    let mut nf = Formats::default();
    let (mut next_cp, mut next_pp) = (0, 0);
    let mut last_char = CharFormat::default();
    let mut last_para = ParaFormat::default();
    for (i, p) in b.paras.iter().enumerate() {
        let pf = para_format(f, p.pp);
        if i == 0 || pf != last_para {
            nf.para.insert(next_pp, pf.clone());
            next_pp += 1;
            last_para = pf;
        }
        let mut np = Para {
            pp: next_pp - 1,
            runs: Vec::with_capacity(p.runs.len()),
        };
        for r in &p.runs {
            let cf = char_format(f, r.cp);
            if next_cp == 0 || cf != last_char {
                nf.char.insert(next_cp, cf.clone());
                next_cp += 1;
                last_char = cf;
            }
            np.runs.push(Run {
                cp: next_cp - 1,
                ..r.clone()
            });
        }
        out.paras.push(np);
    }
    (out, nf)
}
