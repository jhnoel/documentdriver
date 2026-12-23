use gostd::unicode;

/// schemes are the schemes a plan may newly write, in lower case.
pub(crate) static SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];

/// Schemes returns the schemes a plan may newly write as a link target,
/// in lower case, for messages and help.
pub fn schemes() -> Vec<String> {
    SCHEMES.iter().map(|s| s.to_string()).collect()
}

/// Scheme returns the scheme of target as RFC 3986 section 3.1 defines
/// it: the text before the first colon when it is an ASCII letter
/// followed by ASCII letters, digits, "+", "-" or "."; ok is false when
/// target has none (no colon, or text before it that is not a scheme,
/// such as a path segment). The scheme is returned as written. A drive
/// path (C:\x) has the one-letter scheme "C".
pub fn scheme(target: &str) -> Option<String> {
    let (s, _) = target.split_once(':')?;
    let mut c = s.chars();
    let ok = c.next().is_some_and(ascii::is_alpha)
        && c.all(|c| ascii::is_alnum(c) || matches!(c, '+' | '-' | '.'));
    ok.then(|| s.to_string())
}

/// Allowed reports whether target may be written as a new link target:
/// it has no control character (Unicode category Cc: C0, DEL, C1) and,
/// once leading and trailing ASCII spaces are set aside (browsers and
/// Office ignore them), its scheme (Scheme, matched ignoring ASCII case)
/// is http, https, mailto or tel. A target with no scheme is refused.
pub fn allowed(target: &str) -> bool {
    if target.chars().any(unicode::is_control) {
        return false;
    }
    scheme(target.trim_matches(' '))
        .is_some_and(|s| SCHEMES.iter().any(|w| ascii::equal_fold(&s, w)))
}

/// NEW_TARGET says what a link a plan writes may be, for the messages of
/// a refusal and help.
pub const NEW_TARGET: &str = "a new link is an http, https, mailto or tel URL";

/// ShownHref returns the href and, for a target Allowed refuses, the
/// data-href an <a> shows a stored target in: HTML handed to a browser
/// then holds no live link of another scheme.
pub fn shown_href(target: &str) -> (&str, Option<&str>) {
    if allowed(target) {
        (target, None)
    } else {
        ("#", Some(target))
    }
}

/// TargetOf returns the target an <a> written in either form ShownHref
/// gives means: data-href where href is "#".
pub fn target_of<'a>(href: &'a str, data_href: Option<&'a str>) -> &'a str {
    match data_href {
        Some(kept) if href == "#" && !kept.is_empty() => kept,
        _ => href,
    }
}
