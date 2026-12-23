use crate::*;
use gostd::Result;
use gostd::fmt::{q, v_f64};
use gostd::strconv::{format_float, itoa};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;

/// Opt is an optional plan field that distinguishes absent from zero: Set
/// is true only when the field was written. JSON null is rejected rather
/// than read as absent or zero.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Opt<T> {
    pub v: T,
    pub set: bool,
}
cli::optional!(Opt);

/// Some returns a set Opt.
pub fn some<T>(v: T) -> Opt<T> {
    Opt { v, set: true }
}

/// Plan is a decoded plan: the units of its lengths and its operations in
/// order. Every operation names the slide it works on in its address.
#[derive(Clone, Default)]
pub struct Plan {
    /// Base is the plan's staleness guard ("" for none): the hash of the
    /// deck the plan was written for.
    pub base: String,
    /// Units is "pt" (the default) or "emu", as in the views.
    pub units: String,
    pub ops: Vec<Rc<dyn PlanOp>>,
    /// slides are the slides the operations address, set by Compile.
    pub(crate) slides: Vec<String>,
}

/// PlanOp is one decoded operation: one of the *Spec types below.
pub trait PlanOp: cli::PlanStruct {
    /// The operation's name in a plan, such as "object.add".
    fn op_name(&self) -> String;
}

/// OpDef is one entry of the operation table: the name, a constructor of
/// its spec (whose struct tags give the plan fields) and its reference
/// text. The table drives decoding and `pptx help ops`.
pub struct OpDef {
    pub name: &'static str,
    pub new: fn() -> Box<dyn PlanOp>,
    pub summary: String,
    /// Pending operations are in the plan grammar but not implemented.
    pub pending: bool,
}

/// def builds a table entry whose spec is a zero T.
fn def<T: PlanOp + Default>(name: &'static str, summary: String, pending: bool) -> OpDef {
    OpDef {
        name,
        new: || Box::new(T::default()),
        summary,
        pending,
    }
}

/// Ops is the operation table.
pub static OPS: LazyLock<Vec<OpDef>> = LazyLock::new(|| {
    vec![
        def::<AddSpec>("object.add", "Add a shape, connector or picture to the slide or group `at`, in front. kind is shape, connector or picture. A shape takes geom (a preset) or path (a freeform) and box; a connector takes geom (a connector preset), from and to, first (h or v) for elbow presets, and from_glue and to_glue (\"s12:3\", \"$name:1\" or \"none\"); a picture takes image and box. name is required (\"\" allowed).".into(), false),
        def::<SetSpec>("object.set", format!("Set properties of the object `at`. Every field given is set; every field left out keeps its value. Values take the form `{}` shows.", cli::spell("pptx", "read")), false),
        def::<MoveSpec>("object.move", "Translate the object by dx, dy, applied to the exact stored position.".into(), false),
        def::<DeleteSpec>("object.delete", "Delete the object.".into(), false),
        def::<DuplicateSpec>("object.duplicate", "Copy the object in front of the original, offset by dx, dy.".into(), false),
        def::<ReorderSpec>("object.reorder", "Change the paint order: to is front or back, or the address of another object with position before or after.".into(), false),
        def::<TextSetSpec>("text.set", "Make the object's text body show html (\"\" is one empty paragraph). Paragraphs and runs the html leaves unchanged keep their bytes. at may be a table cell, slide3/s17/row:2/cell:1 (1-based, as read lists the table's cells): only that cell's text changes; a merged-away cell or one without a text body is refused (operation_failed). An equation shows as <opaque data-ref=\"slide3/s17/equation:1\" data-kind=\"equation\"></opaque> and a field (a slide number, a date) as <opaque data-ref=\"slide3/s17/field:1\" data-kind=\"field\" data-text=\"3\"></opaque>: sent back it stays what it is, wherever in the html it stands; one left out must be listed in delete, which deletes it (operation_failed at html otherwise, detail listing those left out); a data-ref or delete entry that names none of the text, or one twice, is not_found. A shape PowerPoint keeps a picture of, for programs that cannot show its equations, takes text edits and keeps the picture as it was (hazard stale_picture), but refuses (operation_failed) an equation's deletion or reordering.".into(), false),
        def::<TextReplaceSpec>("text.replace", "Replace select (not empty) by with (\"\" deletes) in the object's text, keeping the formatting of the run where each match starts. One match needs nothing more; several need occurrence (1-based) or all. at may be a table cell, slide3/s17/row:2/cell:1.".into(), false),
        def::<GroupCreateSpec>("group.create", "Group the objects `at` (a list, all in one container). name is required (\"\" allowed).".into(), false),
        def::<GroupUngroupSpec>("group.ungroup", "Dissolve the group, keeping its children where they are.".into(), false),
        def::<GroupFitSpec>("group.fit", "Fit the group's frame to its children.".into(), false),
        def::<RowInsertSpec>("row.insert", "Insert count (default 1) empty rows before or after the row at of a table, slide3/s17/row:2 (1-based, as read lists the table's cells). Each new row copies that row's height and every cell's properties (a:tcPr) and paragraph and end-of-paragraph formatting, with no text; spans and merges are not copied, except that rows inserted strictly inside a cell merged down across rows join it (its row_span grows by count). The frame grows by the new rows' height. changed lists the table as read lists it. not_found: a row outside the table, or an object that is not a table. unreadable_target: a table whose cols, rows, cells or frame size read leaves out.".into(), false),
        def::<RowDeleteSpec>("row.delete", "Delete count (default 1) rows of a table from the row at, slide3/s17/row:2, with their cells and text. A cell merged down across deleted and kept rows loses the deleted ones from its row_span. The frame shrinks by the deleted rows' height. Refused (operation_failed): deleting every row (delete the table instead); deleting the row of a cell merged down past the rows deleted (its text would have no cell; delete those rows too, or the others first). not_found: rows outside the table. unreadable_target as row.insert.".into(), false),
        def::<ColumnInsertSpec>("column.insert", "Insert count (default 1) empty grid columns before or after the column at of a table, slide3/s17/column:2 (1-based; cell:C of a row is column C). Each new column copies that column's width and, in every row, its cell's properties and paragraph formatting, with no text; columns inserted strictly inside a cell merged across columns join it (its column_span grows by count). The other columns keep their widths and the frame grows by the new columns' width. changed lists the table. not_found and unreadable_target as row.insert.".into(), false),
        def::<ColumnDeleteSpec>("column.delete", "Delete count (default 1) grid columns of a table from the column at, slide3/s17/column:2, with their cells and text. A cell merged across deleted and kept columns loses the deleted ones from its column_span. The other columns keep their widths and the frame shrinks by the deleted columns' width. Refused (operation_failed): deleting every column; deleting the column of a cell merged across past the columns deleted. not_found: columns outside the table. unreadable_target as row.insert.".into(), false),
        def::<SlideAddSpec>("slide.add", "Add a new slide made from the slide layout `layout` (slideLayout2, as read lists the deck's layouts), slideN with the next free N, at the end of the deck and in its last section, or immediately before or after the slide to (with position) in to's section. The slide holds the layout's placeholders, empty, in the layout's order with ids s2, s3, ... (read lists them as the layout's placeholders), and no date, footer or slide number placeholder; they take their position and formatting from the layout. changed lists the slide as read lists it; with as, a later operation reaches it as $name ($name/s2 for its first placeholder) and aliases gives its address, slideN. not_found at layout: a layout read does not list. Refused (operation_failed): no slide id left below 2147483648; at to: a to the sections do not list exactly once. unreadable_target at layout: the layout cannot be read.".into(), false),
        def::<SlideDeleteSpec>("slide.delete", "Delete the slide `at` (slide3) with what only it holds: its notes slide, comments, tags, charts and media no other part refers to; layouts, masters, the notes master, comment authors and shared media stay. The slide leaves the slide list, the custom shows, its section (a section left empty stays) and the list of slides folded in outline view; its address is in deleted, and a later operation that names it, or an alias on it, is not_found. Refused (operation_failed at at): the only slide; a slide another part links to (a hyperlink, action or zoom that jumps to it; a relationship to it that nothing uses any more, left by object.delete, is removed instead); a slide the presentation names from anything but its slide list and custom shows; a deck with a relationships part that cannot be read. unreadable_target when the slide's own relationships cannot be read.".into(), false),
        def::<SlideReorderSpec>("slide.reorder", "Move the slide `at` immediately before or after the slide to. With sections it joins to's section, beside it; a section left empty stays. Slide addresses are part names, so no address changes; only the index read lists does. A move that leaves the order as it is writes nothing. Refused (operation_failed): to equal to at (at to); a slide the sections do not list exactly once, or the slide list names more than once.".into(), false),
        def::<SlideDuplicateSpec>("slide.duplicate", "Copy the slide `at` to a new slide, slideN with the next free N, placed right after it in its section, or immediately before or after the slide to (with position) in to's section. The copy shares the layout and media and gets its own copy of every other part only the slide holds: its notes slide (pointing at the copy), comments (renumbered, the comment authors' lastIdx raised), tags, charts with their embedded workbooks, embedded objects and diagrams. Object ids stay; each a16:creationId and the slide's p14:creationId are new. Links and actions on the copy that jump to a slide, the slide itself included, still jump there; custom shows do not list the copy. changed lists the copy as read lists it; with as, a later operation reaches it as $name ($name/s2 for its object s2) and aliases gives its address, slideN. Refused (operation_failed at at): a slide with modern comments; comments whose author the comment authors do not list, or no comment authors; no slide id left below 2147483648; a deck with a relationships part that cannot be read; at to: a to the sections do not list exactly once. unreadable_target when the slide, its relationships or an XML part it holds (its notes slide, ...) cannot be read.".into(), false),
        def::<SlideSetSpeakerNotesSpec>("slide.set_speaker_notes", "Make the speaker notes of the slide `at` show html, in text.set's grammar (\"\" is one empty paragraph): the text of its notes slide's body placeholder, which read lists as the slide's speaker_notes. Writing read's value back writes nothing. A slide without a notes slide gets one (slide image and notes placeholders, as PowerPoint makes them) from the deck's notes master; \"\" on such a slide writes nothing. changed lists the slide as read lists it. Refused (operation_failed at at): a deck without a notes master (none is invented), a notes master without a body placeholder or that cannot be read, a strict deck needing a new notes slide, a notes slide with no body placeholder or several, a slide with several notes slides or a missing one. unreadable_target when the slide's relationships or its notes slide cannot be read.".into(), false),
        def::<DocumentSetPropertiesSpec>("document.set_properties", "Set the deck's core properties (/docProps/core.xml) as read's properties show them; there is no at. Each field given is set (\"\" writes an empty value), a field left out keeps its value, and a value the deck already has writes nothing. At least one field; a value with a control character other than tab, line feed or carriage return is invalid_operation at the field. last_modified_by, revision and created are never changed; modified becomes the time of the save, as with every plan that changes the document. A deck with no core properties gets /docProps/core.xml, its content type and a package relationship. changed is empty; parts lists what was written. unreadable_target: core properties that cannot be read (not well formed, a root other than cp:coreProperties, two package relationships to core properties, or one to a part the deck lacks); at the field: a property stored twice or holding elements. operation_failed: a deck without core properties whose /docProps/core.xml exists unrelated.".into(), false),
        def::<XMLSetSpec>("xml.set", String::new(), true),
    ]
});

