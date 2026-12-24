use crate::*;
use std::any::Any;
use std::collections::BTreeMap;

/// The sheet of address x, when x is one of a cell, range, rows, columns,
/// text or name whose text gives the sheet as an alias ($name!B2,
/// name:$name!Local): the field that holds "$name", and the text.
fn aliased(x: &mut dyn Any) -> Option<(&mut String, &mut String)> {
    macro_rules! find {
        ($($t:ty: $at:ident => $a:expr),*) => {$(
            if x.is::<$t>() {
                let $at = x.downcast_mut::<$t>()?;
                let a = $a;
                let text = a.raw.strip_prefix("name:").unwrap_or(&a.raw);
                return text.starts_with('$').then_some((&mut a.sheet, &mut a.raw));
            }
        )*};
    }
    find!(
        CellAddress: at => at, RangeAddress: at => at, RowsAddress: at => at,
        ColsAddress: at => at, SqrefAddress: at => at, NameAddress: at => at,
        TextScope: at => &mut at.range_address, Option<NameScope>: at => at.as_mut()?
    );
    None
}

/// text with the sheet name in place of the alias it starts with, after
/// name: if it has that; $name alone becomes the sheet's address.
fn with_sheet(text: &str, alias: &str, sheet: &str) -> String {
    let (kind, rest) = match text.strip_prefix("name:") {
        Some(rest) => ("name:", rest),
        None => ("", text),
    };
    match rest.strip_prefix(alias).and_then(|r| r.strip_prefix('!')) {
        Some(rest) => format!("{kind}{}{rest}", xlsx_formula::sheet_prefix(sheet, "")),
        None => xlsx_model::sheet_id(sheet),
    }
}

/// ResolveAliases replaces every "$name" in an address of spec (a field of
/// the op struct, or a set optional one), and at the start of a hyperlink's
/// location, with the sheet it names in aliases (name to
/// "sheet:Name"). An alias no earlier op defined is not_found at the
/// field.
pub fn resolve_aliases(
    spec: &mut dyn Spec,
    aliases: &BTreeMap<String, String>,
) -> std::result::Result<(), gostd::Error> {
    let mut fault = None;
    let undefined = |field: &str, alias: &str| {
        Some(refuse(
            cli::CODE_NOT_FOUND,
            field,
            format!("no earlier operation defined the alias ${alias}"),
        ))
    };
    let sheet_of = |alias: &str| {
        let to = aliases.get(alias)?;
        Some(to.strip_prefix("sheet:").unwrap_or(to).to_string())
    };
    spec.visit_mut(&mut |f, x| {
        if fault.is_some() {
            return;
        }
        if let Some((sheet, text)) = aliased(x) {
            match sheet_of(&sheet[1..]) {
                Some(to) => {
                    *text = with_sheet(text, sheet, &to);
                    *sheet = to;
                }
                None => fault = undefined(f.name, &sheet[1..]),
            }
            return;
        }
        if let ("location", Some(Some(text))) = (f.name, x.downcast_mut::<Option<String>>()) {
            let alias = text.split_once('!').map_or("", |(sheet, _)| sheet);
            if let Some(to) = alias.strip_prefix('$').and_then(sheet_of) {
                *text = with_sheet(text, alias, &to);
            }
            return;
        }
        // A field, or an optional sheet (sheet.duplicate's to).
        let a = if x.is::<Option<SheetAddress>>() {
            x.downcast_mut::<Option<SheetAddress>>()
                .and_then(Option::as_mut)
        } else {
            x.downcast_mut::<SheetAddress>()
        };
        let Some(a) = a.filter(|a| !a.alias.is_empty()) else {
            return;
        };
        match sheet_of(&a.alias) {
            Some(to) => {
                a.name = to;
                a.alias.clear();
            }
            None => fault = undefined(f.name, &a.alias),
        }
    });
    fault.map_or(Ok(()), |r| Err(r.into()))
}

