use gostd::fmt::q;
use std::collections::HashSet;

/// HyperlinkSpec is one hyperlink of object.set's and object.add's
/// hyperlinks, in read's form (docs/contract.md §3, Hyperlinks): the
/// row name ("" for the default Row_<n>, n its 1-based place in the
/// list), the six text cells ("" writes an empty cell) and the three
/// boolean cells.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct HyperlinkSpec {
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Address")]
    pub address: String,
    #[tag(go = "SubAddress")]
    pub sub_address: String,
    #[tag(go = "Description")]
    pub description: String,
    #[tag(go = "ExtraInfo")]
    pub extra_info: String,
    #[tag(go = "Frame")]
    pub frame: String,
    #[tag(go = "SortKey")]
    pub sort_key: String,
    #[tag(go = "NewWindow")]
    pub new_window: bool,
    #[tag(go = "Default")]
    pub default: bool,
    #[tag(go = "Invisible")]
    pub invisible: bool,
}

impl HyperlinkSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Hyperlink",
            fields: vec![
                cli::field_doc(
                    "name",
                    "string",
                    "The link's name: ASCII letters, digits and _, not starting with a digit, each used once; Row_1, Row_2, ... by place when left out. Read shows a link stored without a name under such a name, one no other link has.",
                ),
                cli::field_doc(
                    "address",
                    "string",
                    "An http, https, mailto or tel URL, the scheme in any case. An address of another kind that the shape already stores is kept as read shows it.",
                ),
                cli::field_doc(
                    "sub_address",
                    "string",
                    "A place in the target: a page, or page/shape.",
                ),
                cli::field_doc("description", "string", "What Visio shows for the link."),
                cli::field_doc("extra_info", "string", "What is sent with the URL."),
                cli::field_doc("frame", "string", "The browser frame it opens in."),
                cli::field_doc("sort_key", "string", "Where it stands in Visio's menu."),
                cli::field_doc("new_window", "boolean", "It opens in a new window."),
                cli::field_doc("default", "boolean", "It is the one a click follows."),
                cli::field_doc("invisible", "boolean", "It is not in Visio's menu."),
            ],
            forms: &[],
        }
    }

    /// HelpType names HyperlinkSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "object".into()
    }
}

/// hyperlinkFields are the members a hyperlink object takes, for the
/// unknown-field hint.
pub(crate) static HYPERLINK_FIELDS: &[&str] = &[
    "name",
    "address",
    "sub_address",
    "description",
    "extra_info",
    "frame",
    "sort_key",
    "new_window",
    "default",
    "invisible",
];

/// decodeHyperlinks decodes a hyperlinks value: an array (possibly
/// empty) of hyperlink objects. A value of another form, an item that
/// is not an object and an unknown member are invalid_plan faults, and a
/// text with a character XML cannot store an invalid_operation one. When
/// isNew (object.add: the shape is new, so every value is) so are a name
/// outside the row-name rule, a repeated name (given or default), an
/// address outside newAddressOK and a text with a control character, all
/// reported together. object.set judges these when it runs
/// (check_new_links): a value the shape stores is kept whatever it is.
pub(crate) fn decode_hyperlinks(
    v: &cli::Value,
    path: &str,
    d: &mut cli::Decoder,
    is_new: bool,
) -> Option<Vec<HyperlinkSpec>> {
    if v.kind != cli::Kind::Array {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected an array of hyperlink objects, found {}", v.kind),
        );
        return None;
    }
    let mut out = Vec::with_capacity(v.items.len());
    let mut names = HashSet::new();
    for (i, item) in v.items.iter().enumerate() {
        let ip = cli::index(path, i as i64);
        let mut h = HyperlinkSpec::default();
        if item.kind != cli::Kind::Object {
            d.fail(
                cli::CODE_INVALID_PLAN,
                &ip,
                &**item,
                format!("expected a hyperlink object, found {}", item.kind),
            );
            out.push(h);
            continue;
        }
        for m in &item.members {
            let fp = cli::join(&ip, &m.key);
            let text = |d: &mut cli::Decoder, dst: &mut String| {
                decode_link_text(&m.value, &fp, &m.key, d, is_new, dst)
            };
            match m.key.as_str() {
                "name" => {
                    d.value(&m.value, &fp, &mut h.name);
                    if (is_new || h.name.is_empty()) && !cli::valid_alias(&h.name) {
                        d.add(name_error(&fp, &h.name), &*m.value);
                    }
                }
                "address" => {
                    if text(d, &mut h.address) && is_new && !new_address_ok(&h.address) {
                        d.add(address_error(&fp, &h.address), &*m.value);
                    }
                }
                "sub_address" => {
                    text(d, &mut h.sub_address);
                }
                "description" => {
                    text(d, &mut h.description);
                }
                "extra_info" => {
                    text(d, &mut h.extra_info);
                }
                "frame" => {
                    text(d, &mut h.frame);
                }
                "sort_key" => {
                    text(d, &mut h.sort_key);
                }
                "new_window" => d.value(&m.value, &fp, &mut h.new_window),
                "default" => d.value(&m.value, &fp, &mut h.default),
                "invisible" => d.value(&m.value, &fp, &mut h.invisible),
                _ => {
                    let e = cli::err!(cli::CODE_INVALID_PLAN, &fp, "unknown field {}", q(&m.key));
                    d.add(
                        e.with_hint(d.fields_hint(&m.key, HYPERLINK_FIELDS)),
                        &*m.value,
                    );
                }
            }
        }
        let name = hyperlink_row_name(&h, i as i64);
        if is_new && names.contains(&name) {
            d.add(twice_error(&ip, &name), &**item);
        }
        names.insert(name);
        out.push(h);
    }
    Some(out)
}