/// LookupOp returns the table entry named name.
pub fn lookup_op(name: &str) -> Option<&'static OpDef> {
    OPS.iter().find(|d| d.name == name)
}

/// The names of the operations, in the table's order.
pub fn op_names() -> Vec<&'static str> {
    OPS.iter().map(|d| d.name).collect()
}

/// DecodePlan reads a plan (ParsePlan).
pub fn decode_plan(r: &mut dyn std::io::Read) -> Result<Plan> {
    let mut b = Vec::new();
    if let Err(e) = r.read_to_end(&mut b) {
        return Err(cli::err!(
            cli::CODE_IO,
            "",
            "read the plan: {}",
            gostd::errors::io_text(&e)
        )
        .into());
    }
    parse_plan(&b)
}

/// ParsePlan decodes a plan's text with the shared plan decoder
/// (internal/cli): unknown fields anywhere, unknown operations, null
/// values and duplicate keys are errors, each with the path of the value
/// it is about. The error is a cli.Errors holding every fault found.
pub fn parse_plan(text: &[u8]) -> Result<Plan> {
    let (env, mut d) = cli::parse_plan(
        text,
        &cli::Grammar {
            settings: &[("units", &["pt", "emu"])],
            aliases: ALIASES,
            fields: &|op| lookup_op(op).map(|d| cli::field_docs(&*(d.new)(), None)),
        },
    );
    let Some(env) = env else {
        return Err(d.errs().clone().into());
    };
    let mut p = Plan {
        units: "pt".into(),
        base: env.base.clone(),
        ..Plan::default()
    };
    if let Some(u) = env.settings.get("units") {
        d.value(u, "units", &mut p.units);
        if u.kind == cli::Kind::String && p.units != "pt" && p.units != "emu" {
            d.fail(
                cli::CODE_INVALID_PLAN,
                "units",
                &**u,
                format!("units is pt or emu, not {}", q(&p.units)),
            );
        }
    }
    for (i, op) in env.ops.iter().enumerate() {
        if env.names[i].is_empty() {
            continue;
        }
        let Some(def) = lookup_op(&env.names[i]) else {
            d.unknown_op(i as i64, op, "pptx", &op_names());
            continue;
        };
        let mut spec = (def.new)();
        d.struct_(op, &cli::index("ops", i as i64), &mut *spec, &["op"]);
        p.ops.push(Rc::from(spec));
    }
    d.err()?;
    Ok(p)
}

