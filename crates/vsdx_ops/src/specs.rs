use crate::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;

/// HelpInfo is one op's help data beyond its summary and fields: Rules
/// are its document-independent checks, each the message its check
/// method returns when the check is broken, and Refuses are its
/// document-dependent refusals from the closed list of
/// docs/vsdx-contract-draft.md section 3, one per line. Each spec file
/// holds its op's notes (the doc tags), rules and refuses as data and
/// registers them with registerHelp, so help <op> is generated from
/// the op's own file (chunk CC7).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HelpInfo {
    pub rules: Vec<String>,
    pub refuses: Vec<String>,
}

/// The registered help data by op name: each spec file's rules and
/// refusals.
static HELP_BY_OP: LazyLock<BTreeMap<&'static str, HelpInfo>> = LazyLock::new(|| {
    let own = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut out: BTreeMap<&'static str, HelpInfo> = [
        ("object.set", OBJECT_SET_RULES, OBJECT_SET_REFUSES),
        ("text.set", TEXT_SET_RULES, TEXT_SET_REFUSES),
        ("prop.add", PROP_ADD_RULES, PROP_ADD_REFUSES),
        ("prop.set", PROP_SET_RULES, PROP_SET_REFUSES),
        ("page.add", PAGE_ADD_RULES, PAGE_ADD_REFUSES),
        ("page.rename", PAGE_RENAME_RULES, PAGE_RENAME_REFUSES),
        ("page.set", PAGE_SET_RULES, PAGE_SET_REFUSES),
        ("object.group", OBJECT_GROUP_RULES, OBJECT_GROUP_REFUSES),
        (
            "object.ungroup",
            OBJECT_UNGROUP_RULES,
            OBJECT_UNGROUP_REFUSES,
        ),
        ("object.delete", OBJECT_DELETE_RULES, OBJECT_DELETE_REFUSES),
        (
            "object.duplicate",
            OBJECT_DUPLICATE_RULES,
            OBJECT_DUPLICATE_REFUSES,
        ),
        ("object.move", OBJECT_MOVE_RULES, OBJECT_MOVE_REFUSES),
        (
            "object.reorder",
            OBJECT_REORDER_RULES,
            OBJECT_REORDER_REFUSES,
        ),
        ("page.delete", PAGE_DELETE_RULES, PAGE_DELETE_REFUSES),
        ("page.reorder", PAGE_REORDER_RULES, PAGE_REORDER_REFUSES),
        ("prop.delete", PROP_DELETE_RULES, PROP_DELETE_REFUSES),
        ("text.replace", TEXT_REPLACE_RULES, TEXT_REPLACE_REFUSES),
    ]
    .into_iter()
    .map(|(name, rules, refuses)| {
        (
            name,
            HelpInfo {
                rules: own(rules),
                refuses: own(refuses),
            },
        )
    })
    .collect();
    out.insert(
        "object.add",
        HelpInfo {
            rules: object_add_rules(),
            refuses: own(OBJECT_ADD_REFUSES),
        },
    );
    out.insert(
        "document.set_properties",
        HelpInfo {
            rules: set_properties_rules(),
            refuses: own(SET_PROPERTIES_REFUSES),
        },
    );
    out
});

/// HelpFor returns the help data of the op named name and whether one
/// is registered.
pub fn help_for(name: &str) -> Option<HelpInfo> {
    HELP_BY_OP.get(name).cloned()
}

/// htmlRule is the rules line for the html check (checkHTML): its
/// messages come from the text grammar, so one line names the grammar
/// instead of enumerating its errors.
pub(crate) const HTML_RULE: &str = "html must be in the text grammar (help html)";

