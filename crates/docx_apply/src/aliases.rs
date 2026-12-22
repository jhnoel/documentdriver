use docx_edit::Registry;
use docx_ops::{
    InsertAnchor, InsertPosition, ParagraphAddress, ParagraphContent, ParagraphTargets, Rejection,
    RevisionScope, Spec,
};
use gostd::strconv::quote;
use std::any::Any;
use std::collections::{BTreeMap, HashSet};

// Aliases (contract.md section 6). An op's `as` names what it created;
// later ops address it as `$name`. A list paragraph.insert names a group:
// `$name` for the whole group where an op takes several paragraphs (or
// as an insertion anchor: before its first, after its last), and
// `$name_N` for its Nth member (api.rs fold_typed and
// resolve_typed_aliases). Aliases live for one plan; the result maps each
// to the address it got.
//
// Before an operation runs, the paragraph addresses in its fields that
// are aliases are replaced by the ids they name (the plan's canonical
// JSON, which seeds ids, is taken before the first operation runs).
// Table aliases are left for the table operations, which resolve them
// through the registry.

/// resolveAliases makes the paragraph addresses of spec that are aliases
/// name the paragraphs' ids. An alias no earlier op defined is
/// not_found; a group where one paragraph is meant is invalid_operation.
pub(crate) fn resolve_aliases(reg: &Registry, spec: &mut dyn Spec) -> gostd::Result<()> {
    let mut before = false;
    spec.visit(&mut |_, x| {
        if let Some(p) = x.downcast_ref::<InsertPosition>() {
            before = p.0 == "before";
        }
    });
    let mut result = Ok(());
    spec.visit_mut(&mut |f, x| {
        if result.is_ok() {
            result = resolve_field(reg, f.name, x, before);
        }
    });
    result
}

/// resolve_field resolves the aliases of one field, named name, of an
/// operation; before is whether the operation inserts before its anchor.
fn resolve_field(reg: &Registry, name: &str, x: &mut dyn Any, before: bool) -> gostd::Result<()> {
    if let Some(a) = x.downcast_mut::<ParagraphAddress>() {
        a.0 = single(reg, &a.0, name)?;
    } else if let Some(a) = x.downcast_mut::<InsertAnchor>() {
        a.0 = anchor(reg, &a.0, name, before)?;
    } else if let Some(a) = x.downcast_mut::<ParagraphTargets>() {
        *a = resolve_paragraphs(reg, name, a)?;
    } else if let Some(items) = x.downcast_mut::<Vec<ParagraphAddress>>() {
        let targets = ParagraphTargets {
            list: true,
            items: std::mem::take(items),
            ..Default::default()
        };
        *items = resolve_paragraphs(reg, name, &targets)?.items;
    } else if let Some(Some(scope)) = x.downcast_mut::<Option<RevisionScope>>() {
        scope.paragraphs = std::mem::take(&mut scope.paragraphs)
            .into_iter()
            .flat_map(|at| match group_of(reg, &at.0) {
                Some(g) => g.into_iter().map(ParagraphAddress).collect(),
                None => vec![at],
            })
            .collect();
    }
    Ok(())
}

/// resolveParagraphs expands list aliases and remembers the source of each
/// target, so failures still point at the address the caller supplied.
pub(crate) fn resolve_paragraphs(
    reg: &Registry,
    name: &str,
    a: &ParagraphTargets,
) -> gostd::Result<ParagraphTargets> {
    let mut out = ParagraphTargets {
        list: a.list,
        ..Default::default()
    };
    for (j, at) in a.items.iter().enumerate() {
        let mut path = name.to_string();
        if a.list {
            path = format!("{name}[{j}]");
            if let Some(g) = group_of(reg, &at.0) {
                for id in g {
                    out.items.push(ParagraphAddress(id));
                    out.origins.push(j as i64);
                }
                continue;
            }
        }
        out.items.push(ParagraphAddress(single(reg, &at.0, &path)?));
        out.origins.push(j as i64);
    }
    Ok(out)
}

