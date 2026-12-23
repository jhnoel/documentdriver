use crate::*;
use gostd::{Error, Result};
use ooxml_edit::Path;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;
use vsdx_edit::EditCell;

/// picturePixelPt is the size of one image pixel in points: 96 pixels
/// per inch (docs/contract.md §3, Pictures).
pub(crate) const PICTURE_PIXEL_PT: f64 = 0.75;

/// not_checked refuses an image CheckImages did not read.
fn not_checked() -> Error {
    cli::err!(
        cli::CODE_INVALID_OPERATION,
        "image",
        "the image was not checked (CheckImages)"
    )
    .into()
}

impl ObjectAddSpec {
    /// runPicture adds a picture (object.add kind picture): a rect placed
    /// as box or pin gives (pin alone: the image's pixel size at 96 pixels
    /// per inch) is made a Foreign shape with the Img cells of its crop and
    /// a ForeignData that relates to its media part.
    pub(crate) fn run_picture(
        &self,
        ws: &vsdx_edit::Workspace,
        aliases: &BTreeMap<String, String>,
        units: &str,
        id_src: Rc<dyn ids::Source>,
    ) -> Result<(String, Vec<String>, Vec<String>, String)> {
        let img = self.img.borrow().clone().ok_or_else(not_checked)?;
        let input = resolve_image(ws, &img)?;
        let crop = crop_over(&self.crop.unwrap_or_default().0, [0.0; 4])?;
        let box_ = match (&self.box_, self.pin.as_deref()) {
            (Some(b), _) => b.clone(),
            (None, Some(&[x, y, ..])) => {
                let scale = if units == "in" {
                    vsdx_vsd::POINTS_PER_INCH as f64
                } else {
                    1.0
                };
                let [w, h] = input.px.map(|px| px as f64 * PICTURE_PIXEL_PT / scale);
                vec![x - w / 2.0, y - h / 2.0, w, h]
            }
            _ => {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    "pin",
                    "pin must hold finite numbers"
                )
                .into());
            }
        };
        let rect = ObjectAddSpec {
            at: self.at.clone(),
            as_: self.as_.clone(),
            name: self.name.clone(),
            geom: "rect".to_string(),
            box_: Some(box_),
            ..Default::default()
        };
        let out = rect.run_add(ws, aliases, units, id_src)?;
        if let Some(addr) = out.1.first() {
            make_picture(ws, addr, &input, &crop)?;
        }
        Ok(out)
    }
}

/// shape_node is the element of a loaded shape.
fn shape_node(st: &StyleShape, addr: &str) -> Result<Node> {
    st.node
        .ok_or_else(|| cli::err!(cli::CODE_NOT_FOUND, "at", "no {addr}: not found").into())
}

/// makePicture turns the new rect at addr into a picture of in with
/// crop.
pub(crate) fn make_picture(
    ws: &vsdx_edit::Workspace,
    addr: &str,
    in_: &ImageInput,
    crop: &[f64; 4],
) -> Result<()> {
    let a = vsdx_vsd::parse(addr)?;
    let st = load_style_shape(ws, &a, addr)?;
    let node = shape_node(&st, addr)?;
    let media = media_for(ws, in_)?;
    let rel_id = page_image_rel(ws, &st.part, &media)?;
    let w = style_number_cell(&st, vsdx_vsd::CELL_WIDTH).unwrap_or(0.0);
    let h = style_number_cell(&st, vsdx_vsd::CELL_HEIGHT).unwrap_or(0.0);
    let core = ws.core();
    let hd = core.target(&st.part, addr, &[node]);
    let own = Path(Vec::new());
    hd.set_attr(&own, "Type", vsdx_vsd::SHAPE_TYPE_FOREIGN)?;
    // The picture shows no fill and no line in any drawing: it stores
    // LinePattern 0 and FillPattern 0 itself (MS-VSDX visio.xsd
    // LinePattern_Type line 621, FillPattern_Type line 698, both cells of
    // ShapeSheet_Type, line 150), and refers to no style sheet: the
    // LineStyle, FillStyle and TextStyle attributes are optional
    // (ShapeSheet_Type, lines 508-510), so no style ID is assumed.
    for n in ["LineStyle", "FillStyle", "TextStyle"] {
        hd.remove_attr(&own, n)?;
    }
    // A picture has no connection points: nothing in MS-VSDX needs a
    // Connection section on a Foreign shape, and glue to a picture is
    // not a contract operation.
    let connection = node.elements_seq().find(|c| {
        c.local() == vsdx_vsd::ELEM_SECTION && attr_of(*c, "N") == vsdx_vsd::SECTION_CONNECTION
    });
    if let Some(c) = connection {
        hd.remove_node(c)?;
    }
    let none = |n: &str| EditCell {
        n: n.to_string(),
        v: "0".to_string(),
        ..Default::default()
    };
    let mut cells = vec![
        none(vsdx_vsd::CELL_LINE_PATTERN),
        none(vsdx_vsd::CELL_FILL_PATTERN),
    ];
    cells.extend(crop_cells(crop, w, h));
    // The Img cells and the ForeignData are written as one fragment
    // in the page's single-quote style.
    let mut frag = cells_xml(&cells);
    frag.extend(foreign_data_xml(in_.compression, &rel_id));
    for n in ws.parse(node, &frag)? {
        core.insert(&st.part, ooxml_edit::into(node), n, &[])?;
    }
    Ok(())
}