/// decodeLinkText decodes the text member name of a hyperlink into
/// dst: a string with no character XML cannot store
/// (cli.Decoder.XMLText, which names the character) and, when isNew, no
/// other control character (a link must not hide them), both
/// invalid_operation at the member. It reports whether the member is
/// free of faults.
pub(crate) fn decode_link_text(
    v: &cli::Value,
    path: &str,
    name: &str,
    d: &mut cli::Decoder,
    is_new: bool,
    dst: &mut String,
) -> bool {
    let n = d.errs().len();
    d.value(v, path, dst);
    if d.errs().len() > n || !d.xml_text(v, path, name) {
        return false;
    }
    if is_new && let Some(e) = control_error(path, dst) {
        d.add(e, v);
        return false;
    }
    true
}

/// The fault of a new link text with a control character.
pub(crate) fn control_error(path: &str, text: &str) -> Option<cli::Error> {
    text.chars().any(gostd::unicode::is_control).then(|| {
        cli::err!(
            cli::CODE_INVALID_OPERATION,
            path,
            "{} has a control character",
            q(text)
        )
    })
}

/// The fault of a new row name outside the row-name rule.
pub(crate) fn name_error(path: &str, name: &str) -> cli::Error {
    cli::err!(
        cli::CODE_INVALID_OPERATION,
        path,
        "name {}: want ASCII letters, digits and _, not starting with a digit",
        q(name)
    )
}

/// The fault of a row name (given or default) that an earlier hyperlink has.
pub(crate) fn twice_error(path: &str, name: &str) -> cli::Error {
    cli::err!(
        cli::CODE_INVALID_OPERATION,
        path,
        "hyperlink row {name} is given twice"
    )
}

/// hyperlinkRowName returns the row name hyperlink h at index i of
/// its list is written under: its name, or Row_<i+1>, as Visio names
/// the rows it adds.
pub(crate) fn hyperlink_row_name(h: &HyperlinkSpec, i: i64) -> String {
    if !h.name.is_empty() {
        return h.name.clone();
    }
    format!("Row_{}", i + 1)
}

/// newAddressOK reports whether s may be written as a new hyperlink
/// Address: empty (no address), or a target linkurl.Allowed takes (http,
/// https, mailto or tel). Any other scheme (javascript:, file:, data:,
/// vbscript:, ...), a target with no scheme (a relative, rooted, drive
/// or UNC path) and a control character are refused (rulings F3, owner
/// decision 2026-12-15). An address a shape already stores is kept
/// whatever it is (setHyperlinks).
pub(crate) fn new_address_ok(s: &str) -> bool {
    s.is_empty() || linkurl::allowed(s)
}

/// addressError is the fault of a new hyperlink address outside
/// newAddressOK, invalid_operation at path.
pub(crate) fn address_error(path: &str, address: &str) -> cli::Error {
    cli::err!(cli::CODE_INVALID_OPERATION, path, "address {}: a new hyperlink address must be a URL with scheme http, https, mailto or tel; a file path (relative, drive or UNC) and every other scheme are refused", q(address))
        .with_hint("send an address the shape already has as read shows it, or use an http, https, mailto or tel URL")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule for a new hyperlink address, row by row.
    #[test]
    fn new_address() {
        for ok in [
            "",
            "https://example.com/a?b=c",
            "HTTP://EXAMPLE.COM",
            "tel:+1-555-0100",
            "  https://example.com",
        ] {
            assert!(new_address_ok(ok), "{ok}");
        }
        for bad in [
            r"..\docs\spec.docx",
            "docs/spec.vsdx",
            "c:/x/a.vsdx",
            r"\\server\share\a.vsdx",
            "/abs/path.vsdx",
            "a/b:c.vsdx",
            "#fragment",
            "javascript:alert(1)",
            "  javascript:alert(1)",
            "data:text/html,<b>x</b>",
            "file:///x",
            "ftp://example.com",
            "C:relative",
            "https://example.com/\u{1}",
            "java\tscript:alert(1)",
        ] {
            assert!(!new_address_ok(bad), "{bad}");
        }
    }
}