/// groupOf returns the members of the group alias a names.
pub(crate) fn group_of(reg: &Registry, a: &str) -> Option<Vec<String>> {
    reg.group(a.strip_prefix('$')?)
}

/// single resolves a one-paragraph address: an id stays as it is.
pub(crate) fn single(reg: &Registry, a: &str, field: &str) -> gostd::Result<String> {
    let Some(name) = a.strip_prefix('$') else {
        return Ok(a.to_string());
    };
    let refuse = |code: &str, msg: String| Rejection {
        code: code.into(),
        field: field.into(),
        msg,
        ..Default::default()
    };
    if let Some(g) = reg.group(name) {
        let msg = format!(
            "${name} names {} paragraphs; address one as ${name}_N",
            g.len()
        );
        return Err(refuse("invalid_operation", msg).into());
    }
    let Ok(id) = reg.alias(name) else {
        return Err(refuse("not_found", format!("unknown plan-local alias ${name}")).into());
    };
    if id.starts_with('$') {
        // A table alias: the table operations resolve it.
        return Ok(a.to_string());
    }
    Ok(id)
}

/// anchor resolves an insertion anchor: a group stands for its first
/// member when inserting before it, its last when inserting after.
pub(crate) fn anchor(reg: &Registry, a: &str, field: &str, before: bool) -> gostd::Result<String> {
    let group = group_of(reg, a).unwrap_or_default();
    match if before { group.first() } else { group.last() } {
        Some(id) => Ok(id.clone()),
        None => single(reg, a, field),
    }
}

/// asName returns the op's `as` name, or "".
pub(crate) fn as_name(spec: &dyn Spec) -> String {
    let mut name = None;
    spec.visit(&mut |f, x| {
        if f.name == "as" && name.is_none() {
            name = x.downcast_ref::<Option<String>>().cloned().flatten();
        }
    });
    name.unwrap_or_default()
}

/// isGroup reports whether the op creates a group (a list html).
pub(crate) fn is_group(spec: &dyn Spec) -> bool {
    let mut list = None;
    spec.visit(&mut |_, x| {
        if let Some(c) = x.downcast_ref::<ParagraphContent>() {
            list.get_or_insert(c.list);
        }
    });
    list.unwrap_or(false)
}

/// duplicate returns a rejection error reporting a duplicate alias definition.
pub(crate) fn duplicate(msg: impl Into<String>) -> gostd::Error {
    Rejection {
        code: "invalid_operation".into(),
        field: "as".into(),
        msg: msg.into(),
        ..Default::default()
    }
    .into()
}

/// claimAlias refuses an op whose `as` is already defined, before it runs.
pub(crate) fn claim_alias(reg: &Registry, spec: &dyn Spec) -> gostd::Result<()> {
    let name = as_name(spec);
    if !name.is_empty() && reg.taken(&name) {
        return Err(duplicate(format!(
            "alias {} is already defined",
            quote(&name)
        )));
    }
    Ok(())
}

/// defineAliases binds the op's `as` to what it created: one paragraph, or
/// a group and its members name_1..name_N. An op that binds its own
/// aliases (the table operations, through the registry) reports nothing
/// created.
pub(crate) fn define_aliases(
    reg: &Registry,
    spec: &dyn Spec,
    created: &[String],
) -> gostd::Result<()> {
    let name = as_name(spec);
    if name.is_empty() || created.is_empty() {
        return Ok(());
    }
    let taken = |err: gostd::Error| duplicate(err.to_string());
    if !is_group(spec) {
        return reg.define_alias(&name, &created[0]).map_err(taken);
    }
    for i in 1..=created.len() {
        let member = format!("{name}_{i}");
        if reg.taken(&member) {
            return Err(duplicate(format!(
                "paragraph alias {} of alias {} is already defined",
                quote(&member),
                quote(&name)
            )));
        }
    }
    reg.define_group(&name, created).map_err(taken)?;
    for (i, id) in created.iter().enumerate() {
        reg.define_alias(&format!("{name}_{}", i + 1), id)
            .map_err(taken)?;
    }
    Ok(())
}

