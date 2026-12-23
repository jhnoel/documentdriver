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
        doc = "connector for a straight connector that is not from a master, picture for a picture; left out for a shape.",
        enum_ = "connector,picture"
    )]
    pub kind: String,
    #[tag(
        json = "master,omitempty",
        plan = "optional",
        doc = "A master's address (master2), or the name or name_u read shows for it, when only one master has that name; an address is looked for first."
    )]
    pub master: String,
    #[tag(
        json = "geom,omitempty",
        plan = "optional",
        doc = "The form of a shape that is not from a master: rect or ellipse, placed by box or pin, or polyline or curve, placed by points. A rect or ellipse has four connection sites, 1 top, 2 right, 3 bottom and 4 left; a polyline, a curve and a picture have none.",
        enum_ = "rect,ellipse,polyline,curve"
    )]
    pub geom: String,
    #[tag(
        json = "points,omitempty",
        plan = "optional",
        doc = "The points of a polyline or curve, [[x, y], ...], in points or the plan's units, y down, as read shows points; the shape's box is their bounds. A curve passes through every point.",
        type_ = "list of list of 2 lengths"
    )]
    pub points: Option<Vec<Vec<f64>>>,
    #[tag(
        json = "closed,omitempty",
        plan = "optional",
        doc = "true: the polyline or curve returns to its first point, and may be filled. Left out or false: an open path, which may have arrowheads."
    )]
    pub closed: bool,
    #[tag(
        json = "paths,omitempty",
        plan = "optional",
        doc = "Several paths of one polyline or curve, in place of points and closed, as read shows paths. The shape's box is the bounds of them all; it may be filled when one of them is closed, and has no arrowheads."
    )]
    pub paths: Vec<PathSpec>,
    #[tag(
        json = "box,omitempty",
        plan = "optional",
        doc = "[x, y, width, height], in points (72 to an inch) or the plan's units, x and y from the page's top left corner, y down, as read shows box; for a shape or a picture, not a connector or a 1-D master. An image is stretched to it.",
        type_ = "list of 4 lengths"
    )]
    pub box_: Option<Vec<f64>>,
    #[tag(
        json = "pin,omitempty",
        plan = "optional",
        doc = "[x, y], the centre, in points or the plan's units, y down, in place of box: a shape of a geom is then 72 x 72 pt, one of a master the master's size, and a picture 0.75 pt for each pixel. read shows the box.",
        type_ = "list of 2 lengths"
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
        doc = "\"none\", a colour for a solid fill, or an object for a pattern fill, as read shows fill. A colour on an object that has a pattern makes it solid. When read names fill.bg in omitted, a pattern sent back needs bg. An open path takes only \"none\"."
    )]
    pub fill: Option<PaintSpec>,
    #[tag(
        json = "line,omitempty",
        plan = "optional",
        doc = "\"none\", or any of its fields, as read shows line; a new connector has no arrowheads unless begin or end gives one."
    )]
    pub line: Option<LineSpec>,
    #[tag(
        json = "from,omitempty",
        plan = "optional",
        doc = "[x, y], where the connector begins, in points or the plan's units, y down, as read shows from; for a connector or a 1-D master. Left out, a glued end is at its site.",
        type_ = "list of 2 lengths"
    )]
    pub from: Option<Vec<f64>>,
    #[tag(
        json = "to,omitempty",
        plan = "optional",
        doc = "[x, y], where the connector ends, in points or the plan's units, y down, as read shows to; for a connector or a 1-D master. Left out, a glued end is at its site.",
        type_ = "list of 2 lengths"
    )]
    pub to: Option<Vec<f64>>,
    #[tag(
        json = "from_glue,omitempty",
        plan = "optional",
        doc = "What the end at from is glued to: s12:3, the site read --detail sites shows as n 3 of page0/s12 (n counts from 1); s12:top, right, bottom or left, the site nearest the middle of that side of the shape as it is drawn; s12, the whole shape. page0/s12:3, and $name:3 for a shape the plan adds, are taken too. The end goes to the site, or to from when that is given: off the site it is reported as a hazard."
    )]
    pub from_glue: String,
    #[tag(
        json = "to_glue,omitempty",
        plan = "optional",
        doc = "What the end at to is glued to, in the forms of from_glue."
    )]
    pub to_glue: String,
    #[tag(
        json = "shadow,omitempty",
        plan = "optional",
        doc = "\"none\", or an object, as read shows shadow; for a shape or a group, not a connector or a picture. An object with no shadow needs all three fields."
    )]
    pub shadow: Option<ShadowSpec>,
    #[tag(
        json = "image,omitempty",
        plan = "optional",
        doc = "A picture's image: a PNG or JPEG file, or a media part as read shows image (/visio/media/image1.png). A path is absolute or relative to the working directory, not to the plan; a symbolic link is followed. Files are checked before the drawing is opened, in a dry run too: at most 16 MiB and 16384 pixels a side each, 64 MiB for the plan. A file that cannot be read is io, one that is not such an image invalid_operation."
    )]
    pub image: String,
    #[tag(
        json = "crop,omitempty",
        plan = "optional",
        doc = "What a picture hides at each side, in percent of the image, as read shows crop: one number for all four sides, or an object of any of left, top, right and bottom. A negative side leaves room beside the image. Each is -10000 to 10000, left + right and top + bottom under 100; 0 on every side is no crop."
    )]
    pub crop: Option<CropSpec>,
    #[tag(
        json = "text_block,omitempty",
        plan = "optional",
        doc = "The area that holds the text, as read shows text_block: any of its fields; those left out keep their value. For a shape, a group or a connector, not a picture."
    )]
    pub text_block: Option<TextBlockSpec>,
    #[tag(
        json = "hyperlinks,omitempty",
        plan = "optional",
        doc = "The shape's hyperlinks, as read shows hyperlinks, in place of the ones it has; [] removes them. A shape whose master has hyperlinks takes only the list read shows."
    )]
    pub hyperlinks: Option<Vec<HyperlinkSpec>>,
    #[tag(
        json = "layers,omitempty",
        plan = "optional",
        doc = "The layers the shape is on, in place of the ones it is on now, as read shows layers: layer addresses of its page (page0/layer:Connector; page0/layer: for a layer with no name; $name/layer:Connector on a page the plan adds), in any order. [] takes it off every layer."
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
        doc = "[x, y, width, height], in points or the plan's units, y down, as read shows box. Children of a group whose size follows the group's scale with it; other children keep their place in it. Ends of connectors glued to the shape follow it, and those that cannot are reported as a hazard.",
        type_ = "list of 4 lengths"
    )]
    pub box_: Option<Vec<f64>>,
    #[tag(
        json = "rot,omitempty",
        plan = "optional",
        doc = "The rotation in degrees clockwise, as read shows rot."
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
        doc = "\"none\", a colour for a solid fill, or an object for a pattern fill, as read shows fill. A colour on an object that has a pattern makes it solid. When read names fill.bg in omitted, a pattern sent back needs bg."
    )]
    pub fill: Option<PaintSpec>,
    #[tag(
        json = "line,omitempty",
        plan = "optional",
        doc = "\"none\", or any of its fields, as read shows line; a field left out keeps its value."
    )]
    pub line: Option<LineSpec>,
    #[tag(
        json = "from,omitempty",
        plan = "optional",
        doc = "[x, y], where the connector begins, in points or the plan's units, y down, as read shows from; for a connector. Without from_glue it also takes the glue off, unless it is the point read shows.",
        type_ = "list of 2 lengths"
    )]
    pub from: Option<Vec<f64>>,
    #[tag(
        json = "to,omitempty",
        plan = "optional",
        doc = "[x, y], where the connector ends, in points or the plan's units, y down, as read shows to; for a connector. Without to_glue it also takes the glue off, unless it is the point read shows.",
        type_ = "list of 2 lengths"
    )]
    pub to: Option<Vec<f64>>,
    #[tag(
        json = "from_glue,omitempty",
        plan = "optional",
        doc = "What the end at from is glued to: s12:3, the site read --detail sites shows as n 3 of page0/s12 (n counts from 1); s12:top, right, bottom or left, the site nearest the middle of that side of the shape as it is drawn; s12, the whole shape. page0/s12:3, and $name:3 for a shape the plan adds, are taken too. \"none\" takes the glue off. The end goes to the site, or to from when that is given: off the site it is reported as a hazard."
    )]
    pub from_glue: Option<String>,
    #[tag(
        json = "to_glue,omitempty",
        plan = "optional",
        doc = "What the end at to is glued to, in the forms of from_glue."
    )]
    pub to_glue: Option<String>,
    #[tag(
        json = "shadow,omitempty",
        plan = "optional",
        doc = "\"none\", or an object, as read shows shadow; for a shape or a group, not a connector or a picture. An object with no shadow needs all three fields; on one that has a shadow, a field left out keeps its value."
    )]
    pub shadow: Option<ShadowSpec>,
    #[tag(
        json = "image,omitempty",
        plan = "optional",
        doc = "A picture's image: a PNG or JPEG file, or a media part as read shows image (/visio/media/image1.png). A path is absolute or relative to the working directory, not to the plan; a symbolic link is followed. Files are checked before the drawing is opened, in a dry run too: at most 16 MiB and 16384 pixels a side each, 64 MiB for the plan. A file that cannot be read is io, one that is not such an image invalid_operation. The box, rotation, flips and crop stay; the image the picture has writes nothing."
    )]
    pub image: Option<String>,
    #[tag(
        json = "crop,omitempty",
        plan = "optional",
        doc = "What a picture hides at each side, in percent of the image, as read shows crop: one number for all four sides, or an object of any of left, top, right and bottom. A negative side leaves room beside the image. Each is -10000 to 10000, left + right and top + bottom under 100; 0 on every side is no crop."
    )]
    pub crop: Option<CropSpec>,
    #[tag(
        json = "text_block,omitempty",
        plan = "optional",
        doc = "The area that holds the text, as read shows text_block: any of its fields; those left out keep their value. For a shape, a group or a connector, not a picture."
    )]
    pub text_block: Option<TextBlockSpec>,
    #[tag(
        json = "hyperlinks,omitempty",
        plan = "optional",
        doc = "The shape's hyperlinks, as read shows hyperlinks, in place of the ones it has; [] removes them. A shape whose master has hyperlinks takes only the list read shows."
    )]
    pub hyperlinks: Option<Vec<HyperlinkSpec>>,
    #[tag(
        json = "layers,omitempty",
        plan = "optional",
        doc = "The layers the shape is on, in place of the ones it is on now, as read shows layers: layer addresses of its page (page0/layer:Connector; page0/layer: for a layer with no name; $name/layer:Connector on a page the plan adds), in any order. [] takes it off every layer."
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
                    "!list of list of 2 lengths",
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
                    "A pattern by its name, or by its number from 2 to 24, as a number or a string: hatch_up 2, grid 3, cross_hatch 4, hatch_down 5, horizontal 6, vertical 7, dots 8, horizontal_fine 19, vertical_fine 20, hatch_down_fine 21, hatch_up_fine 22, grid_fine 23, cross_hatch_fine 24.",
                ),
                color_doc(
                    "bg",
                    "What is behind the pattern, only with pattern: \"none\", the default, or ",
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
                cli::field_doc("width", "length", "The width, 0 or more, in points or the plan's units."),
                color_doc("color", ""),
                cli::field_doc("dash", "string or integer", "The line pattern's number: 1 is solid, 2 dashed, 3 dotted, 4 dash and dot; read shows the one stored."),
                cli::field_doc("begin", "string or object", "The arrowhead at from, of a connector or an open polyline or curve: \"none\", triangle, stealth or dot (a circle centred on the end), or another arrow's number as a string, \"1\" to \"45\", as read shows it; \"4\" is triangle, \"5\" stealth, \"10\" dot, \"0\" none. An object gives the size too. It may be given while the line is \"none\"; read then shows no arrowhead.").holding("LineEnd", vec![cli::field_doc("arrow", "!string", "triangle, stealth, dot, none, or the number."), cli::field_doc("size", "integer", "A whole number from 0 to 6; left out, the end keeps the size it has.")]),
                cli::field_doc("end", "string or object", "The same at to.").holding("LineEnd", vec![cli::field_doc("arrow", "!string", "triangle, stealth, dot, none, or the number."), cli::field_doc("size", "integer", "A whole number from 0 to 6; left out, the end keeps the size it has.")]),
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
                cli::field_doc("transparency", "number", "0, opaque, to 100 percent."),
                cli::field_doc(
                    "offset",
                    "list of 2 lengths",
                    "[dx, dy], in points or the plan's units, y down: [2, 2] is below and to the right.",
                ),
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
                    "list of 4 lengths",
                    "[x, y, width, height], the block's place on the page before it is turned by angle, in points or the plan's units; its centre is where the block's centre is.",
                ),
                cli::field_doc(
                    "angle",
                    "number",
                    "The text's angle on the page, in degrees clockwise; 0 is level text, whatever the shape's rotation.",
                ),
                cli::field_doc(
                    "valign",
                    "top|middle|bottom",
                    "Where the text stands in the block.",
                ),
                cli::field_doc(
                    "insets",
                    "number or object",
                    "The space between the block's edges and the text, 0 or more, in points or the plan's units: one number for all four sides, or an object of any of them; a side left out keeps its value.",
                )
                .holding("Sides", side_fields()),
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

