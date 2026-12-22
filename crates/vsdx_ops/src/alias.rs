use std::collections::BTreeMap;

/// ResolveAlias resolves raw to the address it names, replacing a
/// leading $name with the address an earlier operation bound to name
/// and keeping what follows it: the suffix the named address takes
/// ($r/prop:Cost, $r/field:1, $p/s5, $p/layer:Name). A raw that is no
/// alias is kept. A $name no earlier operation defined is not_found
/// at field, naming the alias ($undefined), not the whole raw.
pub fn resolve_alias(
    raw: &str,
    aliases: &BTreeMap<String, String>,
    field: &str,
) -> std::result::Result<String, gostd::Error> {
    if !raw.starts_with('$') {
        return Ok(raw.to_string());
    }
    let Some((name, suffix)) = split_alias(raw) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, field, "alias {raw} is not defined").into());
    };
    match aliases.get(name) {
        Some(hit) => Ok(format!("{hit}{suffix}")),
        None => Err(cli::err!(cli::CODE_NOT_FOUND, field, "alias ${name} is not defined").into()),
    }
}

/// splitAlias splits an alias address into its name and the suffix
/// that follows it ("" for a bare $name). It reports false when s is
/// no alias: it does not start with $, or its name is not a valid
/// alias name.
pub(crate) fn split_alias(s: &str) -> Option<(&str, &str)> {
    let rest = s.strip_prefix('$')?;
    let i = rest.bytes().take_while(|&c| alias_char(c)).count();
    let (name, suffix) = rest.split_at(i);
    cli::valid_alias(name).then_some((name, suffix))
}

/// aliasChar reports whether c may appear in an alias name:
/// [A-Za-z0-9_], as cli.ValidAlias allows after the first letter.
pub(crate) fn alias_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// suffixValid reports whether suffix is a syntactically valid
/// continuation of a page or shape address: what may follow page0 or
/// page0/s1. An empty suffix (a bare $name) is valid.
pub(crate) fn suffix_valid(suffix: &str) -> bool {
    suffix.is_empty()
        || vsdx_vsd::parse(&format!("page0{suffix}")).is_ok()
        || vsdx_vsd::parse(&format!("page0/s1{suffix}")).is_ok()
}

/// suffixShapeValid reports whether suffix could leave a shape
/// address: page0 plus suffix or page0/s1 plus suffix parses as a
/// shape (a page alias's /s5, or a shape alias's ~dup, among others).
pub(crate) fn suffix_shape_valid(suffix: &str) -> bool {
    let shape = |s: String| vsdx_vsd::parse(&s).is_ok_and(|a| a.kind == vsdx_vsd::KIND_SHAPE);
    suffix.is_empty() || shape(format!("page0{suffix}")) || shape(format!("page0/s1{suffix}"))
}
