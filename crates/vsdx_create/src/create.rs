use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Options control a create.
#[derive(Clone, Default)]
pub struct Options {
    pub out: String,
    pub dry_run: bool,
    /// the clock of docProps/core.xml; nil: ids.Default()
    pub ids: Option<Rc<dyn ids::Source>>,
}

/// Run writes the blank drawing with plan p applied when p is not nil.
/// A plan with base is refused (invalid_plan, path base). Without a plan
/// the template is written unchanged. Chunk CR1.
pub fn run(p: Option<&vsdx_ops::Plan>, opt: &Options) -> std::result::Result<plan::PlanResult, gostd::Error> {
    todo!()
}

/// blank returns the result of a create with no plan: a dry run writes
/// nothing, otherwise the template is committed unchanged to opt.Out.
/// The result's Base is empty and NewBase the hash of the template.
pub(crate) fn blank(temp: &str, template: &[u8], opt: &Options) -> std::result::Result<plan::PlanResult, gostd::Error> {
    todo!()
}

/// commit writes the drawing at temp to out unchanged, through the
/// plan transaction's atomic copy path, with src as the id source.
pub(crate) fn commit(temp: &str, out: &str, src: Rc<dyn ids::Source>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
