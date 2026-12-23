use crate::*;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// isASCIISpace reports whether c is an ASCII space character.
pub(crate) fn is_ascii_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0c | b'\r')
}

/// isASCIIAlpha reports whether c is an ASCII letter.
pub(crate) fn is_ascii_alpha(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

/// attr is one attribute of a generated start tag: its byte range (from the
/// whitespace before it), name and raw value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Attr<'a> {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
}

/// startTag is a generated start tag: its name, byte range and attributes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StartTag<'a> {
    pub(crate) name: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) attrs: Vec<Attr<'a>>,
}

impl<'a> StartTag<'a> {
    /// get returns the value of the tag's first attribute called name.
    pub(crate) fn get(&self, name: &str) -> Option<&'a str> {
        self.attrs.iter().find(|a| a.name == name).map(|a| a.value)
    }
}

/// scanTags finds the start tags of generated HTML, respecting quoted
/// values (html/compact.rs tags). Text is never parsed as markup.
pub(crate) fn scan_tags(html: &str) -> Vec<StartTag<'_>> {
    let b = html.as_bytes();
    // skip returns the first position from p whose byte stop accepts, or
    // the end.
    let skip = |p: usize, stop: &dyn Fn(u8) -> bool| {
        b[p..]
            .iter()
            .position(|&c| stop(c))
            .map_or(b.len(), |i| p + i)
    };
    let not_space = |c| !is_ascii_space(c);
    let mut out = Vec::new();
    let mut p = 0;
    while p < b.len() {
        if b[p] != b'<' || !b.get(p + 1).is_some_and(|&c| is_ascii_alpha(c)) {
            p += 1;
            continue;
        }
        let tag = p;
        p = skip(p + 1, &|c| is_ascii_space(c) || c == b'>');
        let name = html[tag + 1..p].trim_end_matches('/');
        let mut attrs = Vec::new();
        while p < b.len() && b[p] != b'>' {
            let start = p;
            let ns = skip(p, &not_space);
            p = skip(ns, &|c| {
                is_ascii_space(c) || matches!(c, b'=' | b'>' | b'/')
            });
            let name = &html[ns..p];
            if name.is_empty() {
                if p < b.len() && b[p] != b'>' {
                    p += 1;
                }
                continue;
            }
            p = skip(p, &not_space);
            let mut value = "";
            if b.get(p) == Some(&b'=') {
                p = skip(p + 1, &not_space);
                match b.get(p) {
                    Some(&q @ (b'\'' | b'"')) => {
                        let vs = p + 1;
                        p = skip(vs, &|c| c == q);
                        value = &html[vs..p];
                        if p < b.len() {
                            p += 1;
                        }
                    }
                    _ => {
                        let vs = p;
                        p = skip(p, &|c| is_ascii_space(c) || c == b'>');
                        value = &html[vs..p];
                    }
                }
            }
            attrs.push(Attr {
                start,
                end: p,
                name,
                value,
            });
        }
        if p < b.len() {
            p += 1;
        }
        out.push(StartTag {
            name,
            start: tag,
            end: p,
            attrs,
        });
    }
    out
}

/// modelHTML drops the presentation-only attributes (data-ord and
/// contenteditable) from every start tag, keeping
/// text and attribute values as they are (html/compact.rs model_html).
pub(crate) fn model_html(html: &str) -> String {
    let b = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    for t in scan_tags(html) {
        out.push_str(&html[from..t.start]);
        let mut name_end = t.start + 1 + t.name.len();
        while name_end < b.len() && !is_ascii_space(b[name_end]) && b[name_end] != b'>' {
            name_end += 1;
        }
        out.push_str(&html[t.start..name_end]);
        let mut pos = name_end;
        for a in &t.attrs {
            if a.start > pos {
                out.push_str(&html[pos..a.start]); // stray bytes the scanner skipped
            }
            if a.name != "data-ord" && a.name != "contenteditable" {
                out.push_str(&html[a.start..a.end]);
            }
            pos = a.end;
        }
        if pos < t.end {
            out.push_str(&html[pos..t.end]);
        }
        from = t.end;
    }
    out.push_str(&html[from..]);
    out
}

/// edit replaces the byte range start to end by with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Edit {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) with: String,
}

/// rewrite returns html with each edit's replacement spliced into its byte range.
pub(crate) fn rewrite(html: &str, edits: &[Edit]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    for e in edits {
        put(&mut out, &[&html[from..e.start], &e.with]);
        from = e.end;
    }
    out.push_str(&html[from..]);
    out
}