/// aliasAddresses maps each alias to the address it names at the end of
/// the plan: a paragraph's id, or a table's current position. Group names
/// map to nothing (their members are listed). A row or column insertion's
/// alias names no table: each inserted row ("r/row:1") is listed, or for
/// a column insertion each inserted cell ("c/row:1/cell:1"), as a plan
/// addresses them. A table, row or cell a later operation deleted is left
/// out; paragraphs are checked against the output (dropDeadParagraphs).
pub(crate) fn alias_addresses(reg: &Registry) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (name, v) in reg.aliases().0 {
        if !v.starts_with('$') {
            out.insert(name, v);
            continue;
        }
        match reg.table(&v) {
            Ok((_, addr)) => {
                out.insert(name, addr);
                continue;
            }
            Err(err) if !err.is(&docx_edit::err_unknown_handle()) => continue,
            Err(_) => {}
        }
        let mut bound = HashSet::new();
        for h in reg.handles(&format!("{v}/")) {
            bound.insert(h.clone());
            if bound_ancestor(&bound, &h, v.len()) {
                continue;
            }
            if let Ok((_, addr)) = reg.table(&h) {
                out.insert(h.strip_prefix('$').unwrap_or(&h).to_string(), addr);
            }
        }
    }
    out
}

/// boundAncestor reports whether a handle that h extends past its alias
/// (the first n bytes, "$r") is in bound: a cell of a bound row.
pub(crate) fn bound_ancestor(bound: &HashSet<String>, h: &str, n: usize) -> bool {
    h.rmatch_indices('/')
        .take_while(|(i, _)| *i > n)
        .any(|(i, _)| bound.contains(&h[..i]))
}

/// dropDeadParagraphs removes from aliases each one that names a
/// paragraph the document no longer has (in has the ids of the
/// paragraphs of every story as the plan leaves them): an alias to what
/// a later operation deleted leaves the result's aliases.
pub(crate) fn drop_dead_paragraphs(aliases: &mut BTreeMap<String, String>, in_: &HashSet<String>) {
    aliases.retain(|_, v| v.starts_with("table:") || in_.contains(&gostd::strings::to_upper(v)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_ancestors() {
        let bound: HashSet<String> = ["$r/row:1", "$r/row:1/cell:1"].map(String::from).into();
        assert!(!bound_ancestor(&bound, "$r/row:1", 2));
        assert!(bound_ancestor(&bound, "$r/row:1/cell:1", 2));
        assert!(!bound_ancestor(&bound, "$r/row:12/cell:1", 2));
    }

    #[test]
    fn dead_paragraphs_leave_the_aliases() {
        let mut aliases: BTreeMap<String, String> =
            [("a", "0a1b2c3d"), ("b", "11111111"), ("t", "table:1/row:2")]
                .map(|(k, v)| (k.into(), v.into()))
                .into();
        drop_dead_paragraphs(&mut aliases, &["0A1B2C3D".to_string()].into());
        assert_eq!(aliases.keys().collect::<Vec<_>>(), ["a", "t"]);
    }

    #[test]
    fn the_name_and_shape_an_operation_defines() {
        let mut spec = docx_ops::lookup("paragraph.insert")
            .expect("in the table")
            .new_spec();
        assert_eq!((as_name(&*spec), is_group(&*spec)), (String::new(), false));
        spec.visit_mut(&mut |f, x| {
            if f.name == "as" {
                *x.downcast_mut::<Option<String>>().expect("a string") = Some("n".into());
            }
            if let Some(c) = x.downcast_mut::<ParagraphContent>() {
                c.list = true;
            }
        });
        assert_eq!((as_name(&*spec), is_group(&*spec)), ("n".to_string(), true));
    }
}
