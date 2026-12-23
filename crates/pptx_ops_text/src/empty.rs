use crate::*;

/// Empty reports whether html, in the text grammar, is a text body of one
/// empty paragraph with no properties: what "" means to text.set and
/// what an empty body (or one empty paragraph) reads as.
pub fn empty(html: &str) -> std::result::Result<bool, gostd::Error> {
    let b = parse(html)?;
    Ok(key(&b)
        == key(&Body {
            paras: vec![Para {
                lvl: 1,
                ..Default::default()
            }],
        }))
}
