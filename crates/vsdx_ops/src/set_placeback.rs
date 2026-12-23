use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// placeVerdict is what placeBack derived for one shape: whether read
/// shows the shape, and its text block, where the input placed them.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PlaceVerdict {
    pub(crate) shape: bool,
    pub(crate) text: bool,
}

/// placeBack reports whether read shows the shape el of the page
/// part part where the input placed it (shape): the box, rot, flip_h
/// and flip_v its place cells make now equal, in read's form (two
/// decimals of a point, of a degree), those the input's place cells
/// make in the same parent frame (rulings A5, D8); and, with that,
/// whether its text block's box (place.TextBox of its text cells) is
/// the input's too (text). A value a box written back in read's
/// rounding recomputes (a LocPin, a TxtPinX of other digits) then goes
/// back to the input's bytes with the rest. A 1-D shape is judged by its
/// ends, as read shows it (sameEnds), and its text block as a 2-D
/// shape's.
/// A shape the plan made, and one whose place cannot be derived, are
/// inches is whether the plan's units are inches: lengths then compare
/// as read shows them in inches (every digit), as shownLength does.
/// never back.
pub(crate) fn place_back(
    ws: &vsdx_edit::Workspace,
    r: &Rc<vsdx_inherit::Resolver>,
    groups: &mut GroupPlaces,
    part: &str,
    el: impl Into<Option<Node>>,
    inches: bool,
) -> PlaceVerdict {
    let Some(el) = el.into() else {
        return PlaceVerdict::default();
    };
    let Ok(Some(orig)) = ws.input_sheet(part, el) else {
        return PlaceVerdict::default();
    };
    let Some(height) = page_height_of(r, part) else {
        return PlaceVerdict::default();
    };
    let Some((f, m, has)) = place_frame(r, groups, el) else {
        return PlaceVerdict::default();
    };
    let (cur, in_) = (add_head(el, m, has), add_head(orig, m, has));
    let style = |shape: &Rc<vsdx_inherit::Shape>| {
        Rc::new(StyleShape {
            addr: String::new(),
            part: String::new(),
            node: None,
            res: r.clone(),
            shape: Some(shape.clone()),
            in_: Default::default(),
        })
    };
    let (st_cur, st_in) = (style(&cur), style(&in_));
    let t_cur = add_transform(r, Some(&cur));
    let t_in = add_transform(r, Some(&in_));
    let one_d = style_number_cell(&st_cur, vsdx_vsd::CELL_BEGIN_X).is_some();
    // Read shows a 1-D shape by its ends.
    if one_d && !same_ends(&st_cur, &st_in, f, height, inches) {
        return PlaceVerdict::default();
    }
    let (Some(t_cur), Some(t_in)) = (t_cur, t_in) else {
        return PlaceVerdict {
            shape: one_d,
            text: false,
        };
    };
    if !one_d {
        match (
            vsdx_place::box_(f, &t_cur, height),
            vsdx_place::box_(f, &t_in, height),
        ) {
            (Ok(b_cur), Ok(b_in)) if same_box(b_cur, b_in, inches) => {}
            _ => return PlaceVerdict::default(),
        }
    }
    let txt_cur = vsdx_place::text_box(current_text_cells(&st_cur, &t_cur), &t_cur, f, height);
    let txt_in = vsdx_place::text_box(current_text_cells(&st_in, &t_in), &t_in, f, height);
    PlaceVerdict {
        shape: true,
        text: same_box(txt_cur, txt_in, inches),
    }
}

/// sameEnds reports whether the 1-D shapes cur and in have their begin
/// and end points in the same place in read's form (two decimals of a
/// point on the page), in frame f of a page height tall, in the
/// plan's units (inches: read's full-precision inches).
pub(crate) fn same_ends(
    cur: &Rc<StyleShape>,
    in_: &Rc<StyleShape>,
    f: vsdx_place::Frame,
    height: f64,
    inches: bool,
) -> bool {
    let ends = [
        (vsdx_vsd::CELL_BEGIN_X, vsdx_vsd::CELL_BEGIN_Y),
        (vsdx_vsd::CELL_END_X, vsdx_vsd::CELL_END_Y),
    ];
    ends.into_iter().all(|(nx, ny)| {
        let point = |st: &StyleShape| {
            let (x, y) = (style_number_cell(st, nx), style_number_cell(st, ny));
            Some(vsdx_place::point(f, x?, y?, height))
        };
        let (Some(a), Some(b)) = (point(cur), point(in_)) else {
            return false;
        };
        vsdx_vsd::show_points(a.x, inches) == vsdx_vsd::show_points(b.x, inches)
            && vsdx_vsd::show_points(a.y, inches) == vsdx_vsd::show_points(b.y, inches)
    })
}