/// Transform holds the transform fields of object.add and object.set, in
/// slide space and the plan's units: box [x, y, w, h], rotation in
/// degrees, flips.
#[derive(Copy, Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct Transform {
    #[tag(
        json = "box",
        doc = "[x, y, width, height] on the slide, in the plan's units, y down, before rotation."
    )]
    pub box_: Opt<[f64; 4]>,
    #[tag(
        json = "rot",
        doc = "Degrees clockwise; any number, stored modulo 360 as read shows it (-90 is 270)."
    )]
    pub rot: Opt<f64>,
    #[tag(json = "flip_h", doc = "Mirrored left to right.")]
    pub flip_h: Opt<bool>,
    #[tag(json = "flip_v", doc = "Mirrored top to bottom.")]
    pub flip_v: Opt<bool>,
}

/// ColorSpec is a colour in the views' form: {"scheme": "accent1"} or
/// {"hex": "#FF0000"}, optionally with modifiers ("mods": [{"lumMod":
/// 75000}, "inv"]); {"rgb": "FF0000", "mods": [...]} for an sRGB colour
/// with modifiers; {"sys": ...} and {"preset": ...} as read. A "hex" next
/// to a reference is the displayed value the views derive: it may be given
/// back, and must then match. Type is a non-solid line fill shown as
/// {"type": "gradFill"}, writable only unchanged.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ColorSpec {
    #[tag(
        json = "scheme",
        doc = "A colour of the slide's theme.",
        enum_ = "bg1,tx1,bg2,tx2,accent1,accent2,accent3,accent4,accent5,accent6,hlink,folHlink,dk1,lt1,dk2,lt2",
        schema = "a:ST_SchemeColorVal"
    )]
    pub scheme: Opt<String>,
    #[tag(json = "rgb", doc = "RRGGBB without #: the form that takes mods.")]
    pub rgb: Opt<String>,
    #[tag(
        json = "sys",
        doc = "A system colour by its OOXML name, such as windowText."
    )]
    pub sys: Opt<String>,
    #[tag(
        json = "preset",
        doc = "A named colour of OOXML (a:ST_PresetColorVal), such as red or dkBlue."
    )]
    pub preset: Opt<String>,
    #[tag(
        json = "hsl",
        doc = "[hue in 60000ths of a degree, saturation, luminance in thousandths of a percent]."
    )]
    pub hsl: Opt<[i64; 3]>,
    #[tag(
        json = "scrgb",
        doc = "[red, green, blue], linear, in thousandths of a percent."
    )]
    pub sc_rgb: Opt<[i64; 3]>,
    #[tag(
        json = "mods",
        type_ = "list of (string or object of numbers)",
        doc = "Changes to the colour, in order, by their OOXML names: {\"lumMod\": 75000} (percentages in thousandths: 75000 is 75%; hue and hueOff in 60000ths of a degree), or a name alone: inv, gray, comp, gamma, invGamma."
    )]
    pub mods: Opt<Vec<gostd::json::RawMessage>>,
    #[tag(
        json = "hex",
        short = "#",
        doc = "#RRGGBB. Beside another colour it is the colour shown, as read derives it: sent back it must match."
    )]
    pub hex: Opt<String>,
    #[tag(
        json = "type",
        doc = "A fill that is no single colour (gradFill, pattFill, blipFill, grpFill), as read shows it: taken only unchanged."
    )]
    pub type_: Opt<String>,
    /// XML is the raw fill element read --detail full shows beside type:
    /// sent back, it must be the fill the object holds.
    #[tag(json = "xml", doc = "That fill's XML, as read --detail full shows it.")]
    pub xml: Opt<String>,
}

/// FillSpec is a fill in the views' form: "none", a colour (a solid fill),
/// or {"type": "gradFill"} for a fill shown as raw XML, writable only
/// unchanged.
#[derive(Clone, Default, godrive::Plan)]
pub struct FillSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "Color")]
    pub color: Option<ColorSpec>,
}

impl ColorSpec {
    /// Its fields in help, and which of them go together.
    pub fn help_object(&self) -> cli::ObjectHelp {
        const WITH: &[&str] = &["mods", "hex"];
        cli::ObjectHelp {
            name: "Color",
            fields: cli::field_docs(&ColorSpec::default(), None),
            forms: &[
                (&["hex"], &[]),
                (&["scheme"], WITH),
                (&["rgb"], WITH),
                (&["sys"], WITH),
                (&["preset"], WITH),
                (&["hsl"], WITH),
                (&["scrgb"], WITH),
                (&["type"], &["xml"]),
            ],
        }
    }
}

impl FillSpec {
    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "object|\"none\"".into()
    }

    /// Its fields in help: a colour's.
    pub fn help_object(&self) -> cli::ObjectHelp {
        ColorSpec::default().help_object()
    }

    /// DecodePlan implements cli.PlanDecoder: "none" or a colour object, with
    /// the path of any fault inside it.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind == cli::Kind::String {
            if v.str != "none" {
                let message = format!("fill {}: want \"none\" or a colour", q(&v.str));
                let mut err = cli::Error::new(cli::CODE_INVALID_PLAN, path, message);
                if is_hex_color(&v.str) {
                    err = err.with_hint(format!(r#"write {{"hex":"{}"}}"#, v.str));
                }
                d.add(err, v);
                return;
            }
            self.none = true;
            return;
        }
        d.struct_(v, path, self.color.insert(ColorSpec::default()), &[]);
    }
}

/// Reports whether s is a colour as #RRGGBB.
fn is_hex_color(s: &str) -> bool {
    s.strip_prefix('#')
        .is_some_and(|hex| valid_hex(&hex.to_ascii_uppercase()))
}

/// LineSpec is an outline in the views' form: "none", or the properties to
/// set: w in the plan's units, color, dash and cap as DrawingML names them,
/// head and tail as "triangle" or "triangle w=sm len=lg". Properties left
/// out keep the value shown.
#[derive(Clone, Default, godrive::Plan)]
pub struct LineSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "W")]
    pub w: Opt<f64>,
    #[tag(go = "Color")]
    pub color: Option<ColorSpec>,
    #[tag(go = "Dash")]
    pub dash: Opt<String>,
    #[tag(go = "Cap")]
    pub cap: Opt<String>,
    #[tag(go = "Head")]
    pub head: Opt<String>,
    #[tag(go = "Tail")]
    pub tail: Opt<String>,
}

