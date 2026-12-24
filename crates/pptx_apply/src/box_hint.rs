//! The hint of a new table without a box: what sizes there are to choose
//! from. A plan is checked before its deck is read, so only the command,
//! which has both, can say.
use pptx_model::Deck;
use std::any::Any;

/// with_box_hints returns err, the faults of the plan p for the deck at
/// path, with a hint on each table.add that has no box: the slide's size
/// and the box of its layout's content placeholder. A deck that cannot be
/// read gives none.
pub(crate) fn with_box_hints(path: &str, p: &pptx_ops::Plan, err: gostd::Error) -> gostd::Error {
    let Some(mut errs) = err.with_as(cli::Errors::clone) else {
        return err;
    };
    let mut deck = None;
    for (i, op) in p.ops.iter().enumerate() {
        let op: &dyn Any = &**op;
        let Some(s) = op.downcast_ref::<pptx_ops::TableAddSpec>() else {
            continue;
        };
        let at = cli::join(&cli::index("ops", i as i64), "box");
        for e in errs.iter_mut().filter(|e| !s.box_.set && e.path == at) {
            if deck.is_none() {
                let Ok(opened) = pptx_model::open(path) else {
                    return err;
                };
                deck = Some(opened);
            }
            if let Some((_, d)) = &deck {
                e.hint = box_hint(d, &s.at, &pptx_ops_prop::Units(p.units.clone()));
            }
        }
    }
    errs.into()
}

/// box_hint is the hint for a new table on the slide at of deck d.
fn box_hint(d: &Deck, at: &str, u: &pptx_ops_prop::Units) -> String {
    let list = |v: &[f64]| {
        let v: Vec<String> = v.iter().map(|v| u.length(*v)).collect();
        format!("[{}]", v.join(", "))
    };
    let mut hint = format!("the slide's size is {}", list(&[d.w, d.h]));
    let content = d.resolve_slide(at).ok().and_then(|s| d.content_box(&s));
    if let Some(b) = content {
        hint += &format!(
            "; its layout has content at {}",
            list(&[b.x, b.y, b.w, b.h])
        );
    }
    hint
}
