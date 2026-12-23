use crate::*;
use gostd::fmt::q;
use std::any::Any;
use std::rc::Rc;

/// Spec is one decoded operation.
pub trait Spec: cli::PlanStruct {
    /// Decodes the operation object v at path into the spec
    /// (cli.Decoder.Value).
    fn decode(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder);
    /// The spec as a Runner, None for an op not implemented yet.
    fn runner(&self) -> Option<&dyn Runner> {
        None
    }
    /// The spec as a Checker, None when its rules are in rules.rs.
    fn checker(&self) -> Option<&dyn Checker> {
        None
    }
}

/// The spec s as a T, None when it is another op's (Go's `s.(*T)`).
pub fn spec_as<T: Spec>(s: &dyn Spec) -> Option<&T> {
    (s as &dyn Any).downcast_ref::<T>()
}

/// Plan is a decoded vsdx plan: base, units ("pt" or "in"; "" is pt) and
/// the operations in order.
#[derive(Clone, Default)]
pub struct Plan {
    pub base: String,
    pub units: String,
    pub ops: Vec<Rc<dyn Spec>>,
}

/// ParsePlan decodes and checks a plan's text: the envelope
/// (cli.ParsePlan with the setting "units"), every op's fields through
/// the shared decoder and then every op's rules; all document-independent
/// faults come back together in plan order. Chunk O0.
pub fn parse_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    let (env, mut d) = cli::parse_plan(
        text,
        &cli::Grammar {
            settings: &[("units", &["pt", "in"])],
            aliases: ALIASES,
            no_ops: NO_OPS,
            fields: &|op| lookup(op).map(|d| cli::field_docs(&*(d.new)(), None)),
        },
    );
    let Some(env) = env else {
        return (None, d.errs().clone());
    };
    let mut p = Plan {
        base: env.base.clone(),
        ..Plan::default()
    };
    if let Some(u) = env.settings.get("units") {
        d.value(u, "units", &mut p.units);
        if u.kind == cli::Kind::String && p.units != "pt" && p.units != "in" {
            d.fail(
                cli::CODE_INVALID_PLAN,
                "units",
                &**u,
                format!("units is pt or in, not {}", q(&p.units)),
            );
        }
    }
    for (i, (v, name)) in env.ops.iter().zip(&env.names).enumerate() {
        if name.is_empty() {
            continue;
        }
        let path = cli::index("ops", i as i64);
        let Some(def) = lookup(name) else {
            d.unknown_op(i as i64, v, "vsdx", &op_names());
            continue;
        };
        let mut spec = (def.new)();
        let n = d.errs().len();
        spec.decode(v, &path, &mut d);
        if d.errs().len() > n {
            continue;
        }
        if let Some((msg, field)) = check_spec(&*spec) {
            let (mut at, mut val) = (path, v);
            if !field.is_empty() {
                at = cli::join(&at, &field);
                val = v.get(&field).unwrap_or(v);
            }
            d.add(
                cli::Error::new(cli::CODE_INVALID_OPERATION, &at, msg),
                &**val,
            );
            continue;
        }
        p.ops.push(Rc::from(spec));
    }
    // Image files are read and checked here, with the plan's other
    // document-independent faults (docs/contract.md §3, Pictures).
    let mut errs = d.errs().clone();
    errs.extend(check_images(Some(&p)));
    if !errs.is_empty() {
        return (None, errs);
    }
    (Some(p), errs)
}

#[cfg(test)]
#[path = "plan_test.rs"]
mod tests;
