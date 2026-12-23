use crate::*;
use std::collections::BTreeMap;

/// ResolveAliases replaces every "$name" SheetAddress in spec (a field of
/// the op struct, or a set optional *SheetAddress field) with the sheet it names in aliases (name to
/// "sheet:Name"). An alias no earlier op defined is not_found at the
/// field.
pub fn resolve_aliases(
    spec: &mut dyn Spec,
    aliases: &BTreeMap<String, String>,
) -> std::result::Result<(), gostd::Error> {
    let mut fault = None;
    spec.visit_mut(&mut |f, x| {
        // A field, or an optional sheet (sheet.duplicate's to).
        let a = if x.is::<Option<SheetAddress>>() {
            x.downcast_mut::<Option<SheetAddress>>()
                .and_then(Option::as_mut)
        } else {
            x.downcast_mut::<SheetAddress>()
        };
        let Some(a) = a.filter(|a| fault.is_none() && !a.alias.is_empty()) else {
            return;
        };
        match aliases.get(&a.alias) {
            Some(to) => {
                a.name = to.strip_prefix("sheet:").unwrap_or(to).into();
                a.alias.clear();
            }
            None => {
                fault = Some(refuse(
                    cli::CODE_NOT_FOUND,
                    f.name,
                    format!("no earlier operation defined the alias ${}", a.alias),
                ))
            }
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
}
