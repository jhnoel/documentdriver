use crate::*;
use vsdx_inherit::{Resolver, Shape};

/// fillObject derives one object's values: geometry (box, ends, sites,
/// the geom form and path),
/// paint (fill, line), text (html, plain text), the text block,
/// shape data and hyperlinks, each
/// omitted with a reason when it cannot be derived. form is scratch for
/// the text formats, reused across a page's shapes (nil for a fresh one).
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_object(
    o: &Object,
    r: &Resolver,
    s: &Shape,
    t: &ShapeTransform,
    f: vsdx_place::Frame,
    page_h: f64,
    opt: &Options,
    form: &mut vsdx_text::Formats,
) {
    geometry(o, r, s, t, f, page_h, opt);
    path_of(o, s, t, f, page_h);
    paint(o, r, s);
    text_of_into(o, r, s, form);
    text_block_info_of(o, r, s, t, f, page_h, opt.draw || opt.full);
    if opt.draw {
        drawing_of(o, r, s, t, f, page_h);
    }
    let (props, omitted) = read_props(&o.id, r, s);
    o.props.replace(props);
    o.omitted.borrow_mut().extend(omitted);
    hyperlinks_of(o, r, s);
}

/// omit records that prop of o is not shown, and why.
pub(crate) fn omit(o: &Object, prop: impl Into<String>, reason: impl Into<String>) {
    o.omitted.borrow_mut().push(Omission {
        prop: prop.into(),
        reason: reason.into(),
    });
}