/// LineFields is the object a LineSpec is written as.
#[derive(Default, godrive::Plan)]
struct LineFields {
    #[tag(json = "w", doc = "The width, in the plan's units.")]
    w: Opt<f64>,
    #[tag(json = "color", doc = "A colour, as fill takes one.")]
    color: Option<ColorSpec>,
    #[tag(
        json = "dash",
        doc = "The dash pattern; custom is taken only where read shows it.",
        enum_ = "solid,dot,dash,lgDash,dashDot,lgDashDot,lgDashDotDot,sysDash,sysDot,sysDashDot,sysDashDotDot,custom",
        schema = "a:ST_PresetLineDashVal"
    )]
    dash: Opt<String>,
    #[tag(
        json = "cap",
        doc = "How dashes end: round, square or flat.",
        enum_ = "rnd,sq,flat",
        schema = "a:ST_LineCap"
    )]
    cap: Opt<String>,
    #[tag(
        json = "head",
        type_ = "arrowhead",
        doc = "The arrowhead where the line starts (from): none, triangle, stealth, diamond, oval or arrow, then its width and length when not medium: \"triangle w=sm len=lg\" (sm, med, lg)."
    )]
    head: Opt<String>,
    #[tag(
        json = "tail",
        type_ = "arrowhead",
        doc = "The same where the line ends (to)."
    )]
    tail: Opt<String>,
}

impl LineSpec {
    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "object|\"none\"".into()
    }

    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Line",
            fields: cli::field_docs(&LineFields::default(), None),
            forms: &[],
        }
    }

    /// DecodePlan implements cli.PlanDecoder: "none" or an object of the
    /// properties to set, with the path of any fault inside it.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind == cli::Kind::String {
            if v.str != "none" {
                let message = format!("line {}: want \"none\" or an object", q(&v.str));
                let mut err = cli::Error::new(cli::CODE_INVALID_PLAN, path, message);
                if is_hex_color(&v.str) {
                    err = err.with_hint(format!(r#"write {{"color":{{"hex":"{}"}}}}"#, v.str));
                }
                d.add(err, v);
                return;
            }
            self.none = true;
            return;
        }
        let mut w = LineFields::default();
        d.struct_(v, path, &mut w, &[]);
        *self = LineSpec {
            none: false,
            w: w.w,
            color: w.color,
            dash: w.dash,
            cap: w.cap,
            head: w.head,
            tail: w.tail,
        };
    }
}

/// InsetsSpec is a text body's insets in the plan's units: Sides are
/// left, top, right, bottom (lIns, tIns, rIns, bIns), each set only when
/// the plan gives it. The wire form is the array [left, top, right,
/// bottom] that --detail full shows (all four; not CSS order), or the
/// object {"left", "top", "right", "bottom"} with any non-empty subset,
/// the sides left out keeping the value shown.
#[derive(Copy, Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct InsetsSpec {
    #[tag(go = "Sides")]
    pub sides: [Opt<f64>; 4],
}

/// SideFields is the object an InsetsSpec may be written as.
#[derive(Default, godrive::Plan)]
struct SideFields {
    #[tag(json = "left", doc = "The left side.")]
    left: Opt<f64>,
    #[tag(json = "top", doc = "The top side.")]
    top: Opt<f64>,
    #[tag(json = "right", doc = "The right side.")]
    right: Opt<f64>,
    #[tag(json = "bottom", doc = "The bottom side.")]
    bottom: Opt<f64>,
}

impl InsetsSpec {
    /// Its fields in help, when it is an object.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Insets",
            fields: cli::field_docs(&SideFields::default(), None),
            forms: &[],
        }
    }

    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind == cli::Kind::Array {
            let mut a = [0f64; 4];
            d.value(v, path, &mut a);
            self.sides = a.map(some);
            return;
        }
        if v.kind != cli::Kind::Object {
            let msg = format!(
                "insets: want [left, top, right, bottom] (not CSS order) or an object of left, top, right, bottom, found {}",
                v.kind
            );
            d.fail(cli::CODE_INVALID_PLAN, path, v, msg);
            return;
        }
        let mut w = SideFields::default();
        d.struct_(v, path, &mut w, &[]);
        self.sides = [w.left, w.top, w.right, w.bottom];
        if self.sides.iter().all(|s| !s.set) && v.members.is_empty() {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                "insets: give at least one of left, top, right, bottom",
            );
        }
    }
}

/// BodySpec is a shape's text body properties in the views' form (`text`
/// in --detail full): anchor, wrap, vert, vertOverflow and horzOverflow as
/// DrawingML names them, insets [left, top, right, bottom] (not CSS
/// order; see InsetsSpec) and spcCol in
/// the plan's units, rot in degrees, numCol a count, the flags as
/// booleans, autofit "none", "shape" (a:spAutoFit) or "shrink"
/// (a:normAutofit) with fontScale and lnSpcReduction in percent.
/// Properties left out keep the value shown.
#[derive(Clone, Default, godrive::Plan)]
pub struct BodySpec {
    #[tag(
        json = "anchor",
        doc = "Where the text stands in the shape: top, centre, bottom, justified or distributed.",
        enum_ = "t,ctr,b,just,dist",
        schema = "a:ST_TextAnchoringType"
    )]
    pub anchor: Opt<String>,
    #[tag(
        json = "wrap",
        doc = "square wraps lines at the shape's width, none does not.",
        enum_ = "none,square",
        schema = "a:ST_TextWrappingType"
    )]
    pub wrap: Opt<String>,
    #[tag(
        json = "insets",
        doc = "[left, top, right, bottom], not CSS order; or {\"left\",\"top\",\"right\",\"bottom\"}, any subset, the rest keep their shown values.",
        type_ = "list of 4 numbers or object"
    )]
    pub insets: Option<InsetsSpec>,
    #[tag(
        json = "autofit",
        doc = "none; shape: the shape takes the text's height; shrink: the text shrinks to the shape.",
        enum_ = "none,shape,shrink"
    )]
    pub autofit: Opt<String>,
    #[tag(
        json = "font_scale",
        doc = "The font size in percent of the text's own; only with autofit shrink."
    )]
    pub font_scale: Opt<f64>,
    #[tag(
        json = "ln_spc_reduction",
        doc = "What is taken off the line spacing, in percent; only with autofit shrink."
    )]
    pub ln_spc_reduction: Opt<f64>,
    #[tag(
        json = "vert",
        doc = "The direction the text runs in.",
        enum_ = "horz,vert,vert270,wordArtVert,eaVert,mongolianVert,wordArtVertRtl",
        schema = "a:ST_TextVerticalType"
    )]
    pub vert: Opt<String>,
    #[tag(json = "rot", doc = "The text's rotation in the shape, in degrees.")]
    pub rot: Opt<f64>,
    #[tag(json = "num_col", doc = "The number of text columns, 1 to 16.")]
    pub num_col: Opt<i64>,
    #[tag(
        json = "spc_col",
        doc = "The space between columns, in the plan's units."
    )]
    pub spc_col: Opt<f64>,
    #[tag(json = "rtl_col", doc = "Columns run right to left.")]
    pub rtl_col: Opt<bool>,
    #[tag(
        json = "anchor_ctr",
        doc = "The text is centred as a block, left to right."
    )]
    pub anchor_ctr: Opt<bool>,
    #[tag(
        json = "upright",
        doc = "The text stays upright when the shape is rotated."
    )]
    pub upright: Opt<bool>,
    #[tag(
        json = "vert_overflow",
        doc = "What becomes of text below the shape.",
        enum_ = "overflow,ellipsis,clip",
        schema = "a:ST_TextVertOverflowType"
    )]
    pub vert_overflow: Opt<String>,
    #[tag(
        json = "horz_overflow",
        doc = "What becomes of text beside the shape.",
        enum_ = "overflow,clip",
        schema = "a:ST_TextHorzOverflowType"
    )]
    pub horz_overflow: Opt<String>,
    #[tag(
        json = "compat_ln_spc",
        doc = "Line spacing as PowerPoint 95 computed it."
    )]
    pub compat_ln_spc: Opt<bool>,
    #[tag(
        json = "spc_first_last_para",
        doc = "Space before the first and after the last paragraph counts."
    )]
    pub spc_first_last_para: Opt<bool>,
    #[tag(json = "from_word_art", doc = "The text came from WordArt.")]
    pub from_word_art: Opt<bool>,
    #[tag(json = "force_aa", doc = "The text is always drawn with smooth edges.")]
    pub force_aa: Opt<bool>,
}

