use crate::*;
use cli::Encoded;
use docx_ops::Spec;

/// ADDRESS_FIELDS are the fields of an operation that hold addresses, where
/// $name is something an earlier operation made. Anywhere else it is text.
const ADDRESS_FIELDS: [&str; 2] = ["at", "to"];

/// Refused collects the operations of a plan that are refused, so that one
/// run reports them all. The operations after one whose address or text was
/// not found, or was found more than once, are still tried, for such a
/// refusal comes before the operation changes anything. After any other
/// the working copy may be half changed, and the run stops.
#[derive(Default)]
pub(crate) struct Refused {
    all: Vec<Diagnostic>,
    /// The names (as) of what the refused operations would have made.
    names: Vec<String>,
}

impl Refused {
    /// any reports whether an operation was refused.
    pub(crate) fn any(&self) -> bool {
        !self.all.is_empty()
    }

    /// add records the refusal d of operation spec and reports whether the
    /// operations after it can be tried. A refusal of another kind than a
    /// lookup's counts only when it is the first: after one it is left for
    /// the next run (docs/contract.md, How many errors).
    pub(crate) fn add(&mut self, d: Diagnostic, spec: &dyn Spec) -> bool {
        let looked_up = [cli::CODE_NOT_FOUND, cli::CODE_AMBIGUOUS].contains(&d.code.as_str());
        if self.any() && !looked_up {
            return false;
        }
        self.all.push(d);
        self.names.push(as_name(spec));
        looked_up
    }

    /// follows_from reports whether spec names something a refused operation
    /// would have made, so that a refusal of it would say nothing new. What
    /// spec makes is then missing too.
    pub(crate) fn follows_from(&mut self, spec: &dyn Spec) -> bool {
        let Encoded::Object(fields) = spec.encode_struct() else {
            return false;
        };
        let follows = fields
            .iter()
            .filter(|(field, _)| ADDRESS_FIELDS.contains(&field.as_str()))
            .any(|(_, address)| self.made_by_refused(address));
        if follows {
            self.names.push(as_name(spec));
        }
        follows
    }

    /// made_by_refused reports whether address, one or a list of them, is
    /// or lies in something a refused operation would have made: $name,
    /// $name/row:2 or section:$name.
    fn made_by_refused(&self, address: &Encoded) -> bool {
        match address {
            Encoded::Array(list) => list.iter().any(|a| self.made_by_refused(a)),
            Encoded::String(a) => {
                let a = a.strip_prefix("section:").unwrap_or(a);
                let name = a.strip_prefix('$').and_then(|a| a.split('/').next());
                name.is_some_and(|name| self.names.iter().any(|n| n == name))
            }
            _ => false,
        }
    }

    /// folded is the run that ended with report and these refusals.
    pub(crate) fn folded(self, report: Report) -> Folded {
        let mut all = self.all.into_iter();
        Folded {
            report,
            diag: all.next(),
            more: all.collect(),
            ..Default::default()
        }
    }
}