/// ObjectAddSpec is object.add: a shape from a master (Master) or a
/// master-less shape (Geom "rect" or "ellipse"), or a master-less
/// connector (Kind "connector" with From/To or glue), at a page or
/// group, with optional text and name.
#[derive(Clone, Default, godrive::Plan)]
pub struct ObjectAddSpec {
    #[tag(
        json = "at",
        doc = "A page or group address as read shows it (page0 or page0/s1), or $name."
    )]
    pub at: String,
    #[tag(
        json = "as,omitempty",
        plan = "optional",
        doc = "A name for the new shape; later operations write $name for it."
    )]
    pub as_: String,
    #[tag(
        json = "kind,omitempty",
        plan = "optional",
        doc = "connector for a master-less straight connector, picture for a picture; absent for a shape.",
        enum_ = "connector,picture"
    )]
    pub kind: String,
    #[tag(
        json = "master,omitempty",
        plan = "optional",
        doc = "A master address (master2), or the master's name or name_u as read shows it when no other master has it."
    )]
    pub master: String,
    #[tag(
        json = "geom,omitempty",
        plan = "optional",
        doc = "rect or ellipse (placed by box or pin), or polyline or curve (placed by points), for a master-less shape.",
        enum_ = "rect,ellipse,polyline,curve"
    )]
    pub geom: String,
    #[tag(
        json = "points,omitempty",
        plan = "optional",
        doc = "A polyline's or curve's points [[x, y], ...] in view points (or the plan's units), y down, as read shows points; the shape's box is their bounds. A curve passes through every point (a Catmull-Rom spline stored as RelCubBezTo rows).",
        type_ = "list of list of 2 numbers"
    )]
    pub points: Option<Vec<Vec<f64>>>,
    #[tag(
        json = "closed,omitempty",
        plan = "optional",
        doc = "true: the polyline or curve returns to its first point and may be filled; absent or false: an open path, which takes line begin and end arrowheads, as read shows closed."
    )]
    pub closed: bool,
    #[tag(
        json = "paths,omitempty",
        plan = "optional",
        doc = "Several paths of one polyline or curve, in place of points and closed: [{points, closed}, ...], each as points and closed are, as read shows paths (one Geometry section each, e.g. a hatch of disjoint lines with one line style). The shape's box is the bounds of every path; it may be filled when one path is closed, and takes no arrowheads."
    )]
    pub paths: Vec<PathSpec>,
    #[tag(
        json = "box,omitempty",
        plan = "optional",
        doc = "[x, y, width, height] in view points, y down, as read shows box; for a 2-D master or geom shape.",
        type_ = "list of 4 numbers"
    )]
    pub box_: Option<Vec<f64>>,
    #[tag(
        json = "pin,omitempty",
        plan = "optional",
        doc = "[x, y], the centre in view points (input only: read shows box); for a 2-D master or geom shape. Without box, a geom shape is 72 x 72 pt and a master instance takes the master's size.",
        type_ = "list of 2 numbers"
    )]
    pub pin: Option<Vec<f64>>,
    #[tag(
        json = "name,omitempty",
        plan = "optional",
        doc = "The shape's name, as read shows name."
    )]
    pub name: String,
    #[tag(
        json = "html,omitempty",
        plan = "optional",
        doc = "The shape's text as HTML (help html), as read shows html."
    )]
    pub html: Option<String>,
    #[tag(
        json = "fill,omitempty",
        plan = "optional",
        doc = "\"none\", a colour as \"#RRGGBB\" for a solid fill, or a pattern fill {pattern, hex, bg}, as read shows fill: pattern a name (hatch_up, hatch_down, grid, cross_hatch, horizontal, vertical, dots, hatch_up_fine, hatch_down_fine, grid_fine, cross_hatch_fine, horizontal_fine, vertical_fine) or a FillPattern number 2 to 24, hex the pattern colour (default #000000), bg the background, a colour or \"none\" (default \"none\": clear)."
    )]
    pub fill: Option<PaintSpec>,
    #[tag(
        json = "line,omitempty",
        plan = "optional",
        doc = "\"none\" or {width, color, dash, begin, end}, as read shows line; color is \"#RRGGBB\"; dash is the LinePattern number as a number or string; begin and end (connectors, open polylines and open curves) are the arrowheads at from and to: \"none\", a name (triangle, stealth, dot: a filled circle centred on the end), a built-in arrow index \"1\" to \"45\" (read shows the index for arrows other than 4, 5 and 10), or {arrow, size}, size 0 to 6."
    )]
    pub line: Option<LineSpec>,
    #[tag(
        json = "from,omitempty",
        plan = "optional",
        doc = "[x, y] begin end in view points, as read shows from; for a connector or 1-D master.",
        type_ = "list of 2 numbers"
    )]
    pub from: Option<Vec<f64>>,
    #[tag(
        json = "to,omitempty",
        plan = "optional",
        doc = "[x, y] end end in view points, as read shows to; for a connector or 1-D master.",
        type_ = "list of 2 numbers"
    )]
    pub to: Option<Vec<f64>>,
    #[tag(
        json = "from_glue,omitempty",
        plan = "optional",
        doc = "s12:3 (points count from 1) or s12:top, s12 for the whole shape, or $name in its place."
    )]
    pub from_glue: String,
    #[tag(
        json = "to_glue,omitempty",
        plan = "optional",
        doc = "s12:3 (points count from 1) or s12:top, s12 for the whole shape, or $name in its place."
    )]
    pub to_glue: String,
    #[tag(
        json = "shadow,omitempty",
        plan = "optional",
        doc = "\"none\" or {color, transparency, offset} (shapes and groups): color \"#RRGGBB\", transparency 0 to 100 percent, offset [dx, dy] in points (or the plan's units), y down. On an object with no shadow all three are needed."
    )]
    pub shadow: Option<ShadowSpec>,
    #[tag(
        json = "image,omitempty",
        plan = "optional",
        doc = "A picture's image: a local PNG or JPEG file path (absolute, or relative to the working directory), or a media part as read shows image (/visio/media/image1.png)."
    )]
    pub image: String,
    #[tag(
        json = "crop,omitempty",
        plan = "optional",
        doc = "What a picture hides at each side, in percent of the image, as read shows crop: one number for all four sides, or an object of any of left, top, right and bottom. Each is 0 to under 100, and so are left + right and top + bottom; 0 on every side is no crop.",
        type_ = "list of 4 numbers"
    )]
    pub crop: Option<cli::Sides>,
    #[tag(
        json = "text_block,omitempty",
        plan = "optional",
        doc = "The text block: {box, angle, valign, insets, background}, any non-empty subset, as read shows text_block; box [x, y, width, height] the block's place on the page in view points (or the plan's units), y down, before rotation, as an object's box (TxtPinX, TxtPinY, TxtWidth, TxtHeight, TxtLocPinX, TxtLocPinY); angle the text's angle on the page in degrees, as rot (TxtAngle); valign top, middle or bottom (VerticalAlign); insets the space around the text; background \"none\", \"#RRGGBB\", or {hex, transparency} with transparency 0 to 100 percent (TextBkgnd, TextBkgndTrans). Members left out keep their value. LibreOffice draws valign and insets, and the background only behind the letters and opaque (help render)."
    )]
    pub text_block: Option<TextBlockSpec>,
    #[tag(
        json = "hyperlinks,omitempty",
        plan = "optional",
        doc = "The shape's hyperlinks as read shows hyperlinks, replacing the shape's own: [{name, address, sub_address, description, extra_info, frame, sort_key, new_window, default, invisible}, ...], every member optional; name the row name (ASCII letters, digits and _, not starting with a digit; default Row_1, Row_2, ... by place); address a URL with scheme http, https, mailto or tel (a file path and every other scheme are refused as a new address; what the shape already stores is kept as read shows it); sub_address a place in the target document (a page, or page/shape); no control characters; [] removes them. On a shape whose master has hyperlinks only the list read shows (a no-op) is taken."
    )]
    pub hyperlinks: Option<Vec<HyperlinkSpec>>,
    #[tag(
        json = "layers,omitempty",
        plan = "optional",
        doc = "The layers the shape belongs to, as read shows layers: layer addresses of the shape's page as read shows them (or $name followed by the layer suffix, for a page an earlier op added), replacing its membership (stored as the LayerMember indices); [] takes it off every layer. The set read shows, in any order, is a no-op."
    )]
    pub layers: Option<Vec<String>>,
    /// the checked image (CheckImages)
    pub(crate) img: RefCell<Option<Rc<ImageInput>>>,
}