/// sameBox reports whether a and b read the same: box, rot and flips in
/// read's form (lengths in the plan's units: inches at full
/// precision when inches).
pub(crate) fn same_box(a: geom::GeomBox, b: geom::GeomBox, inches: bool) -> bool {
    let lengths = [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)];
    if lengths
        .into_iter()
        .any(|(p, q)| vsdx_vsd::show_points(p, inches) != vsdx_vsd::show_points(q, inches))
    {
        return false;
    }
    if geom::format_num(a.rot) != geom::format_num(b.rot) {
        return false;
    }
    a.flip_h == b.flip_h && a.flip_v == b.flip_v
}

/// pageHeightOf returns the height in inches of the page whose contents
/// are part, from its PageSheet.
pub(crate) fn page_height_of(r: &vsdx_inherit::Resolver, part: &str) -> Option<f64> {
    let key = opc::part_key(part);
    let doc = r.doc()?;
    let pages: Vec<(String, Node)> = doc
        .pages
        .borrow()
        .iter()
        .filter_map(|e| Some((e.part.clone(), e.page_sheet?)))
        .collect();
    let (_, sheet) = pages.into_iter().find(|(p, _)| opc::part_key(p) == key)?;
    add_page_height(r, sheet).ok()
}

/// GroupPlaces holds the place of each group, for the shapes in it: the
/// groups of a page can nest deep, and every shape needs all those above
/// it. A place is read from the group's own cells, so it holds until those
/// change.
pub(crate) type GroupPlaces = HashMap<Node, GroupPlace>;

/// The most groups a debug build reads anew to check the places held.
const CHECKED_PLACES: usize = 200;

/// GroupPlace is what a group places its members with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroupPlace {
    /// The master the group inherits, which its cells were read with.
    under: Option<u32>,
    /// The group's transform, None when it is not derived.
    transform: Option<vsdx_place::Transform>,
    /// The master its members inherit.
    master: Option<u32>,
}

impl GroupPlace {
    /// The place of group g, in a group whose members inherit master under.
    fn of(r: &vsdx_inherit::Resolver, g: Node, under: Option<u32>) -> GroupPlace {
        let h = add_head(g, under.unwrap_or_default(), under.is_some());
        GroupPlace {
            under,
            transform: add_transform(r, Some(&h)),
            master: h.has_master.get().then(|| h.master.get()),
        }
    }
}

/// placeFrame returns the frame the shape el is placed in (its groups'
/// frames on the page's, as addLocate builds them) and the master its
/// sub-shapes resolve against, walking el's group ancestors, at most
/// tree.MaxDepth of them. False when a group's transform is not
/// derived. places holds the groups read so far.
pub(crate) fn place_frame(
    r: &vsdx_inherit::Resolver,
    places: &mut GroupPlaces,
    el: Node,
) -> Option<(vsdx_place::Frame, u32, bool)> {
    let mut groups: Vec<Node> = Vec::new();
    let mut p = el.parent();
    while let Some(shapes) = p.filter(|_| groups.len() as i64 <= ooxml_tree::MAX_DEPTH) {
        if shapes.local() != vsdx_vsd::ELEM_SHAPES {
            break;
        }
        let Some(g) = shapes
            .parent()
            .filter(|g| g.local() == vsdx_vsd::ELEM_SHAPE)
        else {
            break;
        };
        groups.push(g);
        p = g.parent();
    }
    let few_places = places.len() <= CHECKED_PLACES;
    let (mut f, mut master) = (vsdx_place::page(), None);
    for &g in groups.iter().rev() {
        let place = places
            .entry(g)
            .or_insert_with(|| GroupPlace::of(r, g, master));
        if place.under != master {
            *place = GroupPlace::of(r, g, master);
        }
        debug_assert!(
            !few_places || *place == GroupPlace::of(r, g, master),
            "a group's cells changed since its place was read"
        );
        f = f.child(place.transform.as_ref()?);
        master = place.master;
    }
    Some((f, master.unwrap_or_default(), master.is_some()))
}
