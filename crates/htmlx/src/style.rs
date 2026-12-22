use gostd::{Result, errorf, strings, unicode};
use std::collections::BTreeMap;

/// StyleDecl is one CSS declaration.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StyleDecl {
    pub name: String,
    pub value: String,
}

/// StyleDecls parses an inline style into declarations sorted by property
/// name (a later duplicate replaces an earlier one). Names are lowercased;
/// values may not hold control characters, < > { }, url( or !; "unset"
/// values are dropped.
pub fn style_decls(css: &str) -> Result<Vec<StyleDecl>> {
    let mut m = BTreeMap::new();
    for part in css.split(';') {
        let part = strings::trim_space(part);
        if part.is_empty() {
            continue;
        }
        let Some((name, value)) = part.split_once(':') else {
            return Err(errorf!("CSS declarations require property: value"));
        };
        let name = ascii::lower(strings::trim_space(name));
        let value = strings::trim_space(value);
        if value.is_empty()
            || value.contains(|r| unicode::is_control(r) || matches!(r, '<' | '>' | '{' | '}'))
            || ascii::lower(value).contains("url(")
            || value.contains('!')
        {
            return Err(errorf!("unsupported CSS value"));
        }
        if ascii::equal_fold(value, "unset") {
            continue;
        }
        m.insert(name, value.to_string());
    }
    Ok(m.into_iter()
        .map(|(name, value)| StyleDecl { name, value })
        .collect())
}
