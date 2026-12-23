/// may_mention is the prefilter of the reference scans: whether xml, markup
/// as stored, holds one of names, ignoring case, with its character
/// references decoded.
pub(crate) fn may_mention(xml: &str, names: &[impl AsRef<str>]) -> bool {
    let folded = casefold::simple(&ooxml_xmlscan::decode_text(xml));
    names
        .iter()
        .any(|n| folded.contains(&casefold::simple(n.as_ref())))
}
