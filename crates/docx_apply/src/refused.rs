use crate::*;
use docx_ops::Spec;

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
    /// operations after it can be tried.
    pub(crate) fn add(&mut self, d: Diagnostic, spec: &dyn Spec) -> bool {
        let looked_up = [cli::CODE_NOT_FOUND, cli::CODE_AMBIGUOUS].contains(&d.code.as_str());
        self.all.push(d);
        self.names.push(as_name(spec));
        looked_up
    }

    /// follows_from reports whether spec names something a refused operation
    /// would have made, so that a refusal of it would say nothing new. What
    /// spec makes is then missing too.
    pub(crate) fn follows_from(&mut self, spec: &dyn Spec) -> bool {
        let mut names = self.names.iter().filter(|n| !n.is_empty()).peekable();
        if names.peek().is_none() {
            return false;
        }
        let fields = format!("{:?}", spec.encode_struct());
        let follows = names.any(|n| fields.contains(&format!("${n}")));
        if follows {
            self.names.push(as_name(spec));
        }
        follows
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