impl Runner for ObjectAddSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// ObjectSetSpec is object.set (the fields create and P2 share first).
#[derive(Clone, Default, godrive::Plan)]
pub struct ObjectSetSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name."
    )]
    pub at: String,
    #[tag(
        json = "box,omitempty",
        plan = "optional",
        doc = "[x, y, width, height] in view points, y down, as read shows box.",
        type_ = "list of 4 numbers"
    )]
    pub box_: Option<Vec<f64>>,
    #[tag(
        json = "rot,omitempty",
        plan = "optional",
        doc = "Rotation in degrees, as read shows rot."
    )]
    pub rot: Option<f64>,
    #[tag(
        json = "flip_h,omitempty",
        plan = "optional",
        doc = "Flip horizontally, as read shows flip_h."
    )]
    pub flip_h: Option<bool>,
    #[tag(
        json = "flip_v,omitempty",
        plan = "optional",
        doc = "Flip vertically, as read shows flip_v."
    )]
    pub flip_v: Option<bool>,
    #[tag(
        json = "name,omitempty",
        plan = "optional",
        doc = "The shape's name, as read shows name."
    )]
    pub name: Option<String>,
    #[tag(
        json = "fill,omitempty",
        plan = "optional",
        doc = "\"none\", a colour as \"#RRGGBB\" for a solid fill, or a pattern fill {pattern, hex, bg}, as read shows fill: pattern a name (hatch_up, hatch_down, grid, cross_hatch, horizontal, vertical, dots, hatch_up_fine, hatch_down_fine, grid_fine, cross_hatch_fine, horizontal_fine, vertical_fine) or a FillPattern number 2 to 24, hex the pattern colour (default #000000), bg the background, a colour or \"none\" (default \"none\": clear)."
    )]
    pub fill: Option<PaintSpec>,
    #[tag(
        json = "line,omitempty",
        plan = "optional",
        doc = "\"none\" or {width, color, dash, begin, end}, as read shows line; color is \"#RRGGBB\"; dash is the LinePattern number as a number or string; begin and end (connectors, open polylines and open curves) are the arrowheads at from and to: \"none\", a name (triangle, stealth, dot: a filled circle centred on the end), a built-in arrow index \"1\" to \"45\" (read shows the index for arrows other than 4, 5 and 10), or {arrow, size}, size 0 to 6."
    )]
    pub line: Option<LineSpec>,
    #[tag(
        json = "from,omitempty",
        plan = "optional",
        doc = "[x, y] begin end in view points, as read shows from; for a connector.",
        type_ = "list of 2 numbers"
    )]
    pub from: Option<Vec<f64>>,
    #[tag(
        json = "to,omitempty",
        plan = "optional",
        doc = "[x, y] end end in view points, as read shows to; for a connector.",
        type_ = "list of 2 numbers"
    )]
    pub to: Option<Vec<f64>>,
    #[tag(
        json = "from_glue,omitempty",
        plan = "optional",
        doc = "s12:3 (points count from 1) or s12:top, s12 for the whole shape, $name in its place, or none."
    )]
    pub from_glue: Option<String>,
    #[tag(
        json = "to_glue,omitempty",
        plan = "optional",
        doc = "s12:3 (points count from 1) or s12:top, s12 for the whole shape, $name in its place, or none."
    )]
    pub to_glue: Option<String>,
    #[tag(
        json = "shadow,omitempty",
        plan = "optional",
        doc = "\"none\" or {color, transparency, offset} (shapes and groups): color \"#RRGGBB\", transparency 0 to 100 percent, offset [dx, dy] in points (or the plan's units), y down. On an object with no shadow all three are needed."
    )]
    pub shadow: Option<ShadowSpec>,
    #[tag(
        json = "image,omitempty",
        plan = "optional",
        doc = "A picture's image: a local PNG or JPEG file path (absolute, or relative to the working directory), or a media part as read shows image (/visio/media/image1.png)."
    )]
    pub image: Option<String>,
    #[tag(
        json = "crop,omitempty",
        plan = "optional",
        doc = "What a picture hides at each side, in percent of the image, as read shows crop: one number for all four sides, or an object of any of left, top, right and bottom. Each is 0 to under 100, and so are left + right and top + bottom; 0 on every side is no crop.",
        type_ = "list of 4 numbers"
    )]
    pub crop: Option<cli::Sides>,
    #[tag(
        json = "text_block,omitempty",
        plan = "optional",
        doc = "The text block: {box, angle, valign, insets, background}, any non-empty subset, as read shows text_block; box [x, y, width, height] the block's place on the page in view points (or the plan's units), y down, before rotation, as an object's box (TxtPinX, TxtPinY, TxtWidth, TxtHeight, TxtLocPinX, TxtLocPinY); angle the text's angle on the page in degrees, as rot (TxtAngle); valign top, middle or bottom (VerticalAlign); insets the space around the text; background \"none\", \"#RRGGBB\", or {hex, transparency} with transparency 0 to 100 percent (TextBkgnd, TextBkgndTrans). Members left out keep their value. LibreOffice draws valign and insets, and the background only behind the letters and opaque (help render)."
    )]
    pub text_block: Option<TextBlockSpec>,
    #[tag(
        json = "hyperlinks,omitempty",
        plan = "optional",
        doc = "The shape's hyperlinks as read shows hyperlinks, replacing the shape's own: [{name, address, sub_address, description, extra_info, frame, sort_key, new_window, default, invisible}, ...], every member optional; name the row name (ASCII letters, digits and _, not starting with a digit; default Row_1, Row_2, ... by place); address a URL with scheme http, https, mailto or tel (a file path and every other scheme are refused as a new address; what the shape already stores is kept as read shows it); sub_address a place in the target document (a page, or page/shape); no control characters; [] removes them. On a shape whose master has hyperlinks only the list read shows (a no-op) is taken."
    )]
    pub hyperlinks: Option<Vec<HyperlinkSpec>>,
    #[tag(
        json = "layers,omitempty",
        plan = "optional",
        doc = "The layers the shape belongs to, as read shows layers: layer addresses of the shape's page as read shows them (or $name followed by the layer suffix, for a page an earlier op added), replacing its membership (stored as the LayerMember indices); [] takes it off every layer. The set read shows, in any order, is a no-op."
    )]
    pub layers: Option<Vec<String>>,
    /// the checked image (CheckImages)
    pub(crate) img: RefCell<Option<Rc<ImageInput>>>,
}

