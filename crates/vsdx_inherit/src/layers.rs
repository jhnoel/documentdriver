/// Layer is one row of a page's Layer section in read's form
/// (docs/contract.md §8): its Name, its index (the row's IX, which
/// LayerMember stores) and the Visible, Print and Lock booleans (false
/// when absent or not a boolean). NameUniv is the row's universal name
/// ("" when absent), which read does not show but a rename keeps in
/// step. Color and ColorTrans are the stored values of the layer's
/// colour cells ("" when absent): Color 255 is no layer colour, 0 to
/// 23 an index of Visio's palette, 24 or more an entry of the
/// document's colours, or #RRGGBB; ColorTrans is its transparency as a
/// fraction (the Layers section Color and Transparency cells). Read
/// shows it and page.set compares a plan's layers with it, so both use
/// this one decoding.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Layer {
    pub name: String,
    pub name_univ: String,
    pub index: i64,
    pub visible: bool,
    pub print: bool,
    pub lock: bool,
    pub color: String,
    pub color_trans: String,
}

/// NoLayerColor is the stored Color of a layer that has no colour: its
/// shapes keep their own colours (Color Cell (Layers Section): "A value
/// of 255 indicates that the layer has no color").
pub const NO_LAYER_COLOR: &str = "255";

/// PageLayers returns the Layer rows of the page sheet ps that read
/// shows, in stored order: every row not stored deleted that has a
/// Name cell. Skipped counts the other rows of the section (deleted,
/// or with no Name), which read leaves out. A nil sheet has none.
pub fn page_layers(ps: Option<&vsdx_sheet::Sheet>) -> (Vec<Layer>, i64) {
    let (mut shown, mut skipped) = (Vec::new(), 0);
    let Some(ps) = ps else {
        return (shown, skipped);
    };
    for key in ps.rows(vsdx_vsd::SECTION_LAYER) {
        if ps.deleted(&key) {
            skipped += 1;
            continue;
        }
        let cell = |name: &'static str| ps.cell(&key.with_cell(name)).map(|c| c.v.into_owned());
        let Some(name) = cell(vsdx_vsd::CELL_LAYER_NAME) else {
            skipped += 1;
            continue;
        };
        let flag =
            |name: &'static str| cell(name).and_then(|v| vsdx_vsd::bool(&v)).unwrap_or(false);
        shown.push(Layer {
            name,
            name_univ: cell(vsdx_vsd::CELL_LAYER_NAME_UNIV).unwrap_or_default(),
            index: key.row_ix,
            visible: flag(vsdx_vsd::CELL_LAYER_VISIBLE),
            print: flag(vsdx_vsd::CELL_LAYER_PRINT),
            lock: flag(vsdx_vsd::CELL_LAYER_LOCK),
            color: cell(vsdx_vsd::CELL_LAYER_COLOR).unwrap_or_default(),
            color_trans: cell(vsdx_vsd::CELL_LAYER_COLOR_TRANS).unwrap_or_default(),
        });
    }
    (shown, skipped)
}

/// MemberTokens yields the tokens of a stored LayerMember value
/// ("0;2") in stored order, each trimmed, blank ones skipped; each is a
/// layer index when MemberIndex takes it. It allocates nothing, as read
/// calls it on every shape.
pub fn member_tokens(v: &str) -> impl Iterator<Item = &str> {
    v.split(';')
        .map(gostd::strings::trim_space)
        .filter(|tok| !tok.is_empty())
}

/// MemberIndex returns the layer index a LayerMember token names, and
/// false when it is not a decimal integer.
pub fn member_index(tok: &str) -> Option<i64> {
    gostd::strconv::atoi(tok).ok()
}

/// LayerAt returns the first layer of layers whose Index is ix, as
/// read resolves a LayerMember index to a layer address.
pub fn layer_at(layers: &[Layer], ix: i64) -> Option<Layer> {
    layers.iter().find(|l| l.index == ix).cloned()
}

/// LayerPaint is a layer's colour as read shows it. None is a layer
/// with no colour (Color 255: its shapes keep their own colours);
/// Absent a row with no Color cell (nothing derived, nothing shown);
/// Underived a Color the document cannot resolve, which read leaves
/// out with a note. Otherwise Hex is the colour and, when
/// ColorTrans is a number (HasTrans), Trans its transparency in
/// percent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerPaint {
    pub hex: String,
    pub trans: f64,
    pub has_trans: bool,
    pub none: bool,
    pub absent: bool,
    pub underived: bool,
}

/// LayerColor returns layer l's colour as read shows it, resolving
/// Color through d (a stored #RRGGBB, an entry of the document's
/// colours, or an index of Visio's palette, doc.Document.Color) and
/// ColorTrans from a fraction to percent.
pub fn layer_color(d: &vsdx_doc::Document, l: &Layer) -> LayerPaint {
    match l.color.as_str() {
        "" => {
            return LayerPaint {
                absent: true,
                ..Default::default()
            };
        }
        NO_LAYER_COLOR => {
            return LayerPaint {
                none: true,
                ..Default::default()
            };
        }
        _ => {}
    }
    let Some(hex) = d.color(&l.color) else {
        return LayerPaint {
            underived: true,
            ..Default::default()
        };
    };
    // An empty color_trans is not a number either.
    let trans = vsdx_vsd::number(&l.color_trans);
    LayerPaint {
        hex,
        trans: trans.map_or(0.0, |v| v * 100.0),
        has_trans: trans.is_some(),
        ..Default::default()
    }
}