/// AliasSources rewrites the src attributes of html that name an asset's
/// stable URL to its alias (aliases, model.Aliases: read's assets/iN
/// names; html/compact.rs asset_aliases).
pub fn alias_sources(html: &str, aliases: &BTreeMap<String, String>) -> String {
    let mut edits = Vec::new();
    for a in scan_tags(html).iter().flat_map(|t| &t.attrs) {
        if a.name != "src" {
            continue;
        }
        if let Some(alias) = aliases.get(a.value) {
            edits.push(Edit {
                start: a.start,
                end: a.end,
                with: format!(" src=\"{alias}\""),
            });
        }
    }
    rewrite(html, &edits)
}

pub(crate) static PARAGRAPH_TAGS: &[&str] = &["p", "h1", "h2", "h3", "h4", "h5", "h6"];

/// AgentHTML is the markup agents read (html/compact.rs agent_html): a
/// paragraph's style lists only what differs from its named style, the
/// default style's id is dropped, a list number repeating its item's marker
/// is dropped, note links and bodies lose their page-scoped DOM ids, and
/// the presentation-only attributes go.
pub fn agent_html(
    html: &str,
    styles: &BTreeMap<String, String>,
    default_style: &str,
    has_default: bool,
) -> String {
    let default_attr = escape_attr(default_style);
    let mut edits = Vec::new();
    let mut prev: Option<&StartTag> = None;
    let tags = scan_tags(html);
    for t in &tags {
        let paragraph = PARAGRAPH_TAGS.contains(&t.name);
        let mut base = None;
        if paragraph {
            if let Some(id) = t.get("data-style") {
                base = decode_attr(id).and_then(|dec| styles.get(&*dec));
            } else if has_default {
                base = styles.get(default_style);
            }
        }
        let adjacent = |tag: &str, name: &str| {
            prev.filter(|p| p.end == t.start && p.name == tag)
                .and_then(|p| p.get(name))
        };
        for a in &t.attrs {
            let drop = match a.name {
                "style" => {
                    let (Some(base), Some(dec)) = (base, decode_attr(a.value)) else {
                        continue;
                    };
                    let delta = css_delta(&dec, base);
                    if !delta.is_empty() {
                        edits.push(Edit {
                            start: a.start,
                            end: a.end,
                            with: format!(" style=\"{}\"", escape_attr(&delta)),
                        });
                        continue;
                    }
                    true
                }
                "data-style" => paragraph && has_default && default_attr == a.value,
                "data-number" => t.name == "p" && adjacent("li", "data-marker") == Some(a.value),
                "href" => {
                    t.name == "a"
                        && a.value.starts_with("#docx-")
                        && adjacent("sup", "data-note").is_some()
                }
                "id" => {
                    t.name == "div"
                        && a.value.starts_with("docx-")
                        && t.get("data-note-body").is_some()
                }
                _ => false,
            };
            if drop {
                edits.push(Edit {
                    start: a.start,
                    end: a.end,
                    with: String::new(),
                });
            }
        }
        prev = Some(t);
    }
    model_html(&rewrite(html, &edits))
}

/// StyleIDs returns the decoded data-style ids html names.
pub fn style_ids(html: &str) -> BTreeMap<String, bool> {
    scan_tags(html)
        .iter()
        .flat_map(|t| &t.attrs)
        .filter(|a| a.name == "data-style")
        .filter_map(|a| Some((decode_attr(a.value)?.into_owned(), true)))
        .collect()
}

/// decodeAttr resolves an attribute value's character references the way
/// an XML parser reads it in a double-quoted attribute, and reports false
/// when the value would not parse.
pub(crate) fn decode_attr(v: &str) -> Option<Cow<'_, str>> {
    // Printable ASCII without markup reads back as itself.
    if v.bytes()
        .all(|c| (0x20..0x7f).contains(&c) && !matches!(c, b'&' | b'<' | b'"'))
    {
        return Some(Cow::Borrowed(v));
    }
    let d = ooxml_tree::parse(format!("<x v=\"{v}\"/>").as_bytes()).ok()?;
    d.root()?.attr("v")
}

/// cssPairs splits "prop:value;" pairs, only on separators outside quotes.
pub(crate) fn css_pairs<'a>(css: &'a str) -> BTreeMap<&'a str, &'a str> {
    let mut out = BTreeMap::new();
    let mut split = |pair: &'a str| {
        if let Some((k, v)) = pair.split_once(':') {
            out.insert(k, v);
        }
    };
    let mut quote = 0;
    let mut from = 0;
    for (i, c) in css.bytes().enumerate() {
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b';' {
            split(&css[from..i]);
            from = i + 1;
        }
    }
    if quote == 0 {
        split(&css[from..]);
    }
    out
}