/// AliasOf returns the `as` name a spec defines, "" for none: the As
/// field of an op struct (sheet.add, sheet.duplicate).
pub fn alias_of(spec: &dyn Spec) -> String {
    let mut alias = String::new();
    spec.visit(&mut |f, x| {
        if let ("as", Some(Some(name))) = (f.name, x.downcast_ref::<Option<String>>()) {
            alias.clone_from(name);
        }
    });
    alias
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SheetAdd, SheetRename};

    #[test]
    fn aliases() {
        let mut spec = SheetRename {
            at: at_sheet("$x"),
            name: "B".into(),
        };
        let err = resolve_aliases(&mut spec, &BTreeMap::new()).unwrap_err();
        let r = err.downcast_ref::<Rejection>().unwrap();
        assert_eq!(
            (r.code.as_str(), r.field.as_str(), r.msg.as_str()),
            (
                "not_found",
                "at",
                "no earlier operation defined the alias $x"
            )
        );
        resolve_aliases(
            &mut spec,
            &BTreeMap::from([("x".into(), "sheet:New".into())]),
        )
        .unwrap();
        assert_eq!((spec.at.name.as_str(), spec.at.alias.as_str()), ("New", ""));
        assert_eq!(
            alias_of(&SheetAdd {
                name: "N".into(),
                as_: Some("n".into()),
                ..SheetAdd::default()
            }),
            "n"
        );
        assert_eq!(alias_of(&spec), "");
    }

    #[test]
    fn optional_sheet_aliases() {
        let mut spec = SheetDuplicate {
            at: at_sheet("sheet:A"),
            to: Some(at_sheet("$t")),
            ..SheetDuplicate::default()
        };
        let err = resolve_aliases(&mut spec, &BTreeMap::new()).unwrap_err();
        assert_eq!(err.downcast_ref::<Rejection>().unwrap().field, "to");
        resolve_aliases(
            &mut spec,
            &BTreeMap::from([("t".into(), "sheet:Sum".into())]),
        )
        .unwrap();
        assert_eq!(spec.to.unwrap().name, "Sum");
    }

    /// $name in the address of cells, a name and a link: the plan's text, and
    /// the text after with $new the sheet "Q1 plan". Quoted, it is a sheet.
    #[test]
    fn aliases_in_addresses() {
        let made = BTreeMap::from([("new".to_string(), "sheet:Q1 plan".to_string())]);
        for (op, want) in [
            (
                r#""op":"cell.set","at":"$new!B2","value":1"#,
                "'Q1 plan'!B2",
            ),
            (r#""op":"range.clear","at":"$new!B2:C3""#, "'Q1 plan'!B2:C3"),
            (r#""op":"row.delete","at":"$new!5""#, "'Q1 plan'!5:5"),
            (r#""op":"column.delete","at":"$new!C:E""#, "'Q1 plan'!C:E"),
            (
                r#""op":"range.delete_validation","at":"$new!A1 C3""#,
                "'Q1 plan'!A1 C3",
            ),
            (
                r#""op":"text.replace","at":"$new","select":"a","with":"b""#,
                "sheet:Q1 plan",
            ),
            (
                r#""op":"text.replace","at":"$new!A1","select":"a","with":"b""#,
                "'Q1 plan'!A1",
            ),
            (
                r#""op":"name.delete","at":"name:$new!Local""#,
                "name:'Q1 plan'!Local",
            ),
            (
                r#""op":"name.add","name":"N","refers_to":"=1","scope":"$new""#,
                "sheet:Q1 plan",
            ),
            (r#""op":"range.clear","at":"'$new'!B2""#, "'$new'!B2"),
            (
                r#""op":"range.set_hyperlink","at":"$new!B2","location":"$new!A1""#,
                "'Q1 plan'!B2",
            ),
        ] {
            let parse = || {
                let (plan, errs) = parse_plan(format!(r#"{{"ops":[{{{op}}}]}}"#).as_bytes());
                assert!(errs.is_empty(), "{op}: {errs}");
                plan.unwrap().ops.remove(0).spec
            };
            let mut spec = parse();
            resolve_aliases(&mut *spec, &made).unwrap();
            let mut texts = Vec::new();
            spec.visit(&mut |f, x| {
                macro_rules! raw {
                    ($($t:ty),*) => {$(if let Some(a) = x.downcast_ref::<$t>() { texts.push(a.raw.clone()); })*};
                }
                raw!(CellAddress, RangeAddress, RowsAddress, ColsAddress, SqrefAddress, NameAddress);
                if let Some(a) = x.downcast_ref::<TextScope>() {
                    texts.push(a.range_address.raw.clone());
                }
                if let Some(Some(a)) = x.downcast_ref::<Option<NameScope>>() {
                    texts.push(a.raw.clone());
                    assert_eq!(a.sheet, "Q1 plan");
                }
                if let ("location", Some(Some(at))) = (f.name, x.downcast_ref::<Option<String>>()) {
                    assert_eq!(at, "'Q1 plan'!A1");
                }
            });
            assert_eq!(texts, [want], "{op}");
            if !want.contains('$') {
                let err = resolve_aliases(&mut *parse(), &BTreeMap::new()).unwrap_err();
                let err = err.downcast_ref::<Rejection>().unwrap();
                assert_eq!(err.code, cli::CODE_NOT_FOUND, "{op}");
            }
        }
    }
}