impl Runner for ObjectSetSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// PaintSpec is a fill: "none", "#RRGGBB" (solid), or a
/// pattern fill {"pattern", "hex", "bg"}, as read shows it. After
/// decoding, Pattern is the stored FillPattern number ("" for solid),
/// Hex the colour (a pattern's defaults to #000000), and a pattern's
/// background is BgNone (the default) or BgHex.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PaintSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "Hex")]
    pub hex: String,
    #[tag(go = "Pattern")]
    pub pattern: String,
    #[tag(go = "BgNone")]
    pub bg_none: bool,
    #[tag(go = "BgHex")]
    pub bg_hex: String,
}

/// PathSpec is one path of a polyline or curve of several paths: its
/// points [[x, y], ...] in the plan's units, y down, and whether it is
/// closed.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct PathSpec {
    #[tag(go = "Points")]
    pub points: Vec<Vec<f64>>,
    #[tag(go = "Closed")]
    pub closed: bool,
}

impl PathSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Path",
            fields: vec![
                cli::field_doc(
                    "points",
                    "!list of list of 2 numbers",
                    "[[x, y], ...], y down.",
                ),
                cli::field_doc("closed", "boolean", "The path returns to its first point."),
            ],
            forms: &[],
        }
    }

    /// HelpType names PathSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "object".into()
    }
}

impl PaintSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Fill",
            fields: vec![
                cli::field_doc(
                    "hex",
                    "string",
                    "The colour as \"#RRGGBB\" (RRGGBB and #RGB are taken too), or a pattern's lines (#000000 when left out). A fill of one colour is also written as the string alone, as read shows it.",
                ),
                cli::field_doc(
                    "pattern",
                    "hatch_up|hatch_down|grid|cross_hatch|horizontal|vertical|dots|hatch_up_fine|hatch_down_fine|grid_fine|cross_hatch_fine|horizontal_fine|vertical_fine or integer",
                    "A pattern by its name, or by its FillPattern number, 2 to 24.",
                ),
                color_doc(
                    "bg",
                    "What is behind the pattern: \"none\", the default, or ",
                ),
            ],
            forms: &[(&["hex"], &[]), (&["pattern"], &["hex", "bg"])],
        }
    }

    /// HelpType names PaintSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "string or object".into()
    }
}