impl BodySpec {
    /// attrs returns the stored a:bodyPr attribute values the spec gives,
    /// in derive.BodyAttrs order (the insets and lengths rounded to whole EMU
    /// in units u), and the stored autofit scales. Values are checked by the
    /// caller against the schema.
    pub(crate) fn attrs(&self, u: &pptx_ops_prop::Units) -> Result<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        let text = [
            ("anchor", &self.anchor),
            ("wrap", &self.wrap),
            ("vert", &self.vert),
            ("vertOverflow", &self.vert_overflow),
            ("horzOverflow", &self.horz_overflow),
        ];
        for (k, v) in text {
            if v.set {
                out.insert(k.to_string(), v.v.clone());
            }
        }
        if let Some(insets) = &self.insets {
            for (k, v) in ["lIns", "tIns", "rIns", "bIns"]
                .into_iter()
                .zip(insets.sides)
            {
                if v.set {
                    out.insert(k.to_string(), emu_string(u.to_emu(v.v)));
                }
            }
        }
        if self.rot.set {
            let x = (self.rot.v * 60000.0).round();
            if x.abs() > f64::from(i32::MAX) {
                gostd::bail!("text rot {}: out of range", v_f64(self.rot.v));
            }
            out.insert("rot".to_string(), itoa(x as i64));
        }
        if self.num_col.set {
            out.insert("numCol".to_string(), itoa(self.num_col.v));
        }
        if self.spc_col.set {
            out.insert("spcCol".to_string(), emu_string(u.to_emu(self.spc_col.v)));
        }
        let flags = [
            ("rtlCol", self.rtl_col),
            ("anchorCtr", self.anchor_ctr),
            ("upright", self.upright),
            ("compatLnSpc", self.compat_ln_spc),
            ("spcFirstLastPara", self.spc_first_last_para),
            ("fromWordArt", self.from_word_art),
            ("forceAA", self.force_aa),
        ];
        for (k, v) in flags {
            if v.set {
                out.insert(k.to_string(), if v.v { "1" } else { "0" }.to_string());
            }
        }
        for (k, v) in [
            ("fontScale", self.font_scale),
            ("lnSpcReduction", self.ln_spc_reduction),
        ] {
            if v.set {
                let x = (v.v * 1000.0).round();
                if x.abs() > f64::from(i32::MAX) {
                    gostd::bail!("text {k} {}: out of range", v_f64(v.v));
                }
                out.insert(k.to_string(), itoa(x as i64));
            }
        }
        Ok(out)
    }
}

/// emuString rounds an EMU length to whole EMU, out of range values
/// becoming a string the schema check refuses.
pub(crate) fn emu_string(x: f64) -> String {
    if x > (i64::MAX / 2) as f64 || x < (i64::MIN / 2) as f64 {
        return format_float(x, 'g', -1, 64);
    }
    itoa(x.round() as i64)
}

/// AddSpec is object.add.
#[derive(Clone, Default, godrive::Plan)]
pub struct AddSpec {
    /// At is the slide ("slide3") or group ("slide3/s40", "$name") to add
    /// into, in front.
    #[tag(
        json = "at",
        doc = "The slide (slide3) or the group (slide3/s40, $name) to add into."
    )]
    pub at: String,
    #[tag(
        json = "as",
        doc = "A name for the new object; later operations write $name for it."
    )]
    pub alias: Opt<String>,
    #[tag(json = "kind", enum_ = "shape,connector,picture", doc = "What to add.")]
    pub kind: String,
    #[tag(
        json = "name",
        plan = "needed",
        doc = "Every object has a name; \"\" is allowed."
    )]
    pub name: Opt<String>,
    #[tag(
        json = "geom",
        doc = "A preset shape by its OOXML name, such as rect, roundRect, ellipse or rightArrow; for a connector straightConnector1, bentConnector3 or curvedConnector3."
    )]
    pub geom: Opt<String>,
    #[tag(
        json = "path",
        type_ = "string or list of object",
        doc = "A freeform in place of geom: one path as SVG path text, or a list of paths. M L H V C Q Z, absolute or relative, no arcs, in the plan's units from the top left of box."
    )]
    pub path: Opt<PathSpec>,
    #[tag(embed)]
    pub transform: Transform,
    #[tag(
        json = "custom",
        doc = "A freeform's connection sites and text rectangle, as read --detail full shows custom."
    )]
    pub custom: Opt<CustomSpec>,
    /// the group to add into, from At (Compile)
    #[tag(json = "-")]
    pub parent: Opt<String>,
    #[tag(
        json = "fill",
        doc = "\"none\", or a colour: {\"scheme\": \"accent1\"}, {\"hex\": \"#FF0000\"}."
    )]
    pub fill: Opt<FillSpec>,
    #[tag(
        json = "line",
        doc = "\"none\", or the properties of the outline to set; those left out keep their value."
    )]
    pub line: Opt<LineSpec>,
    #[tag(json = "html", doc = "The text, as read shows html (see help html).")]
    pub html: Opt<String>,
    #[tag(
        json = "text",
        doc = "Properties of the text's frame; those left out keep their value."
    )]
    pub text: Opt<BodySpec>,
    /// glue: "s12:3" or "$name:1"
    #[tag(
        json = "from_glue",
        doc = "What a connector's start is glued to: \"s12:3\" (object s12 of the same slide, site 3, counted from 0 as read lists sites), \"$name:1\", or \"none\". It does not move the end: give from too."
    )]
    pub start: Opt<String>,
    #[tag(json = "to_glue", doc = "The same for a connector's end; give to too.")]
    pub end: Opt<String>,
    #[tag(json = "from", doc = "[x, y], a connector's start on the slide.")]
    pub from: Opt<[f64; 2]>,
    #[tag(json = "to", doc = "[x, y], a connector's end on the slide.")]
    pub to: Opt<[f64; 2]>,
    #[tag(
        json = "first",
        doc = "Which way an elbow connector leaves its start: h, level, or v, upright.",
        enum_ = "h,v"
    )]
    pub first: Opt<String>,
    #[tag(
        json = "adj",
        type_ = "object of (number or string)",
        doc = "The preset's adjust values by name, as read shows adj: {\"adj\": 16667}; a string is a formula."
    )]
    pub adj: Opt<BTreeMap<String, gostd::json::Value>>,
    #[tag(embed)]
    pub picture_fields: PictureFields,
    #[tag(embed)]
    pub non_visual: NonVisual,
}