/// pictureNode is a picture shape in the working tree: its page part,
/// node and the ForeignData element.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PictureNode {
    pub(crate) part: String,
    pub(crate) node: Option<Node>,
    pub(crate) foreign: Option<Node>,
    pub(crate) root: Option<Node>,
}

/// page_part_of is the part of a's page in ws.Doc, which has the pages
/// earlier operations added (hunt7 #1); "" when the page has none.
fn page_part_of(ws: &vsdx_edit::Workspace, a: &vsdx_vsd::Address) -> String {
    let nth = usize::try_from(a.page_dup.saturating_sub(1)).unwrap_or(usize::MAX);
    ws.doc()
        .pages
        .borrow()
        .iter()
        .filter(|p| p.id == a.container)
        .nth(nth)
        .map(|p| p.part.clone())
        .unwrap_or_default()
}

/// loadPicture finds the picture at addr for image and crop, refusing
/// (operation_failed at field) a shape that is not a picture and a
/// picture a master instance inherits.
pub(crate) fn load_picture(
    ws: &vsdx_edit::Workspace,
    addr: &str,
    field: &str,
) -> Result<PictureNode> {
    let a = match vsdx_vsd::parse(addr) {
        Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE && !a.in_master => a,
        _ => {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{addr} is not a page shape"
            )
            .into());
        }
    };
    let missing =
        || -> Error { cli::err!(cli::CODE_NOT_FOUND, "at", "no {addr}: not found").into() };
    let part = page_part_of(ws, &a);
    if part.is_empty() {
        return Err(missing());
    }
    let t = ws.core().tree(&part).map_err(|e| {
        Error::of(vsdx_edit::Unreadable {
            target: addr.to_string(),
            detail: vsdx_doc::why(&e),
        })
    })?;
    let root = t.root().ok_or_else(missing)?;
    let node = ws
        .shape_in(&part, root, a.shape, a.dup)
        .ok_or_else(missing)?;
    let foreign = node
        .elements_seq()
        .filter(|c| c.local() == vsdx_vsd::ELEM_FOREIGN_DATA)
        .last()
        .filter(|f| {
            attr_of(node, "Type") == vsdx_vsd::SHAPE_TYPE_FOREIGN && !foreign_rel_id(*f).is_empty()
        });
    let Some(foreign) = foreign else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{addr} is not a picture: image and crop apply to pictures"
        )
        .into());
    };
    if node.attr("MasterShape").is_some() {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            field,
            "{addr} is a picture a master instance inherits"
        )
        .into());
    }
    Ok(PictureNode {
        part,
        node: Some(node),
        foreign: Some(foreign),
        root: Some(root),
    })
}