impl LineSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Line",
            fields: vec![
                cli::field_doc("width", "number", "The width, 0 or more, in points or the plan's units."),
                color_doc("color", ""),
                cli::field_doc("dash", "string or integer", "The line pattern's number: 1 is solid, 2 dashed, 3 dotted, 4 dash and dot."),
                cli::field_doc("begin", "string or object", "The arrowhead at from: \"none\", triangle, stealth, dot, or an arrow's number as a string, \"1\" to \"45\".").holding("LineEnd", vec![cli::field_doc("arrow", "!string", "triangle, stealth, dot, none, or the number."), cli::field_doc("size", "integer", "0 to 6.")]),
                cli::field_doc("end", "string or object", "The same at to.").holding("LineEnd", vec![cli::field_doc("arrow", "!string", "triangle, stealth, dot, none, or the number."), cli::field_doc("size", "integer", "0 to 6.")]),
            ],
            forms: &[],
        }
    }

    /// HelpType names LineSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "object|\"none\"".into()
    }
}

/// LineSpec is a line: "none" or {width, color, dash, begin, end}.
#[derive(Clone, Default, godrive::Plan)]
pub struct LineSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "Width")]
    pub width: Option<f64>,
    #[tag(go = "Color")]
    pub color: String,
    #[tag(go = "Dash")]
    pub dash: String,
    /// Begin and End are the arrowheads at a connector's from and to
    /// ends (docs/contract.md §3, Line ends); nil leaves the end alone.
    #[tag(go = "Begin")]
    pub begin: Option<Rc<LineEndSpec>>,
    #[tag(go = "End")]
    pub end: Option<Rc<LineEndSpec>>,
}

/// LineEndSpec is one arrowhead: "none", a name, or {arrow, size}.
/// Arrow is the name or index string as given; Size nil keeps the size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineEndSpec {
    pub arrow: String,
    pub size: Option<f64>,
}

/// ShadowSpec is a shadow: "none" or {color, transparency, offset},
/// each member nil (or "") when left out.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ShadowSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "Color")]
    pub color: String,
    #[tag(go = "Transparency")]
    pub transparency: Option<f64>,
    #[tag(go = "Offset")]
    pub offset: Vec<f64>,
}

impl ShadowSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Shadow",
            fields: vec![
                color_doc("color", ""),
                cli::field_doc("transparency", "number", "0 to 100 percent."),
                cli::field_doc("offset", "list of 2 numbers", "[dx, dy], y down."),
            ],
            forms: &[],
        }
    }

    /// HelpType names ShadowSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "object|\"none\"".into()
    }
}

/// TextBlockSpec is a text block: Box [x, y, width, height] its place
/// on the page in the plan's units, y down, before rotation, and Angle
/// its baseline's angle in degrees (nil leaves each); VAlign "top",
/// "middle" or "bottom" ("" leaves it), Insets in the plan's units (nil,
/// and a side it does not give, leave them), and Background (nil leaves it).
#[derive(Clone, Default, godrive::Plan)]
pub struct TextBlockSpec {
    #[tag(go = "Box")]
    pub box_: Vec<f64>,
    #[tag(go = "Angle")]
    pub angle: Option<f64>,
    #[tag(go = "VAlign")]
    pub v_align: String,
    #[tag(go = "Insets")]
    pub insets: Option<cli::Sides>,
    #[tag(go = "Background")]
    pub background: Option<Rc<ClearColorSpec>>,
}

impl TextBlockSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "TextBlock",
            fields: vec![
                cli::field_doc(
                    "box",
                    "list of 4 numbers",
                    "[x, y, width, height] on the page, before rotation.",
                ),
                cli::field_doc(
                    "angle",
                    "number",
                    "The text's angle on the page, in degrees.",
                ),
                cli::field_doc(
                    "valign",
                    "top|middle|bottom",
                    "Where the text stands in the block.",
                ),
                sides_doc(
                    "insets",
                    "The space between the block's edges and the text, 0 or more, in points or the plan's units.",
                ),
                clear_color_doc("background", "What is behind the text"),
            ],
            forms: &[],
        }
    }

    /// HelpType names TextBlockSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "object".into()
    }
}

/// ClearColorSpec is a colour that may be partly transparent, a text
/// background or a layer's colour: None ("none"), or Hex "#RRGGBB" (upper
/// case) with its Transparency in percent (0 when None).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClearColorSpec {
    pub none: bool,
    pub hex: String,
    pub transparency: Option<f64>,
}

/// COLOR is how help describes a field that holds a plain colour.
const COLOR: &str = "#RRGGBB, as read shows it; RRGGBB, #RGB and {\"hex\": ...} are taken too";

/// The fields of a colour given as an object.
fn color_fields(transparency: bool) -> Vec<cli::FieldDoc> {
    let mut fields = vec![cli::field_doc("hex", "!string", "The colour, #RRGGBB.")];
    if transparency {
        fields.push(cli::field_doc(
            "transparency",
            "number",
            "0, opaque, to 100 percent; 0 when left out.",
        ));
    }
    fields
}

/// The help of a field that holds a ClearColorSpec: what "none" does and
/// what the colour is of.
pub(crate) fn clear_color_doc(name: &'static str, doc: &str) -> cli::FieldDoc {
    let doc =
        format!("{doc}: \"none\", a colour ({COLOR}), or an object when it is partly transparent.");
    cli::field_doc(name, "string or object", &doc).holding("ClearColor", color_fields(true))
}

/// The help of a field that holds a value for each side of a box.
fn sides_doc(name: &'static str, doc: &str) -> cli::FieldDoc {
    let doc = format!(
        "{doc} One number for all four sides, or an object of any of them; a side left out keeps its value."
    );
    let sides = cli::Sides::default();
    cli::field_doc(name, &sides.help_type(), &doc).holding("Sides", sides.help_object().fields)
}

