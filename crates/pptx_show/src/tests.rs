use crate::*;

/// Stored number text is shown as a JSON number only when it is one: a
/// modifier is quoted, an adjust value is its formula, and a body value is
/// left out otherwise.
#[test]
fn stored_numbers() {
    for (s, want) in [
        ("75000", "75000"),
        ("-5", "-5"),
        ("0", "0"),
        ("075000", "\"075000\""),
        ("-05", "\"-05\""),
        ("50%", "\"50%\""),
        ("+5", "\"+5\""),
        ("-", "\"\""),
    ] {
        assert_eq!(String::from_utf8(num(s)).unwrap(), want, "{s}");
    }
    for (fmla, want) in [
        ("val 25000", "{\"a\":25000}"),
        ("val -1.5e3", "{\"a\":-1.5e3}"),
        ("val Inf", "{\"a\":\"val Inf\"}"),
        ("val nan", "{\"a\":\"val nan\"}"),
        ("val 0x10p1", "{\"a\":\"val 0x10p1\"}"),
        ("val 007", "{\"a\":\"val 007\"}"),
        ("val +5", "{\"a\":\"val +5\"}"),
        ("val 50%", "{\"a\":\"val 50%\"}"),
    ] {
        let a = pptx_derive::Adjust {
            name: "a".into(),
            fmla: fmla.into(),
        };
        assert_eq!(adj(&[a]).as_str(), want);
    }
    for (key, v, want) in [
        ("numCol", "3", Some("3")),
        ("numCol", "007", None),
        ("numCol", "+3", None),
        ("numCol", "x", None),
        ("fontScale", "62.5%", Some("62.5")),
        ("fontScale", "+62.5%", Some("62.5")),
        ("fontScale", "62500", Some("62.5")),
        ("fontScale", "007%", None),
        ("fontScale", "Inf%", None),
        ("fontScale", "%", None),
        ("fontScale", "+-5%", None),
        ("lnSpcReduction", "20%", Some("20")),
        ("lnSpcReduction", "0x1p4%", None),
    ] {
        let got = body_value(key, v, &mut pptx_derive::format_num);
        assert_eq!(got.as_ref().map(|r| r.as_str()), want, "{key} {v}");
    }
}