impl PlanOp for AddSpec {
    fn op_name(&self) -> String {
        "object.add".into()
    }
}

/// NonVisual holds the non-visual properties of object.add and object.set
/// in the views' form: descr (alternative text) and title as strings (""
/// removes them), hidden as a boolean, and txBox (a shape that is
/// PowerPoint's text box) as a boolean.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct NonVisual {
    #[tag(json = "descr", doc = "The alternative text; \"\" removes it.")]
    pub descr: Opt<String>,
    #[tag(
        json = "title",
        doc = "The title of the alternative text; \"\" removes it."
    )]
    pub title: Opt<String>,
    #[tag(json = "hidden", doc = "The object is not shown.")]
    pub hidden: Opt<bool>,
    #[tag(json = "tx_box", doc = "The shape is a text box.")]
    pub tx_box: Opt<bool>,
}

/// PictureFields are a picture's fields on object.add and object.set, in
/// the views' form. image is the image part as shown (a part of the deck)
/// or a local PNG, JPEG or GIF file; svg likewise for an SVG file, whose
/// raster fallback is image, or "none"; crop and fillRect are [l, t, r, b]
/// in percent; fit is stretch (or tile, writable back unchanged only);
/// locks sets the a:picLocks flags given, true or false, keeping the
/// others.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct PictureFields {
    #[tag(
        json = "image",
        doc = "A picture's image: a PNG, JPEG or GIF file, or an image part of the deck as read shows it."
    )]
    pub image: Opt<String>,
    #[tag(
        json = "svg",
        doc = "An SVG file (or part) that newer PowerPoint draws in place of image; \"none\" removes it."
    )]
    pub svg: Opt<String>,
    #[tag(
        json = "crop",
        doc = "[left, top, right, bottom] cut off the image, in percent of its size."
    )]
    pub crop: Opt<[f64; 4]>,
    #[tag(
        json = "fit",
        doc = "How the image fills the picture; tile is taken only where read shows it.",
        enum_ = "stretch,tile"
    )]
    pub fit: Opt<String>,
    #[tag(
        json = "fill_rect",
        doc = "[left, top, right, bottom], the edges of the area the image is stretched to, in percent of the picture's size."
    )]
    pub fill_rect: Opt<[f64; 4]>,
    #[tag(
        json = "locks",
        doc = "What PowerPoint keeps a user from doing to the picture, as read shows locks: {\"no_change_aspect\": true}; those left out stay."
    )]
    pub locks: Opt<BTreeMap<String, bool>>,
}

impl PictureFields {
    /// any reports whether any picture field is given.
    pub(crate) fn any(&self) -> bool {
        self.image.set
            || self.svg.set
            || self.crop.set
            || self.fit.set
            || self.fill_rect.set
            || self.locks.set
    }
}

/// SetSpec is object.set: every written field is set, every absent field
/// is left as it is. Fields take the form the views show them in.
#[derive(Clone, Default, godrive::Plan)]
pub struct SetSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name."
    )]
    pub target: String,
    #[tag(json = "name", doc = "The object's name.")]
    pub name: Opt<String>,
    #[tag(embed)]
    pub transform: Transform,
    #[tag(
        json = "geom",
        doc = "A preset shape by its OOXML name, such as rect, roundRect, ellipse or rightArrow; for a connector straightConnector1, bentConnector3 or curvedConnector3."
    )]
    pub geom: Opt<String>,
    #[tag(
        json = "adj",
        type_ = "object of (number or string)",
        doc = "The preset's adjust values by name, as read shows adj: {\"adj\": 16667}; a string is a formula."
    )]
    pub adj: Opt<BTreeMap<String, gostd::json::Value>>,
    #[tag(
        json = "path",
        type_ = "string or list of object",
        doc = "A freeform in place of geom: one path as SVG path text, or a list of paths. M L H V C Q Z, absolute or relative, no arcs, in the plan's units from the top left of box."
    )]
    pub path: Opt<PathSpec>,
    #[tag(
        json = "custom",
        doc = "A freeform's connection sites and text rectangle, as read --detail full shows custom."
    )]
    pub custom: Opt<CustomSpec>,
    #[tag(
        json = "fill",
        doc = "\"none\", or a colour: {\"scheme\": \"accent1\"}, {\"hex\": \"#FF0000\"}."
    )]
    pub fill: Opt<FillSpec>,
    #[tag(
        json = "line",
        doc = "\"none\", or the properties of the outline to set; those left out keep their value."
    )]
    pub line: Opt<LineSpec>,
    #[tag(json = "html", doc = "The text, as read shows html (see help html).")]
    pub html: Opt<String>,
    #[tag(
        json = "text",
        doc = "Properties of the text's frame; those left out keep their value."
    )]
    pub text: Opt<BodySpec>,
    #[tag(
        json = "from_glue",
        doc = "What a connector's start is glued to: \"s12:3\" (object s12 of the same slide, site 3, counted from 0 as read lists sites), \"$name:1\", or \"none\". It does not move the end: give from too."
    )]
    pub start: Opt<String>,
    #[tag(json = "to_glue", doc = "The same for a connector's end; give to too.")]
    pub end: Opt<String>,
    #[tag(json = "from", doc = "[x, y], a connector's start on the slide.")]
    pub from: Opt<[f64; 2]>,
    #[tag(json = "to", doc = "[x, y], a connector's end on the slide.")]
    pub to: Opt<[f64; 2]>,
    #[tag(
        json = "first",
        doc = "Which way an elbow connector leaves its start: h, level, or v, upright.",
        enum_ = "h,v"
    )]
    pub first: Opt<String>,
    #[tag(
        json = "elbows",
        doc = "The corners [x, y] of an elbow connector, as read shows elbows."
    )]
    pub elbows: Opt<Vec<[f64; 2]>>,
    #[tag(embed)]
    pub picture_fields: PictureFields,
    #[tag(embed)]
    pub non_visual: NonVisual,
}