/// The help of a field that holds a plain colour.
fn color_doc(name: &'static str, doc: &str) -> cli::FieldDoc {
    cli::field_doc(name, "string or object", &format!("{doc}{COLOR}."))
        .holding("Color", color_fields(false))
}

/// TextSetSpec is text.set: replace a shape's tried text with HTML.
/// Delete lists field addresses of the shape's shown text that the
/// HTML does not send back; a listed field is removed from the Text
/// and its Field row deleted (contract section 7, chunk CC11).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextSetSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name."
    )]
    pub at: String,
    #[tag(
        json = "html",
        doc = "Replacement text as HTML (help html), as read shows html."
    )]
    pub html: String,
    #[tag(
        json = "delete,omitempty",
        plan = "optional",
        doc = "Field addresses ({field-address}) or $name of shown fields the HTML does not send back."
    )]
    pub delete: Vec<String>,
}

impl Runner for TextSetSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// PropAddSpec is prop.add.
#[derive(Clone, Default, godrive::Plan)]
pub struct PropAddSpec {
    #[tag(
        json = "at",
        doc = "A shape address as read shows it (page0/s1), or $name."
    )]
    pub at: String,
    #[tag(
        json = "name",
        doc = "The row name: ASCII letters, digits and _, not starting with a digit, as read shows it in props."
    )]
    pub name: String,
    #[tag(
        json = "label,omitempty",
        plan = "optional",
        doc = "The row's label, as read shows label; absent means name."
    )]
    pub label: String,
    #[tag(
        json = "type",
        doc = "The row's type, as read shows type.",
        enum_ = "string,number,boolean,date,duration,currency,fixed_list,variable_list"
    )]
    pub type_: String,
    #[tag(
        json = "value,omitempty",
        plan = "optional",
        doc = "In the form read shows for the type: string, number, boolean, date {date: YYYY-MM-DDThh:mm:ss}, duration text, or a list item's text."
    )]
    pub value: gostd::json::Value,
    #[tag(
        json = "format,omitempty",
        plan = "optional",
        doc = "For fixed_list and variable_list the ;-separated choices, as read shows format."
    )]
    pub format: String,
}

impl Runner for PropAddSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// PropSetSpec is prop.set.
#[derive(Clone, Default, godrive::Plan)]
pub struct PropSetSpec {
    #[tag(
        json = "at",
        doc = "A shape data row address ({prop-address}) or $name."
    )]
    pub at: String,
    #[tag(
        json = "value",
        doc = "In the form read shows for the row's type: string, number, boolean, date {date: YYYY-MM-DDThh:mm:ss}, duration text, or a list item's text."
    )]
    pub value: gostd::json::Value,
}

impl Runner for PropSetSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// PageAddSpec is page.add: appended, or before/after To.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct PageAddSpec {
    #[tag(json = "name", doc = "The new page's name, as read shows it.")]
    pub name: String,
    #[tag(
        json = "as,omitempty",
        plan = "optional",
        doc = "A name for the new page; later operations write $name for it."
    )]
    pub as_: String,
    #[tag(
        json = "to,omitempty",
        plan = "optional",
        doc = "The page the new one goes before or after, its address as read shows it, with position; with neither, a foreground page goes after the last foreground page and a background page at the end."
    )]
    pub to: String,
    #[tag(
        json = "position,omitempty",
        plan = "optional",
        doc = "Before or after to.",
        enum_ = "before,after"
    )]
    pub position: String,
    #[tag(
        json = "size,omitempty",
        plan = "optional",
        doc = "[width, height] in points, or the plan's units, as read shows size.",
        type_ = "list of 2 numbers"
    )]
    pub size: Option<Vec<f64>>,
    #[tag(
        json = "orientation,omitempty",
        plan = "optional",
        doc = "portrait or landscape, as read shows orientation.",
        enum_ = "portrait,landscape"
    )]
    pub orientation: String,
    #[tag(
        json = "background,omitempty",
        plan = "optional",
        doc = "true: a background page; false: a foreground page, as read shows background."
    )]
    pub background: Option<bool>,
    #[tag(
        json = "background_page,omitempty",
        plan = "optional",
        doc = "A background page's address for this page to use, as read shows background_page."
    )]
    pub background_page: String,
}

impl Runner for PageAddSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// PageRenameSpec is page.rename.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct PageRenameSpec {
    #[tag(
        json = "at",
        doc = "A page address as read shows it (page0), or $name."
    )]
    pub at: String,
    #[tag(json = "name", doc = "The page's new name, as read shows it.")]
    pub name: String,
}

