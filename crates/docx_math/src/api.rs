use crate::*;

/// OMMLToLaTeX writes an m:oMath or m:oMathPara element in the grammar's
/// canonical LaTeX (without $ delimiters). display is true for an
/// m:oMathPara, whose m:oMath elements are the lines, separated by \\.
/// losses lists what the element holds that the grammar cannot carry; it
/// is empty when the conversion is lossless.
pub fn omml_to_la_te_x(n: impl Into<Option<ooxml_tree::Node>>) -> (String, bool, Vec<Loss>) {
    let mut rd = Reader::default();
    let eq = rd.read_equation(n.into());
    (write_equation(&eq), eq.display, rd.report())
}

/// LaTeXToOMML compiles LaTeX in the grammar (without $ delimiters) to
/// Office Math: an m:oMathPara with one m:oMath per line when display is
/// set, otherwise an m:oMath, declaring xmlns:m. Malformed LaTeX and
/// unknown commands are errors wrapping ErrInvalidLaTeX.
pub fn la_te_x_to_omml(latex: &str, display: bool) -> gostd::Result<String> {
    Ok(write_omml(&parse_equation(latex, display)?))
}

/// CanonicalLaTeX parses LaTeX in the grammar and writes it back in the
/// canonical form OMMLToLaTeX writes.
pub fn canonical_la_te_x(latex: &str, display: bool) -> gostd::Result<String> {
    Ok(write_equation(&parse_equation(latex, display)?))
}

gostd::sentinel! {
    /// errDelimiters is returned for text that is not one delimited equation.
    pub(crate) fn err_delimiters = "an equation is $...$ or \\(...\\) inline, or $$...$$ or \\[...\\] display"
}

/// SplitDelimiters removes the math delimiters around an equation:
/// $...$ and \(...\) are inline, $$...$$ and \[...\] display.
pub fn split_delimiters(s: &str) -> gostd::Result<(String, bool)> {
    let t = gostd::strings::trim_space(s);
    for (open, close, display) in [
        ("$$", "$$", true),
        ("\\[", "\\]", true),
        ("\\(", "\\)", false),
        ("$", "$", false),
    ] {
        // The suffix is looked for after the prefix: the two never overlap.
        if let Some(body) = t.strip_prefix(open).and_then(|r| r.strip_suffix(close)) {
            if open == "$" && body.replace("\\$", "").contains('$') {
                break;
            }
            return Ok((body.to_string(), display));
        }
    }
    Err(err_delimiters())
}

/// Delimit wraps LaTeX in $...$ (inline) or $$...$$ (display).
pub fn delimit(latex: &str, display: bool) -> String {
    if display {
        format!("$${latex}$$")
    } else {
        format!("${latex}$")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimiters() {
        for (s, latex, display) in [
            ("$x$", "x", false),
            ("$$x$$", "x", true),
            (r"\(x\)", "x", false),
            (r"\[x\]", "x", true),
            (r" $a\$b$ ", r"a\$b", false),
            ("$$", "", false),
        ] {
            assert_eq!(
                split_delimiters(s).unwrap(),
                (latex.to_string(), display),
                "{s}"
            );
        }
        for s in ["x", "$x", "$a$b$", "$", "$$$"] {
            assert!(split_delimiters(s).is_err(), "{s}");
        }
        assert_eq!(
            (delimit("x", false), delimit("x", true)),
            ("$x$".to_string(), "$$x$$".to_string())
        );
    }
}
