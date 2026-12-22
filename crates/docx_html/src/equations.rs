use crate::*;
use std::rc::Rc;

/// OMMLNamespace is the Office Math namespace.
pub const OMML_NAMESPACE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

/// mergeBlockEquations joins each run of block equations in a paragraph
/// that are separated only by whitespace into one equation: one
/// m:oMathPara holding every m:oMath of the run, in order, rather than one
/// oMathPara per equation with whitespace runs between them. The merged
/// LaTeX is the parts joined by \\, the form a single display equation of
/// several lines takes in LaTeX (which the converter compiles to one
/// m:oMathPara of several m:oMath), so the merged LaTeX and OMML agree. Equations merge only when they carry the same revision wrapping;
/// the whitespace between them is dropped.
pub(crate) fn merge_block_equations(mut items: Vec<Item>) -> gostd::Result<Vec<Item>> {
    if !items.iter().any(is_block_equation) {
        return Ok(items);
    }
    let mut out = Vec::with_capacity(items.len());
    let mut i = 0;
    while i < items.len() {
        let it = std::mem::take(&mut items[i]);
        i += 1;
        if !is_block_equation(&it) {
            out.push(it);
            continue;
        }
        let mut run = vec![it.atom];
        let mut k = i;
        while k < items.len() {
            let next = &mut items[k];
            k += 1;
            if is_block_equation(next) && next.atom.ins == run[0].ins && next.atom.del == run[0].del
            {
                run.push(std::mem::take(next).atom);
                i = k;
            } else if !is_whitespace_char(next) {
                break;
            }
        }
        let atom = if run.len() == 1 {
            run.swap_remove(0)
        } else {
            merge_o_math_paras(run)?
        };
        out.push(Item {
            kind: ItemKind::ItemAtom,
            atom,
            ..Item::default()
        });
    }
    Ok(out)
}

/// isBlockEquation reports whether it is a displayed equation atom.
pub(crate) fn is_block_equation(it: &Item) -> bool {
    it.kind == ItemKind::ItemAtom
        && it.atom.kind == AtomKind::AtomEquation
        && it.atom.atom_object.as_ref().is_some_and(|o| o.display)
}

/// isWhitespaceChar reports whether it is a whitespace character atom.
pub(crate) fn is_whitespace_char(it: &Item) -> bool {
    it.kind == ItemKind::ItemAtom
        && it.atom.kind == AtomKind::AtomChar
        && it.atom.text.chars().all(is_space)
}

gostd::sentinel! {
    pub(crate) fn err_block_omml = "equation converter returned a block equation that is not one m:oMathPara of m:oMath elements"
}

/// mergeOMathParas concatenates the m:oMath children of each block
/// equation's m:oMathPara under one new m:oMathPara.
pub(crate) fn merge_o_math_paras(run: Vec<Atom>) -> gostd::Result<Atom> {
    let mut omml = format!("<m:oMathPara xmlns:m=\"{OMML_NAMESPACE}\">");
    let mut latex = String::new();
    for (i, a) in run.iter().enumerate() {
        let part = a.atom_object.as_ref().map_or("", |o| o.omml.as_str());
        let root = ooxml_tree::parse(part.as_bytes())
            .ok()
            .and_then(|doc| doc.root())
            .ok_or_else(err_block_omml)?;
        if !root.is(OMML_NAMESPACE, "oMathPara") || root.prefix() != "m" {
            return Err(err_block_omml());
        }
        for c in root.elements_seq() {
            if !c.is(OMML_NAMESPACE, "oMath") || c.prefix() != "m" {
                return Err(err_block_omml());
            }
            omml.push_str(c.raw_string());
        }
        if i > 0 {
            latex.push_str(r" \\ ");
        }
        latex.push_str(&a.text);
    }
    omml.push_str("</m:oMathPara>");
    let mut merged = run.into_iter().next().unwrap_or_default();
    // Its own copy where it is shared: the parts' stay as they were.
    Rc::make_mut(merged.atom_object.get_or_insert_default()).omml = omml;
    merged.text = latex;
    Ok(merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Converts LaTeX to the shape the converter writes: a namespaced
    /// m:oMath, wrapped in m:oMathPara for a block equation.
    fn stub(latex: &str, block: bool) -> gostd::Result<String> {
        let run = format!("<m:r><m:t>{}</m:t></m:r></m:oMath>", escape_text(latex));
        Ok(if block {
            format!("<m:oMathPara xmlns:m=\"{OMML_NAMESPACE}\"><m:oMath>{run}</m:oMathPara>")
        } else {
            format!("<m:oMath xmlns:m=\"{OMML_NAMESPACE}\">{run}")
        })
    }

    fn equations(items: &[Item]) -> Vec<&Atom> {
        items
            .iter()
            .map(|it| &it.atom)
            .filter(|a| a.kind == AtomKind::AtomEquation)
            .collect()
    }

    fn omml(a: &Atom) -> &str {
        &a.atom_object.as_ref().expect("an equation's object").omml
    }

    #[test]
    fn consecutive_block_equations_share_one_o_math_para() {
        let items = parse_fragment(
            "<p>\n<equation display=\"block\">a</equation> \n <equation display=\"block\">b</equation><equation display=\"block\">c</equation> x <equation display=\"block\">d</equation></p>",
            Some(&stub),
        )
        .expect("parses");
        let texts: Vec<&str> = items
            .iter()
            .filter(|it| it.kind == ItemKind::ItemAtom)
            .map(|it| it.atom.text.as_str())
            .collect();
        assert_eq!(texts, [" ", r"a \\ b \\ c", " x ", "d"]);
        let eqs = equations(&items);
        let part = |t: &str| format!("<m:oMath><m:r><m:t>{t}</m:t></m:r></m:oMath>");
        assert_eq!(
            omml(eqs[0]),
            format!(
                "<m:oMathPara xmlns:m=\"{OMML_NAMESPACE}\">{}{}{}</m:oMathPara>",
                part("a"),
                part("b"),
                part("c")
            )
        );
        assert_eq!(omml(eqs[1]), stub("d", true).expect("converts"));
    }

    #[test]
    fn block_equations_merge_only_like_wrapped() {
        let items = parse_fragment(
            r#"<p><equation display="block">a</equation><ins><equation display="block">b</equation></ins><equation display="inline">c</equation><equation display="block">d</equation></p>"#,
            Some(&stub),
        )
        .expect("parses");
        assert_eq!(equations(&items).len(), 4);
    }

    #[test]
    fn block_equation_merge_checks_omml() {
        let bad = |_: &str, _: bool| Ok("<x/>".to_string());
        let err = parse_fragment(
            r#"<p><equation display="block">a</equation><equation display="block">b</equation></p>"#,
            Some(&bad),
        );
        assert!(err.err().expect("refused").is(&err_block_omml()));
    }
}