impl Runner for PageRenameSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// PageSetSpec is page.set: orientation and/or size (decision 6),
/// background, and the page's layers.
#[derive(Clone, Default, godrive::Plan)]
pub struct PageSetSpec {
    #[tag(
        json = "at",
        doc = "A page address as read shows it (page0), or $name."
    )]
    pub at: String,
    #[tag(
        json = "size,omitempty",
        plan = "optional",
        doc = "[width, height] in points, or the plan's units, as read shows size.",
        type_ = "list of 2 numbers"
    )]
    pub size: Option<Vec<f64>>,
    #[tag(
        json = "orientation,omitempty",
        plan = "optional",
        doc = "portrait or landscape, as read shows orientation.",
        enum_ = "portrait,landscape"
    )]
    pub orientation: String,
    #[tag(
        json = "background,omitempty",
        plan = "optional",
        doc = "true: a background page; false: a foreground page, as read shows background."
    )]
    pub background: Option<bool>,
    #[tag(
        json = "background_page,omitempty",
        plan = "optional",
        doc = "A background page's address for this page to use, as read shows background_page, or \"none\"."
    )]
    pub background_page: String,
    #[tag(
        json = "layers,omitempty",
        plan = "optional",
        doc = "The page's layers as read shows layers, replacing them: [{id, name, index, visible, print, lock, color}, ...]. An entry with index is that layer, and name renames it (its members stay), visible, print, lock and color set it, and members left out keep their value; id is taken as read shows it and not used. An entry without index is a new layer, added after the others with the next index; name is needed, visible and print default to true, lock to false, and it has no colour. color is the colour Visio draws the layer's shapes in: none (the shapes' own colours, stored as Color 255), \"#RRGGBB\", or an object {hex, transparency} with transparency 0 to 100 percent, as read shows it. A layer left out is deleted, and objects on it leave it. A list in another order than read's (or with a new layer before a kept one, or deleting a layer below one that stays) renumbers the layers 0, 1, ... in the list's order and rewrites every membership that names a renumbered layer, so objects stay on the same layers by name."
    )]
    pub layers: Option<Vec<LayerSpec>>,
}

impl Runner for PageSetSpec {
    fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &BTreeMap<String, String>,
        units: &str,
        ids: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        self.run(ws, aliases, units, ids)
    }
}

/// objectAddRules are object.add's document-independent checks, in the
/// order checkObjectAdd and checkHTML return them; help prints them
/// as rules:. Chunk CC7.
pub(crate) fn object_add_rules() -> Vec<String> {
    let before = [
        "at must be a page or shape address or $name",
        "as must match [A-Za-z_][A-Za-z0-9_]*",
        "kind must be connector or picture",
        "image and crop go with kind picture",
        "picture takes no master, geom, fill, line, html, shadow, from, to, from_glue, to_glue or text_block",
        "picture needs image",
        "geom must be rect, ellipse, polyline or curve",
    ];
    let after = [
        "master must be a master address or a master name",
        "object.add takes master or geom, not both",
        "connector takes no master",
        "connector takes no geom",
        "object.add needs master, geom or kind connector",
        "connector takes no box",
        "connector takes no pin",
        "shape takes no from",
        "shape takes no to",
        "shape takes no from_glue",
        "shape takes no to_glue",
        "shape needs box or pin",
        "shape takes box or pin, not both",
        BOX_RULE,
        "pin must be two numbers",
        "from must be two numbers",
        "to must be two numbers",
        "connector needs from or from_glue",
        "connector needs to or to_glue",
        "from_glue must be s12:3, s12:top, s12 or $name:3",
        "to_glue must be s12:3, s12:top, s12 or $name:3",
        HTML_RULE,
    ];
    before
        .iter()
        .chain(PATH_ADD_RULES)
        .chain(&after)
        .map(|s| s.to_string())
        .collect()
}

/// objectAddRefuses are object.add's document-dependent refusals, one
/// per line. Chunk CC7.
pub(crate) static OBJECT_ADD_REFUSES: &[&str] = &[
    "masters and stencils: at names a master shape; masters are read only, and stencils cannot be edited",
    "containers/lists/callouts: at is a container, list or callout (User.msvStructureType)",
    "scaled-page geometry: geometry is not edited on a page with a drawing scale",
    "a master name several masters have (ambiguous; the hint gives their addresses)",
    "a 1-D master given box or pin, or a 2-D master given from, to, from_glue or to_glue",
    "a connector whose ends coincide",
    "whole-shape glue on a connector without the dynamic glue cells",
    "hyperlinks on an instance of a master that stores Hyperlink rows (only the master's list, a no-op, is taken)",
    "layers naming a layer of another page (layers[i]); a layer the page lacks is not_found",
    NO_FREE_SHAPE_ID,
];

/// objectSetRules are object.set's document-independent checks, in the
/// order checkObjectSet returns them. Chunk CC7. CC10 removed the
/// "connector takes from or from_glue, not both" check, so it is not
/// listed here.
pub(crate) static OBJECT_SET_RULES: &[&str] = &[
    "at must be a shape address or $name",
    "box must be four numbers",
    "from must be two numbers",
    "to must be two numbers",
    "from_glue must be s12:3, s12:top, s12, $name:3 or none",
    "to_glue must be s12:3, s12:top, s12, $name:3 or none",
    "object.set needs a field to set",
];