impl PlanOp for SetSpec {
    fn op_name(&self) -> String {
        "object.set".into()
    }
}

/// MoveSpec is object.move: translate by dx, dy applied to the exact
/// stored EMU.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct MoveSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name."
    )]
    pub target: String,
    #[tag(
        json = "dx",
        doc = "In the plan's units; with units emu a whole number. At most what a coordinate holds (a:ST_Coordinate)."
    )]
    pub dx: Opt<f64>,
    #[tag(json = "dy", doc = "As dx.")]
    pub dy: Opt<f64>,
}

impl PlanOp for MoveSpec {
    fn op_name(&self) -> String {
        "object.move".into()
    }
}

/// DeleteSpec is object.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DeleteSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name."
    )]
    pub target: String,
}

impl PlanOp for DeleteSpec {
    fn op_name(&self) -> String {
        "object.delete".into()
    }
}

/// DuplicateSpec is object.duplicate.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct DuplicateSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name."
    )]
    pub target: String,
    #[tag(
        json = "as",
        doc = "A name for the copy; later operations write $name for it."
    )]
    pub alias: Opt<String>,
    #[tag(json = "dx", doc = "As object.move's dx.")]
    pub dx: Opt<f64>,
    #[tag(json = "dy", doc = "As object.move's dy.")]
    pub dy: Opt<f64>,
}

impl PlanOp for DuplicateSpec {
    fn op_name(&self) -> String {
        "object.duplicate".into()
    }
}

/// ReorderSpec is object.reorder: to is front or back, or the address of
/// another object with position before or after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ReorderSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name."
    )]
    pub target: String,
    #[tag(
        json = "to",
        doc = "front, back, or the address of another object on the slide."
    )]
    pub to: String,
    #[tag(
        json = "position",
        doc = "Required when to is an address.",
        enum_ = "before,after"
    )]
    pub pos: Opt<String>,
    /// the object To addresses, from To (Compile)
    #[tag(json = "-")]
    pub ref_: Opt<String>,
}

impl PlanOp for ReorderSpec {
    fn op_name(&self) -> String {
        "object.reorder".into()
    }
}

/// GroupCreateSpec is group.create.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupCreateSpec {
    #[tag(
        json = "at",
        doc = "The objects to group, all of one slide or one group."
    )]
    pub targets: Vec<String>,
    #[tag(
        json = "as",
        doc = "A name for the new group; later operations write $name for it."
    )]
    pub alias: Opt<String>,
    #[tag(
        json = "name",
        plan = "needed",
        doc = "The group's name; \"\" is allowed."
    )]
    pub name: Opt<String>,
}

impl PlanOp for GroupCreateSpec {
    fn op_name(&self) -> String {
        "group.create".into()
    }
}

/// GroupUngroupSpec is group.ungroup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupUngroupSpec {
    #[tag(json = "at", doc = "The group (slide3/s40), or $name.")]
    pub target: String,
}

impl PlanOp for GroupUngroupSpec {
    fn op_name(&self) -> String {
        "group.ungroup".into()
    }
}

/// GroupFitSpec is group.fit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupFitSpec {
    #[tag(json = "at", doc = "The group (slide3/s40), or $name.")]
    pub target: String,
}

impl PlanOp for GroupFitSpec {
    fn op_name(&self) -> String {
        "group.fit".into()
    }
}

/// TextSetSpec is text.set: the object's text body becomes html, in the
/// grammar the read view emits (internal/pptx/ops/text). "" is a body with one
/// empty paragraph; the field itself is required. Delete lists the
/// equations html leaves out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextSetSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name; or a table cell, slide3/s17/row:2/cell:1."
    )]
    pub target: String,
    #[tag(
        json = "html",
        plan = "needed",
        doc = "The whole text, as read shows html (see help html)."
    )]
    pub html: Opt<String>,
    #[tag(
        json = "delete",
        doc = "Addresses of equations and fields (slide3/s17/equation:1, slide3/s17/field:1, as read shows them in data-ref; $name/equation:1 for an object an earlier op made with as) that html leaves out: they are deleted. One html leaves out and delete does not list is refused."
    )]
    pub delete: Opt<Vec<String>>,
}

impl PlanOp for TextSetSpec {
    fn op_name(&self) -> String {
        "text.set".into()
    }
}

/// TextReplaceSpec is text.replace: select (non-empty) replaced by with
/// ("" deletes), in the run where each match starts. More than one match
/// needs occurrence (1-based) or all.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextReplaceSpec {
    #[tag(
        json = "at",
        doc = "The object, as read shows its id (slide3/s17), or $name; or a table cell, slide3/s17/row:2/cell:1."
    )]
    pub target: String,
    #[tag(json = "select", plan = "needed", doc = "Exact text, not empty.")]
    pub find: Opt<String>,
    #[tag(
        json = "with",
        plan = "needed",
        doc = "Plain text; \"\" deletes, \\n is a line break."
    )]
    pub with: Opt<String>,
    #[tag(json = "all", doc = "Replace every match. Not with occurrence.")]
    pub all: Opt<bool>,
    #[tag(json = "occurrence", doc = "Which match, counting from 1.")]
    pub occ: Opt<i64>,
}

impl PlanOp for TextReplaceSpec {
    fn op_name(&self) -> String {
        "text.replace".into()
    }
}

/// SlideAddSpec is slide.add: a new slide made from the layout, at the
/// end of the deck or before or after the slide to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SlideAddSpec {
    #[tag(
        json = "layout",
        doc = "A slide layout as read lists it, such as slideLayout2."
    )]
    pub layout: String,
    #[tag(
        json = "as",
        doc = "An alias for the new slide: $name names it in later operations, as a slide and as the first segment of an object address ($name/s2)."
    )]
    pub alias: Opt<String>,
    #[tag(
        json = "to",
        doc = "A slide to place the new slide beside, such as slide1; with position."
    )]
    pub to: Opt<String>,
    #[tag(
        json = "position",
        doc = "before or after to; only with to.",
        enum_ = "before,after"
    )]
    pub pos: Opt<String>,
}

impl PlanOp for SlideAddSpec {
    fn op_name(&self) -> String {
        "slide.add".into()
    }
}

/// SlideDeleteSpec is slide.delete: at is the slide to delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SlideDeleteSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
}

impl PlanOp for SlideDeleteSpec {
    fn op_name(&self) -> String {
        "slide.delete".into()
    }
}

