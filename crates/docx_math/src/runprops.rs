use crate::*;
use std::collections::HashMap;

// Run formatting is not part of the LaTeX surface: LaTeX carries the
// semantic styles (\mathrm, \mathbf, \boldsymbol, the alphabets), not a
// run's w:rPr (font, size, kerning, colour, language). An edit that
// replaces an equation gives the new runs the replaced equation's run
// formatting instead, so a replacement does not visibly change them:
// RunProperties picks it and LaTeXToOMMLWith applies it.

/// Options are LaTeXToOMMLWith's settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Options {
    /// RunProperties is one w:rPr element, written with the w prefix, that
    /// every m:r of the output carries after its m:rPr; "" for none. The
    /// output root then declares xmlns:w as well as xmlns:m.
    pub run_properties: String,
}

gostd::sentinel! {
    /// errRunProperties is returned for Options.RunProperties that is not one
    /// w:rPr element with the w prefix.
    pub(crate) fn err_run_properties = "run properties must be one w:rPr element with the w prefix"
}

/// LaTeXToOMMLWith is LaTeXToOMML with options.
pub fn la_te_x_to_omml_with(latex: &str, display: bool, opt: &Options) -> gostd::Result<String> {
    let omml = la_te_x_to_omml(latex, display)?;
    let rpr = &opt.run_properties;
    if rpr.is_empty() {
        return Ok(omml);
    }
    let doc = ooxml_tree::parse(format!("<w:x xmlns:w=\"{WORD_NS}\">{rpr}</w:x>").as_bytes())
        .map_err(|err| gostd::errorf!(wrap err_run_properties(), err; "{}: {}", err_run_properties(), err))?;
    let kids = doc.root().map(|r| r.children()).unwrap_or_default();
    match kids[..] {
        [k] if k.is(WORD_NS, "rPr") && k.prefix() == "w" => Ok(with_run_properties(&omml, rpr)),
        _ => Err(err_run_properties()),
    }
}

/// withRunProperties puts rpr in every m:r of OMML this package wrote
/// (each run is "<m:r>", an optional m:rPr, then m:t; text never holds
/// "<"), and declares the w prefix on the root.
pub(crate) fn with_run_properties(omml: &str, rpr: &str) -> String {
    const RUN: &str = "<m:r>";
    const END: &str = "</m:rPr>";
    let mut b = String::with_capacity(omml.len());
    let mut rest = omml;
    if let Some(i) = rest.find("xmlns:m=\"") {
        b.push_str(&rest[..i]);
        b.push_str(&format!("xmlns:w=\"{WORD_NS}\" "));
        rest = &rest[i..];
    }
    while let Some(i) = rest.find(RUN) {
        let mut i = i + RUN.len();
        if rest[i..].starts_with("<m:rPr>") {
            i += rest[i..].find(END).map_or(0, |e| e + END.len());
        }
        b.push_str(&rest[..i]);
        b.push_str(rpr);
        rest = &rest[i..];
    }
    b.push_str(rest);
    b
}

/// RunProperties returns the run formatting an equation's runs share most:
/// the raw w:rPr (w prefix) that the most m:r elements of eq carry, the
/// first such in document order on a tie, or "" when no run has one. A
/// replacement equation's runs take it (Options.RunProperties).
pub fn run_properties(eq: ooxml_tree::Node) -> String {
    // Each distinct w:rPr with its count and the order it was first seen in.
    let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
    eq.walk(&mut |n| {
        if is_elem(n, "r") && in_math(n) {
            for c in n.elements_seq() {
                if c.is(WORD_NS, "rPr") && c.prefix() == "w" {
                    let order = counts.len();
                    counts
                        .entry(gostd::unicode::utf8::lossy(&c.raw()))
                        .or_insert((0, order))
                        .0 += 1;
                }
            }
        }
        true
    });
    counts
        .into_iter()
        .max_by_key(|(_, (count, order))| (*count, std::cmp::Reverse(*order)))
        .map(|(s, _)| s)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMBRIA: &str = r#"<w:rPr><w:rFonts w:ascii="Cambria Math" w:hAnsi="Cambria Math"/><w:sz w:val="28"/></w:rPr>"#;

    fn root(s: &str) -> ooxml_tree::Node {
        ooxml_tree::parse(s.as_bytes())
            .expect("well-formed XML")
            .root()
            .expect("a root")
    }

    #[test]
    fn placed_after_the_math_properties() {
        assert_eq!(
            with_run_properties(
                r#"<m:oMath xmlns:m="u"><m:r><m:rPr><m:nor/></m:rPr><m:t>a</m:t></m:r><m:r><m:t>b</m:t></m:r></m:oMath>"#,
                "<P/>"
            ),
            format!(
                r#"<m:oMath xmlns:w="{WORD_NS}" xmlns:m="u"><m:r><m:rPr><m:nor/></m:rPr><P/><m:t>a</m:t></m:r><m:r><P/><m:t>b</m:t></m:r></m:oMath>"#
            )
        );
    }

    #[test]
    fn most_common_run_properties() {
        let src = format!(
            r#"<m:oMath xmlns:m="{OMMLNS}" xmlns:w="{WORD_NS}"><m:r><w:rPr><w:color w:val="FF0000"/></w:rPr><m:t>a</m:t></m:r><m:f><m:num><m:r>{CAMBRIA}<m:t>b</m:t></m:r></m:num><m:den><m:r><m:rPr><m:sty m:val="p"/></m:rPr>{CAMBRIA}<m:t>c</m:t></m:r></m:den></m:f></m:oMath>"#
        );
        let rpr = run_properties(root(&src));
        assert_eq!(rpr, CAMBRIA);
        assert_eq!(
            run_properties(root(&format!(
                r#"<m:oMath xmlns:m="{OMMLNS}"><m:r><m:t>x</m:t></m:r></m:oMath>"#
            ))),
            ""
        );
        for (latex, display) in [
            (r"\mathrm{d}x + \frac{a}{b}", false),
            (r"\mathrm{d}x + \frac{a}{b} \\ y", true),
        ] {
            let omml = la_te_x_to_omml_with(
                latex,
                display,
                &Options {
                    run_properties: rpr.clone(),
                },
            )
            .unwrap();
            assert_eq!(omml.matches("<m:r>").count(), omml.matches(CAMBRIA).count());
            let (got, _, losses) = omml_to_la_te_x(root(&omml));
            let (want, _, _) = omml_to_la_te_x(root(&la_te_x_to_omml(latex, display).unwrap()));
            assert_eq!(got, want);
            assert!(
                losses.iter().all(|l| l.kind == LOSS_FORMATTING),
                "{losses:?}"
            );
        }
    }

    #[test]
    fn refusals() {
        for bad in [
            "<w:b/>",
            "<x:rPr xmlns:x=\"urn:x\"/>",
            "<w:rPr/><w:rPr/>",
            "<w:rPr>",
            "text",
        ] {
            let err = la_te_x_to_omml_with(
                "x",
                false,
                &Options {
                    run_properties: bad.into(),
                },
            )
            .unwrap_err();
            assert!(err.is(&err_run_properties()), "{bad:?}: {err}");
        }
        let err = la_te_x_to_omml_with(
            r"\bogus",
            false,
            &Options {
                run_properties: CAMBRIA.into(),
            },
        )
        .unwrap_err();
        assert!(err.is(&err_invalid_la_te_x()), "{err}");
        assert!(
            !la_te_x_to_omml_with("x", false, &Options::default())
                .unwrap()
                .contains("xmlns:w")
        );
    }
}
