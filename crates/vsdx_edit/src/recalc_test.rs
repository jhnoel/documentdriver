//! Tests of the RecalcDocument edit, from recalc_test.go.
use super::*;

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\">";
const BARE_HEAD: &str = "<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\">";
const VT_DECL: &str =
    "xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\"";

/// A RecalcDocument property with pid and the value element value.
fn prop(pid: i64, value: &str) -> String {
    format!(
        "<property fmtid=\"{CUSTOM_FMTID}\" pid=\"{pid}\" name=\"RecalcDocument\">{value}</property>"
    )
}

#[test]
fn recalc_edit_existing() {
    let other = format!(
        "<property fmtid=\"{CUSTOM_FMTID}\" pid=\"2\" name=\"_VPID_ALTERNATENAMES\"><vt:lpwstr></vt:lpwstr></property><property fmtid=\"{CUSTOM_FMTID}\" pid=\"3\" name=\"BuildNumberCreated\"><vt:i4>1075593861</vt:i4></property>"
    );
    let (yes, no) = ("<vt:bool>true</vt:bool>", "<vt:bool>false</vt:bool>");
    let (yes_decl, no_decl) = (
        format!("<vt:bool {VT_DECL}>true</vt:bool>"),
        format!("<vt:bool {VT_DECL}>false</vt:bool>"),
    );
    let cases = [
        (
            "absent",
            format!("{HEAD}{other}"),
            format!("{HEAD}{other}{}", prop(4, yes)),
            true,
        ),
        (
            "false",
            format!("{HEAD}{other}{}", prop(7, no)),
            format!("{HEAD}{other}{}", prop(7, yes)),
            true,
        ),
        (
            "true",
            format!("{HEAD}{other}{}", prop(7, yes)),
            format!("{HEAD}{other}{}", prop(7, yes)),
            false,
        ),
        (
            "absent, no vt",
            BARE_HEAD.to_string(),
            format!("{BARE_HEAD}{}", prop(2, &yes_decl)),
            true,
        ),
        (
            "false, no vt",
            format!("{BARE_HEAD}{}", prop(5, &no_decl)),
            format!("{BARE_HEAD}{}", prop(5, &yes_decl)),
            true,
        ),
        (
            "true, no vt",
            format!("{BARE_HEAD}{}", prop(5, &yes_decl)),
            format!("{BARE_HEAD}{}", prop(5, &yes_decl)),
            false,
        ),
    ];
    for (name, input, want, changed) in cases {
        let got = recalc_edit(&format!("{input}</Properties>")).unwrap();
        assert_eq!(got, (format!("{want}</Properties>"), changed), "{name}");
    }
}

#[test]
fn recalc_edit_unreadable() {
    for input in [
        "<Properties><property name=\"x\">",
        "<NotProperties/>",
        "<Properties/>",
        "",
    ] {
        assert!(recalc_edit(input).is_err(), "{input:?}");
    }
}

#[test]
fn recalc_edit_keeps_bytes_that_are_not_utf8() {
    let input = [BARE_HEAD.as_bytes(), b"<!--\xe9\xff--></Properties>"].concat();
    let yes = format!("<vt:bool {VT_DECL}>true</vt:bool>");
    let want = [
        BARE_HEAD.as_bytes(),
        b"<!--\xe9\xff-->",
        prop(2, &yes).as_bytes(),
        b"</Properties>",
    ]
    .concat();
    assert_eq!(recalc_edit_bytes(&input).unwrap(), (want, true));
}