/// SlideReorderSpec is slide.reorder: the slide at moves immediately
/// before or after the slide to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SlideReorderSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
    #[tag(json = "to", doc = "Another slide, such as slide1.")]
    pub to: String,
    #[tag(
        json = "position",
        plan = "needed",
        enum_ = "before,after",
        doc = "Before or after to."
    )]
    pub pos: Opt<String>,
}

impl PlanOp for SlideReorderSpec {
    fn op_name(&self) -> String {
        "slide.reorder".into()
    }
}

/// SlideDuplicateSpec is slide.duplicate: the slide at is copied to a
/// new slide, right after it, or before or after the slide to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SlideDuplicateSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
    #[tag(
        json = "as",
        doc = "An alias for the copy: $name names it in later operations, as a slide and as the first segment of an object address ($name/s2)."
    )]
    pub alias: Opt<String>,
    #[tag(
        json = "to",
        doc = "Another slide to place the copy beside, such as slide1; with position."
    )]
    pub to: Opt<String>,
    #[tag(
        json = "position",
        doc = "before or after to; only with to.",
        enum_ = "before,after"
    )]
    pub pos: Opt<String>,
}

impl PlanOp for SlideDuplicateSpec {
    fn op_name(&self) -> String {
        "slide.duplicate".into()
    }
}

/// SlideSetSpeakerNotesSpec is slide.set_speaker_notes: the speaker notes of the slide
/// at become html, in text.set's grammar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SlideSetSpeakerNotesSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
    #[tag(
        json = "html",
        plan = "needed",
        doc = "The notes in text.set's grammar; \"\" is one empty paragraph."
    )]
    pub html: Opt<String>,
}

impl PlanOp for SlideSetSpeakerNotesSpec {
    fn op_name(&self) -> String {
        "slide.set_speaker_notes".into()
    }
}

/// XMLSetSpec is xml.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct XMLSetSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "xml")]
    pub xml: String,
}

impl PlanOp for XMLSetSpec {
    fn op_name(&self) -> String {
        "xml.set".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::Any;

    /// spec returns operation i of p as a T.
    fn spec<T: Clone + 'static>(p: &Plan, i: usize) -> T {
        let op: &dyn Any = &*p.ops[i];
        op.downcast_ref::<T>().expect("the spec's type").clone()
    }

    #[test]
    fn decodes_a_plan() {
        let p = decode_plan(
            &mut &br#"{"ops": [
		{"op": "object.set", "at": "slide1/s12", "box": [72, 120, 180, 54], "rot": 0},
		{"op": "object.move", "at": "slide1/s13", "dx": 10},
		{"op": "object.add", "at": "slide1", "as": "cache", "kind": "shape", "geom": "rect",
		 "box": [300, 200, 90, 60], "fill": {"scheme": "accent2"}, "html": "Cache"}
	]}"#[..],
        )
        .unwrap();
        assert_eq!((p.units.as_str(), p.ops.len()), ("pt", 3));
        let set: SetSpec = spec(&p, 0);
        assert_eq!(set.transform.box_, some([72.0, 120.0, 180.0, 54.0]));
        // Zero is a value, distinct from absent.
        assert_eq!(set.transform.rot, some(0.0));
        assert!(!set.transform.flip_h.set);
        let mv: MoveSpec = spec(&p, 1);
        assert!(mv.dx.set && !mv.dy.set);
        let add: AddSpec = spec(&p, 2);
        assert_eq!(
            add.fill.v.color.unwrap().scheme,
            some("accent2".to_string())
        );
        assert!(add.fill.set && !add.line.set);
    }

    #[test]
    fn refuses_faulty_plans() {
        for (plan, want) in [
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "bx": [1,2,3,4]}]}"#,
                r#"unknown field "bx""#,
            ),
            (
                r#"{"extra": 1, "ops": [{"op": "object.delete", "at": "slide1/s1"}]}"#,
                r#"unknown field "extra""#,
            ),
            (
                r#"{"slide": "slide1", "ops": [{"op": "object.delete", "at": "slide1/s1"}]}"#,
                r#"unknown field "slide""#,
            ),
            (
                r#"{"ops": [{"op": "object.delete", "at": "slide1/s1", "at": "slide1/s2"}]}"#,
                r#"duplicate key "at""#,
            ),
            (
                r#"{"ops": [{"op": "object.delete"}]}"#,
                r#"missing field "at""#,
            ),
            (
                r#"{"ops": [{"op": "object.zap"}]}"#,
                r#"unknown operation "object.zap""#,
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "rot": null}]}"#,
                "null is not a value",
            ),
            (
                r#"{"ops": [{"op": "object.add", "at": "slide1", "kind": "shape", "fill": {"shceme": "x"}}]}"#,
                r#"unknown field "shceme""#,
            ),
            (r#"{"units": "px", "ops": []}"#, "units is pt or emu"),
            (r#"{"ops": []}"#, "at least one operation"),
            (r#"{"operations": []}"#, r#"unknown field "operations""#),
            (r#"{"ops": []} {}"#, "unexpected text after the JSON value"),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "fill": "red"}]}"#,
                r#"fill "red": want "none" or a colour"#,
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "line": "red"}]}"#,
                r#"line "red": want "none" or an object"#,
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text": {"insets": {}}}]}"#,
                "insets: give at least one of left, top, right, bottom",
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text": {"insets": 3}}]}"#,
                "left, top, right, bottom, found a number",
            ),
        ] {
            let err = parse_plan(plan.as_bytes())
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
            assert!(err.contains(want), "{plan}: {err}, want {want}");
        }
    }

    /// Every operation's spec names the operation its table entry does.
    #[test]
    fn table_names_match_specs() {
        for d in OPS.iter() {
            assert_eq!((d.new)().op_name(), d.name);
            assert_eq!(d.summary.is_empty(), d.pending, "{}", d.name);
        }
    }

    #[test]
    fn stores_body_attributes() {
        let p = parse_plan(
            br#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text": {"anchor": "ctr", "insets": {"top": 3.6, "bottom": 1e300},
            "rot": 0.5, "num_col": 2, "rtl_col": false, "upright": true, "font_scale": 62.5}}]}"#,
        )
        .unwrap();
        let body = spec::<SetSpec>(&p, 0).text.v;
        let attrs = body.attrs(&pptx_ops_prop::Units("pt".into())).unwrap();
        let want = [
            ("anchor", "ctr"),
            ("bIns", "1.27e+304"),
            ("fontScale", "62500"),
            ("numCol", "2"),
            ("rot", "30000"),
            ("rtlCol", "0"),
            ("tIns", "45720"),
            ("upright", "1"),
        ];
        assert_eq!(
            attrs
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect::<Vec<_>>(),
            want
        );
        let body = BodySpec {
            rot: some(1e6),
            ..Default::default()
        };
        let err = body.attrs(&pptx_ops_prop::Units("pt".into())).unwrap_err();
        assert_eq!(err.to_string(), "text rot 1e+06: out of range");
    }
}