/// cssDelta is the declarations of effective that base does not already
/// give, with "unset" for a base declaration effective lacks.
pub(crate) fn css_delta(effective: &str, base: &str) -> String {
    let (e, b) = (css_pairs(effective), css_pairs(base));
    let mut delta: BTreeMap<&str, &str> = BTreeMap::new();
    for (&k, &v) in &e {
        if b.get(k) != Some(&v) {
            delta.insert(k, v);
        }
    }
    for &k in b.keys() {
        if !e.contains_key(k) {
            delta.insert(k, "unset");
        }
    }
    let mut out = String::new();
    for (k, v) in delta {
        put(&mut out, &[k, ":", v, ";"]);
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::*;
    use std::collections::BTreeMap;

    #[test]
    fn model_markup() {
        let html = "<p id=\"ABC\" data-ord=\"1\">😀 data-ord=\"9\" <span data-field=\"REF &quot;data-ord=&quot; &gt; value\" contenteditable=\"false\">Field</span></p>";
        let want = "<p id=\"ABC\">😀 data-ord=\"9\" <span data-field=\"REF &quot;data-ord=&quot; &gt; value\">Field</span></p>";
        assert_eq!(model_html(html), want);
        for same in [
            "<p id=\"A\"> A\t B\n<br data-break=\"page\"></p>",
            "<",
            "<p",
            "<p a=",
            "<p a='é",
            "<p =/ é",
            "<p/ a = b",
        ] {
            assert_eq!(model_html(same), same);
        }
    }

    /// A src naming an asset's stable URL takes its alias; text and other
    /// attributes naming it stay.
    #[test]
    fn sources() {
        let aliases =
            BTreeMap::from([("assets/hash.png".to_string(), "assets/i1.png".to_string())]);
        let got = alias_sources(
            r#"<p>assets/hash.png<img src="assets/hash.png" alt="assets/hash.png"><img src="assets/other.png"></p>"#,
            &aliases,
        );
        assert_eq!(
            got,
            r#"<p>assets/hash.png<img src="assets/i1.png" alt="assets/hash.png"><img src="assets/other.png"></p>"#
        );
    }

    #[test]
    fn css_deltas() {
        assert_eq!(
            css_delta("a:1;b:\"x;y\";", "b:\"x;y\";c:2;"),
            "a:1;c:unset;"
        );
        assert_eq!(css_delta("a:1;", "a:1;"), "");
        // An unclosed quote drops the rest.
        assert_eq!(css_delta("a:1;b:'x;", ""), "a:1;");
    }

    #[test]
    fn agent_styles() {
        let styles = BTreeMap::from([
            (
                "Normal".to_string(),
                "color:#000000;font-size:12pt;line-height:1;".to_string(),
            ),
            (
                "Quote".to_string(),
                r#"font-family:"A;B";font-style:italic;"#.to_string(),
            ),
        ]);
        let html = concat!(
            r#"<p id="A" data-style="Normal" style="color:#000000;font-size:12pt;line-height:1;">same</p>"#,
            r#"<p id="B" data-style="Normal" style="color:#000000;font-size:12pt;line-height:2;">double</p>"#,
            r#"<p id="C" style="font-size:12pt;line-height:1;">no colour</p>"#,
            r#"<p id="D" data-style="Quote" style="font-family:&quot;A;B&quot;;font-style:italic;"><span style="color:#000000;">run</span></p>"#
        );
        let want = concat!(
            r#"<p id="A">same</p><p id="B" style="line-height:2;">double</p><p id="C" style="color:unset;">no colour</p>"#,
            r#"<p id="D" data-style="Quote"><span style="color:#000000;">run</span></p>"#
        );
        assert_eq!(agent_html(html, &styles, "Normal", true), want);
    }

    #[test]
    fn agent_drops_repeats() {
        let html = concat!(
            r#"<ol data-list="1" data-level="0" start="1" type="1"><li data-marker="1."><p id="A" data-number="1.">x"#,
            r##"<sup data-note="footnote" data-note-id="7"><a href="#docx-0a-footnote-7">1</a></sup></p>"##,
            r##"<p id="B" data-number="9.">kept</p><a href="#docx-literal">link</a></li></ol>"##,
            r#"<aside data-notes="footnote"><div id="docx-0a-footnote-7" data-note-body="footnote" data-note-id="7"><p>n</p></div></aside>"#
        );
        let want = concat!(
            r#"<ol data-list="1" data-level="0" start="1" type="1"><li data-marker="1."><p id="A">x"#,
            r#"<sup data-note="footnote" data-note-id="7"><a>1</a></sup></p>"#,
            r##"<p id="B" data-number="9.">kept</p><a href="#docx-literal">link</a></li></ol>"##,
            r#"<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="7"><p>n</p></div></aside>"#
        );
        assert_eq!(agent_html(html, &BTreeMap::new(), "", false), want);
    }
}