/// objectSetRefuses are object.set's document-dependent refusals, one
/// per line. Chunk CC7.
pub(crate) static OBJECT_SET_REFUSES: &[&str] = &[
    "formula-bound cells: a cell bound to a formula vsdx does not evaluate (a group member's cell bound to its own group's size, Sheet.<group>!Width*k or Height*k, is not refused: it gets its new value and the formula goes)",
    "box or text_block box with a width or height that is not positive, unless it is the box read shows (a no-op): invalid_operation",
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "a member of a container or list (Relationships DEPENDSON): its geometry is not edited in v1",
    "scaled-page geometry: geometry is not edited on a page with a drawing scale",
    "masters and stencils: a master shape (masters cannot be edited) or a shape in a stencil (stencils cannot be edited)",
    "both-ends-glued move: a connector glued at both ends cannot be moved (set from_glue or to_glue to none first)",
    "whole-shape glue on a connector without the dynamic glue cells",
    "from/to or glue on a 2-D shape, or box, rot or flips on a 1-D connector",
    "fill and line on a picture or other read-only kind (Foreign or guide shape)",
    "hyperlinks on an instance whose master stores Hyperlink rows (only the list read shows, a no-op, is taken)",
    "hyperlinks on a shape whose own Hyperlink cells are bound to formulas, or on a guide shape",
    "layers naming a layer of another page (layers[i]), or on a shape whose own LayerMember is bound to a formula; a layer the page lacks is not_found",
];

/// textSetRules are text.set's document-independent checks, in the
/// order checkTextSet and checkHTML return them. Chunk CC7.
pub(crate) static TEXT_SET_RULES: &[&str] = &[
    "at must be a shape address or $name",
    "delete must list field addresses or $name",
    "html must be in the text grammar (help html)",
];

/// textSetRefuses are text.set's document-dependent refusals, one per
/// line. Chunk CC7.
pub(crate) static TEXT_SET_REFUSES: &[&str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: a master shape (masters cannot be edited) or a shape in a stencil (stencils cannot be edited)",
    "text on a picture or other read-only kind (Foreign or guide shape)",
];

/// propAddRules are prop.add's document-independent checks, in the
/// order checkPropAdd and checkPropRules return them, including the
/// ASCII name rule of CC8. Chunk CC7.
pub(crate) static PROP_ADD_RULES: &[&str] = &[
    "at must be a shape address or $name",
    "name must not be empty",
    "name must be ASCII letters, digits and _, not starting with a digit",
    "date value must be YYYY-MM-DDThh:mm:ss",
];

/// propAddRefuses are prop.add's document-dependent refusals, one per
/// line. Chunk CC7.
pub(crate) static PROP_ADD_REFUSES: &[&str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: at must name a page shape, not a master shape, and stencils cannot be edited",
    "a duplicate shape data row (a row named name already exists on the shape)",
];

/// propSetRules are prop.set's document-independent checks, in the
/// order checkPropSet and checkPropRules return them. Chunk CC7.
pub(crate) static PROP_SET_RULES: &[&str] = &[
    "at must name a shape data row or $name",
    "date value must be YYYY-MM-DDThh:mm:ss",
];

/// propSetRefuses are prop.set's document-dependent refusals, one per
/// line. Chunk CC7.
pub(crate) static PROP_SET_REFUSES: &[&str] = &[
    "containers/lists/callouts: a container, list or callout (User.msvStructureType) is not edited in v1",
    "masters and stencils: at must name a page shape data row, not a master shape, and stencils cannot be edited",
    "formula-bound cells: a Prop Value cell bound to a formula vsdx does not evaluate",
    "a data-linked shape data row",
];

/// pageAddRules are page.add's document-independent checks, in the
/// order checkPageAdd and checkPageAddTogether return them. Chunk CC7.
pub(crate) static PAGE_ADD_RULES: &[&str] = &[
    "name must not be empty",
    "as must match [A-Za-z_][A-Za-z0-9_]*",
    "to must be a page address or $name",
    "orientation must be portrait or landscape",
    "size must be two positive numbers",
    "to and position go together: the page the new one goes next to, and before or after",
];

/// pageAddRefuses are page.add's document-dependent refusals, one per
/// line. Chunk CC7.
pub(crate) static PAGE_ADD_REFUSES: &[&str] =
    &["a duplicate page name (page name is already used)"];

/// pageRenameRules are page.rename's document-independent checks, in
/// the order checkPageRename returns them. Chunk CC7.
pub(crate) static PAGE_RENAME_RULES: &[&str] = &[
    "at must be a page address or $name",
    "name must not be empty",
];

/// pageRenameRefuses are page.rename's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PAGE_RENAME_REFUSES: &[&str] =
    &["a duplicate page name (page name is already used)"];

/// pageSetRules are page.set's document-independent checks, in the
/// order checkPageSet returns them. Chunk CC7.
pub(crate) static PAGE_SET_RULES: &[&str] = &[
    "at must be a page address or $name",
    "orientation must be portrait or landscape",
    "size must be two positive numbers",
    "page.set needs orientation, size, background, background_page or layers",
];

/// pageSetRefuses are page.set's document-dependent refusals, one per
/// line. Chunk CC7.
pub(crate) static PAGE_SET_REFUSES: &[&str] = &[
    "scaled-page geometry: geometry is not edited on a page with a drawing scale (size)",
    "formula-bound cells: PageWidth, PageHeight or PrintPageOrientation bound to a formula vsdx does not evaluate",
    "layers in a new order or deleting a layer, when an object whose membership it rewrites takes it from its master, binds it to a formula, or is a container, list or callout, or when renumbering, an object names an index with no layer row (layers); an index the page lacks is not_found",
    "layers renaming or adding a layer to a name another layer of the page has, ignoring case (layers[i].name)",
    "layers on a page whose Layer section has rows read does not show, or whose layer cells to write are bound to formulas",
];