/// setPicture applies object.set image and crop: a new image relates
/// the picture to its media part (reused by hash), keeping every cell,
/// and releases the old one; a crop writes the Img cells. A value equal
/// to what read shows writes nothing.
pub(crate) fn set_picture(
    ws: &vsdx_edit::Workspace,
    s: &ObjectSetSpec,
    aliases: &BTreeMap<String, String>,
) -> Result<(Vec<String>, String)> {
    if s.image.is_none() && s.crop.is_none() {
        return Ok((Vec::new(), String::new()));
    }
    let addr = resolve_shape(&s.at, aliases)?;
    let field = if s.image.is_none() { "crop" } else { "image" };
    let pn = load_picture(ws, &addr, field)?;
    let PictureNode {
        part,
        node: Some(node),
        foreign: Some(foreign),
        root: Some(root),
    } = &pn
    else {
        return Ok((Vec::new(), String::new()));
    };
    let (node, foreign, root) = (*node, *foreign, *root);
    let mut wrote = false;
    if s.image.is_some() {
        let img = s.img.borrow().clone().ok_or_else(not_checked)?;
        let input = resolve_image(ws, &img)?;
        let media = media_for(ws, &input)?;
        let old_id = foreign_rel_id(foreign);
        let rel_id = page_image_rel(ws, part, &media)?;
        if rel_id != old_id {
            let rel = foreign
                .elements_seq()
                .filter(|c| c.local() == vsdx_vsd::ELEM_REL)
                .last();
            let hd = ws.core().target(part, &addr, &[node]);
            hd.set_node_attr(rel, "r:id", &rel_id)?;
            hd.set_node_attr(foreign, "CompressionType", input.compression)?;
            ws.release_rels(part, root, &[old_id])?;
            wrote = true;
        }
    }
    if let Some(CropSpec(given)) = &s.crop {
        let now = stored_crop(node);
        if now.is_none() && given.given().contains(&None) {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "crop",
                "read cannot show the picture's crop, so a side left out has no value to keep"
            )
            .with_hint("give left, top, right and bottom")
            .into());
        }
        let shown = |c: [f64; 4]| c.map(geom::format_num);
        let held = now.unwrap_or_default();
        if now.is_none() || shown(held) != shown(given.over(held)) {
            let crop = crop_over(given, held)?;
            let [w, h] = load_cells_only(&pn).unwrap_or_default();
            ws.set_cells(&addr, &crop_cells(&crop, w, h))?;
            wrote = true;
        }
    }
    Ok((if wrote { vec![addr] } else { Vec::new() }, String::new()))
}

/// The crop a picture's own Img cells hold, without the noise of the
/// division that gives it: no sides when it has none of them, None when
/// they are in another form.
fn stored_crop(node: Node) -> Option<[f64; 4]> {
    let cells = ["ImgWidth", "ImgHeight", "ImgOffsetX", "ImgOffsetY"].map(|n| cell_of(node, n));
    if cells.iter().all(Option::is_none) {
        return Some([0.0; 4]);
    }
    let formulas = cells.map(|c| c.and_then(|c| c.attr("F")).unwrap_or_default());
    let crop = vsdx_vsd::crop_of_formulas(&formulas)?;
    Some(crop.map(|v| (v * 1e9).round() / 1e9 + 0.0))
}

/// loadCellsOnly returns the picture's Width and Height in inches as
/// stored on its node.
pub(crate) fn load_cells_only(pn: &PictureNode) -> Option<[f64; 2]> {
    let number = |n: &str| vsdx_vsd::number(&attr_of(cell_of(pn.node?, n)?, "V"));
    Some([
        number(vsdx_vsd::CELL_WIDTH)?,
        number(vsdx_vsd::CELL_HEIGHT)?,
    ])
}

/// cellOf returns the direct Cell child of n named name.
pub(crate) fn cell_of(n: Node, name: &str) -> Option<Node> {
    n.elements_seq()
        .find(|c| c.local() == vsdx_vsd::ELEM_CELL && attr_of(*c, "N") == name)
}

/// attrOf returns attribute name of n, "" when absent.
pub(crate) fn attr_of(n: Node, name: &str) -> String {
    n.attr(name).unwrap_or_default().into_owned()
}

/// cellsXML writes cells as Cell elements with single-quoted attributes.
pub(crate) fn cells_xml(cells: &[EditCell]) -> Vec<u8> {
    let mut b = String::new();
    for c in cells {
        b.push_str(&format!("<Cell N='{}' V='{}'", c.n, c.v));
        if !c.f.is_empty() {
            b.push_str(&format!(" F='{}'", c.f));
        }
        b.push_str("/>");
    }
    b.into_bytes()
}
