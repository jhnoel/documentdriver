use crate::*;
use vsdx_inherit::{Resolver, Shape};

/// hyperlinksOf sets o's effective Hyperlink rows (inherit.Hyperlinks)
/// and their origin: local when the shape stores one of the rows,
/// master when every row comes from its master. A boolean cell whose
/// stored value is not a boolean is left out of its entry with an
/// omission naming hyperlinks[i] and the cell, and links the list does not
/// hold with one naming hyperlinks.
pub(crate) fn hyperlinks_of(o: &Object, r: &Resolver, s: &Shape) {
    let links = r.hyperlinks(Some(s));
    if links.is_empty() {
        return;
    }
    let mut origin = vsdx_inherit::MASTER;
    for (i, link) in links.iter().enumerate() {
        if link.origin == vsdx_inherit::LOCAL {
            origin = vsdx_inherit::LOCAL;
        }
        for cell in &link.bad {
            omit(
                o,
                format!("hyperlinks[{i}].{cell}"),
                format!("Hyperlink.{}.{cell} is not a boolean", link.name),
            );
        }
    }
    let sheet = s.sheet.borrow().clone();
    let hidden = sheet.map_or(0, |sheet| vsdx_inherit::hidden_hyperlinks(&sheet));
    if hidden > 0 {
        omit(
            o,
            "hyperlinks",
            format!("{hidden} more stored, each with the name of one shown"),
        );
    }
    o.hyperlinks.replace(Some(links));
    set_origin(o, "hyperlinks", origin);
}