/// The fields of a value for each side of a box, for help.
fn side_fields() -> Vec<cli::FieldDoc> {
    cli::SIDES
        .map(|s| cli::field_doc(s, "length", &format!("The {s} side.")))
        .to_vec()
}

/// CropSpec is a picture's crop: what is hidden at each side given, in
/// percent of the image.
#[derive(Clone, Copy, Debug, Default, PartialEq, godrive::Plan)]
pub struct CropSpec(pub cli::Sides);

impl CropSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            fields: side_fields(),
            ..self.0.help_object()
        }
    }

    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        self.0.help_type()
    }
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
        doc = "Replacement text as HTML (help html), as read shows html. Every field the text shows is sent back in it or listed in delete."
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
        doc = "The value, in the form read shows for the type. A string; a number for number and currency; true or false for boolean; {\"date\": \"YYYY-MM-DDThh:mm:ss\"} for date; the stored text for duration, whose unit is not converted; the text of an item for a list."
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
        doc = "The value, in the form read shows for the row's type. A string; a number for number and currency; true or false for boolean; {\"date\": \"YYYY-MM-DDThh:mm:ss\"} for date; the stored text for duration, whose unit is not converted; the text of an item for a list."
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
        doc = "[width, height] in points, or the plan's units, as read shows size; 612 x 792 pt when neither size nor orientation is given.",
        type_ = "list of 2 lengths"
    )]
    pub size: Option<Vec<f64>>,
    #[tag(
        json = "orientation,omitempty",
        plan = "optional",
        doc = "portrait or landscape, as read shows orientation; one that contradicts size is refused, and a square size takes neither.",
        enum_ = "portrait,landscape"
    )]
    pub orientation: String,
    #[tag(
        json = "background,omitempty",
        plan = "optional",
        doc = "true: a background page; false or left out: a foreground page."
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
    #[tag(
        json = "name",
        doc = "The page's new name, as read shows it. Formulas and hyperlinks that name the page are rewritten to it, and the shapes that hold them are in changed."
    )]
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
        type_ = "list of 2 lengths"
    )]
    pub size: Option<Vec<f64>>,
    #[tag(
        json = "orientation,omitempty",
        plan = "optional",
        doc = "portrait or landscape, as read shows orientation; one that contradicts size is refused, and a square size takes neither. Alone, it swaps the width and height when they differ from it; what is on the page keeps its stored place, so y changes, and what is then off the page is reported as a hazard.",
        enum_ = "portrait,landscape"
    )]
    pub orientation: String,
    #[tag(
        json = "background,omitempty",
        plan = "optional",
        doc = "true: a background page, moved to the end; false: a foreground page, moved after the last foreground page."
    )]
    pub background: Option<bool>,
    #[tag(
        json = "background_page,omitempty",
        plan = "optional",
        doc = "The address of the background page this page uses, as read shows background_page, or \"none\". Applied after background."
    )]
    pub background_page: String,
    #[tag(
        json = "layers,omitempty",
        plan = "optional",
        doc = "The page's layers, as read shows layers, in place of the ones it has: a layer left out is deleted, and objects on it leave it; [] deletes them all. The list's order is the layers' order: when it changes, indexes are given again from 0, and objects stay on the same layers. changed lists each layer that is new or reads differently, a renamed one with was, its old address, and every object whose layers read differently; deleted lists the layers left out."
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
    "at a master shape: masters are read only, and so are stencils",
    "at a container, list or callout",
    "a page with a drawing scale",
    "a master the drawing does not have: not_found; a name several masters have: ambiguous, the hint giving their addresses",
    "a 1-D master with box or pin, or another master with from, to, from_glue or to_glue",
    "a connector whose ends coincide",
    "a site or side the shape does not have, or a shape of another page, in from_glue or to_glue: not_found, and the message lists the sites",
    "whole-shape glue, unless the connector is from a master with dynamic glue",
    "hyperlinks on an instance of a master that has hyperlinks, but for the list the master has",
    "a layer of another page (layers[i]); a layer the page does not have is not_found",
    "a page on which no shape ID above those in use is left",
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
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout; box, rot, flips and ends of a member of one",
    "a page with a drawing scale, for box, rot, flips and ends",
    "a cell bound to a formula the tool does not evaluate, except one of a group member that follows its group's size, which gets the new value in its place; detail lists the cells",
    "a box, or text_block.box, whose width or height is not positive, unless it is the one read shows: invalid_operation",
    "box on a group with a child that follows its size in a way that cannot be computed; the message names the child",
    "from, to or glue on an object that is not a connector; box, rot or flips on a connector",
    "moving a connector glued at both ends: give from_glue or to_glue \"none\" first",
    "a connector whose ends coincide",
    "a site or side the shape does not have, or a shape of another page, in from_glue or to_glue: not_found, and the message lists the sites",
    "whole-shape glue, unless the connector is from a master with dynamic glue",
    "on a picture, anything but box, rot, flips, name, image and crop; on an object of kind other, fill, line, text_block and shadow",
    "image or crop on an object that is not a picture, or on a picture an instance has from its master",
    "crop on a picture whose image is missing or cannot be read: unreadable_target; a new image, a move and a delete are taken",
    "line.begin or line.end on an object that is not a connector or an open path; an arrow number out of range is invalid_operation, unless it is the one read shows",
    "shadow on a connector, or with a field left out on an object that has none",
    "hyperlinks on an instance of a master that has hyperlinks, but for the list read shows; on a guide; bound to a formula; or, but for the list read shows, on a shape that stores a link read does not show (read --detail full names hyperlinks in omitted)",
    "a layer of another page (layers[i]); a layer the page does not have is not_found; layers bound to a formula",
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
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout",
    "an object of kind picture or other",
    "a field the text shows that is neither in html nor in delete",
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
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout",
    "a name the shape already has a row of",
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
    "a master shape, or a shape in a stencil: both are read only",
    "a container, list or callout",
    "a value bound to a formula the tool does not evaluate",
    "a row linked to external data",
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
pub(crate) static PAGE_ADD_REFUSES: &[&str] = &[
    "a name another page has",
    "a place that would put a foreground page after a background page, or a background page before a foreground page (to)",
    "background_page naming a foreground page (background_page); a page that is not there, or a master, is not_found",
];

/// pageRenameRules are page.rename's document-independent checks, in
/// the order checkPageRename returns them. Chunk CC7.
pub(crate) static PAGE_RENAME_RULES: &[&str] = &[
    "at must be a page address or $name",
    "name must not be empty",
];

/// pageRenameRefuses are page.rename's document-dependent refusals,
/// one per line. Chunk CC7.
pub(crate) static PAGE_RENAME_REFUSES: &[&str] = &["a name another page has"];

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
    "a page with a drawing scale, for size and orientation",
    "a size or orientation bound to a formula the tool does not evaluate",
    "background_page naming a foreground page, the page itself, or a page that leads back to it (background_page); a page that is not there, or a master, is not_found",
    "background false on a page another page uses as its background, and true on the last foreground page (background)",
    "layers that delete a layer or change the order, when an object on it has its layers from its master or from a formula, or is a container, list or callout, or when an object names an index the page has no layer for",
    "an index the page has no layer for: not_found (layers[i].index); a name another layer of the page has, in any case, or an empty one for a layer that has a name (layers[i].name)",
    "layers on a page that stores layers read does not show, or whose layers are bound to formulas",
];
