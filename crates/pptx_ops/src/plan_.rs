use crate::*;
use gostd::Result;
use gostd::fmt::q;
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
        def::<AddSpec>("object.add", "Add a shape, connector or picture to the slide or group `at`, in front. kind is shape, connector or picture. A shape takes geom (a preset) or path (a freeform) and box; a connector takes geom (a connector preset), its ends (from_glue or from, to_glue or to), and first (h or v) for elbow presets; a picture takes image and box.".into(), false),
        def::<SetSpec>("object.set", format!("Set properties of the object `at`. Every field given is set; every field left out keeps its value. Values take the form `{}` shows.", cli::spell("pptx", "read")), false),
        def::<MoveSpec>("object.move", "Translate the object by dx, dy, applied to the exact stored position.".into(), false),
        def::<DeleteSpec>("object.delete", "Delete the object.".into(), false),
        def::<DuplicateSpec>("object.duplicate", "Copy the object in front of the original, offset by dx, dy.".into(), false),
        def::<ReorderSpec>("object.reorder", "Change the paint order: to is front or back, or the address of another object with position before or after.".into(), false),
        def::<TextSetSpec>("text.set", "Make the object's text body show html (\"\" is one empty paragraph). Paragraphs and runs the html leaves unchanged keep their bytes. at may be a table cell, slide3/s17/row:2/cell:1 (1-based, as read lists the table's cells): only that cell's text changes; a merged-away cell or one without a text body is refused (operation_failed). An equation shows as <opaque data-ref=\"slide3/s17/equation:1\" data-kind=\"equation\"></opaque> and a field (a slide number, a date) as <opaque data-ref=\"slide3/s17/field:1\" data-kind=\"field\" data-text=\"3\"></opaque>: sent back it stays what it is, wherever in the html it stands; one left out must be listed in delete, which deletes it (operation_failed at html otherwise, detail listing those left out); a data-ref or delete entry that names none of the text, or one twice, is not_found. A shape PowerPoint keeps a picture of, for programs that cannot show its equations, takes text edits and keeps the picture as it was (hazard stale_picture), but refuses (operation_failed) an equation's deletion or reordering.".into(), false),
        def::<TextReplaceSpec>("text.replace", "Replace select (not empty) by with (\"\" deletes) in the object's text, keeping the formatting of the run where each match starts. One match needs nothing more; several need occurrence (1-based) or all. at may be a table cell, slide3/s17/row:2/cell:1.".into(), false),
        def::<GroupCreateSpec>("object.group", "Group the objects `at` (a list, all in one container).".into(), false),
        def::<GroupUngroupSpec>("object.ungroup", "Dissolve the group, keeping its children where they are.".into(), false),
        def::<GroupFitSpec>("object.fit", "Fit the group's frame to its children.".into(), false),
        def::<TableAddSpec>("table.add", "Add a table to the slide `at`, in front, with the text of cells, or empty with rows and columns. It has PowerPoint's default table style: the first row as a header, unless header is false, and banded rows. read lists it as kind other with cols, rows and cells; text.set and text.replace take its cells, row and column operations its lines, object.move, object.set (box) and object.delete the table.".into(), false),
        def::<RowInsertSpec>("row.insert", "Insert count (default 1) empty rows before or after the row at of a table, slide3/s17/row:2 (1-based, as read lists the table's cells). Each new row copies that row's height and every cell's properties (a:tcPr) and paragraph and end-of-paragraph formatting, with no text; spans and merges are not copied, except that rows inserted strictly inside a cell merged down across rows join it (its row_span grows by count). The frame grows by the new rows' height. changed lists the table as read lists it. not_found: a row outside the table, or an object that is not a table. unreadable_target: a table whose cols, rows, cells or frame size read leaves out.".into(), false),
        def::<RowDeleteSpec>("row.delete", "Delete count (default 1) rows of a table from the row at, slide3/s17/row:2, with their cells and text. A cell merged down across deleted and kept rows loses the deleted ones from its row_span. The frame shrinks by the deleted rows' height. Refused (operation_failed): deleting every row (delete the table instead); deleting the row of a cell merged down past the rows deleted (its text would have no cell; delete those rows too, or the others first). not_found: rows outside the table. unreadable_target as row.insert.".into(), false),
        def::<ColumnInsertSpec>("column.insert", "Insert count (default 1) empty grid columns before or after the column at of a table, slide3/s17/column:2 (1-based; cell:C of a row is column C). Each new column copies that column's width and, in every row, its cell's properties and paragraph formatting, with no text; columns inserted strictly inside a cell merged across columns join it (its column_span grows by count). The other columns keep their widths and the frame grows by the new columns' width. changed lists the table. not_found and unreadable_target as row.insert.".into(), false),
        def::<ColumnDeleteSpec>("column.delete", "Delete count (default 1) grid columns of a table from the column at, slide3/s17/column:2, with their cells and text. A cell merged across deleted and kept columns loses the deleted ones from its column_span. The other columns keep their widths and the frame shrinks by the deleted columns' width. Refused (operation_failed): deleting every column; deleting the column of a cell merged across past the columns deleted. not_found: columns outside the table. unreadable_target as row.insert.".into(), false),
        def::<SlideAddSpec>("slide.add", "Add a new slide made from the slide layout `layout` (slideLayout2, as read lists the deck's layouts), slideN with the next free N, at the end of the deck and in its last section, or immediately before or after the slide to (with position) in to's section. The slide holds the layout's placeholders, empty, in the layout's order with ids s2, s3, ... (read lists them as the layout's placeholders), and no date, footer or slide number placeholder; they take their position and formatting from the layout. changed lists the slide as read lists it; with as, a later operation reaches it as $name ($name/s2 for its first placeholder) and aliases gives its address, slideN. not_found at layout: a layout read does not list. Refused (operation_failed): no slide id left below 2147483648; at to: a to the sections do not list exactly once. unreadable_target at layout: the layout cannot be read.".into(), false),
        def::<SlideDeleteSpec>("slide.delete", "Delete the slide `at` (slide3) with what only it holds: its notes slide, comments, tags, charts and media no other part refers to; layouts, masters, the notes master, comment authors and shared media stay. The slide leaves the slide list, the custom shows, its section (a section left empty stays) and the list of slides folded in outline view; its address is in deleted, and a later operation that names it, or an alias on it, is not_found. Refused (operation_failed at at): the only slide; a slide another part links to (a hyperlink, action or zoom that jumps to it; a relationship to it that nothing uses any more, left by object.delete, is removed instead); a slide the presentation names from anything but its slide list and custom shows; a deck with a relationships part that cannot be read. unreadable_target when the slide's own relationships cannot be read.".into(), false),
        def::<SlideReorderSpec>("slide.reorder", "Move the slide `at` immediately before or after the slide to. With sections it joins to's section, beside it; a section left empty stays. Slide addresses are part names, so no address changes; only the index read lists does. A move that leaves the order as it is writes nothing. Refused (operation_failed): to equal to at (at to); a slide the sections do not list exactly once, or the slide list names more than once.".into(), false),
        def::<SlideDuplicateSpec>("slide.duplicate", "Copy the slide `at` to a new slide, slideN with the next free N, placed right after it in its section, or immediately before or after the slide to (with position) in to's section. The copy shares the layout and media and gets its own copy of every other part only the slide holds: its notes slide (pointing at the copy), comments (renumbered, the comment authors' lastIdx raised), tags, charts with their embedded workbooks, embedded objects and diagrams. Object ids stay; each a16:creationId and the slide's p14:creationId are new. Links and actions on the copy that jump to a slide, the slide itself included, still jump there; custom shows do not list the copy. changed lists the copy as read lists it; with as, a later operation reaches it as $name ($name/s2 for its object s2) and aliases gives its address, slideN. Refused (operation_failed at at): a slide with modern comments; comments whose author the comment authors do not list, or no comment authors; no slide id left below 2147483648; a deck with a relationships part that cannot be read; at to: a to the sections do not list exactly once. unreadable_target when the slide, its relationships or an XML part it holds (its notes slide, ...) cannot be read.".into(), false),
        def::<SlideSetSpeakerNotesSpec>("slide.set_speaker_notes", "Make the speaker notes of the slide `at` show html, in text.set's grammar (\"\" is one empty paragraph): the text of its notes slide's body placeholder, which read lists as the slide's speaker_notes. Writing read's value back writes nothing. A slide without a notes slide gets one (slide image and notes placeholders, as PowerPoint makes them) from the deck's notes master, and a deck without one PowerPoint's own notes master and its theme, which parts lists; \"\" on such a slide writes nothing. changed lists the slide as read lists it. Refused (operation_failed at at): a notes master without a body placeholder or that cannot be read, a strict deck needing a new notes slide, a notes slide with no body placeholder or several, a slide with several notes slides or a missing one. unreadable_target when the slide's relationships or its notes slide cannot be read.".into(), false),
        def::<DocumentSetPropertiesSpec>("document.set_properties", "Set the deck's core properties (/docProps/core.xml) as read's properties show them; there is no at. Each field given is set (\"\" writes an empty value), a field left out keeps its value, and a value the deck already has writes nothing. At least one field; a value with a control character other than tab, line feed or carriage return is invalid_operation at the field. last_modified_by, revision and created are never changed; modified becomes the time of the save, as with every plan that changes the document. A deck with no core properties gets /docProps/core.xml, its content type and a package relationship. changed has the entry {\"id\": \"document\"} with the properties that changed. unreadable_target: core properties that cannot be read (not well formed, a root other than cp:coreProperties, two package relationships to core properties, or one to a part the deck lacks); at the field: a property stored twice or holding elements. operation_failed: a deck without core properties whose /docProps/core.xml exists unrelated.".into(), false),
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
            no_ops: NO_OPS,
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
        type_ = "list of 4 lengths",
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
        doc = "The object's name; left out, the one PowerPoint gives: what it is and its id less one, \"Rectangle 5\"."
    )]
    pub name: Opt<String>,
    #[tag(
        json = "geom",
        doc = "A preset shape by its name in OOXML, such as rect, round_rect, ellipse or right_arrow; for a connector straight_connector1, bent_connector3 or curved_connector3."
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
        doc = "\"none\", or a colour: \"#FF0000\", {\"scheme\": \"accent1\"}."
    )]
    pub fill: Opt<FillSpec>,
    #[tag(
        json = "line",
        doc = "\"none\", or the properties of the outline to set; those left out keep their value. A line with no colour of its own or from a style gets the text colour, tx1."
    )]
    pub line: Opt<LineSpec>,
    #[tag(json = "html", doc = "The text, as read shows html (see help html).")]
    pub html: Opt<String>,
    #[tag(
        json = "text_block",
        doc = "Properties of the text's frame; those left out keep their value."
    )]
    pub text_block: Opt<BodySpec>,
    #[tag(
        json = "from_glue",
        doc = "What a connector's start is glued to: \"s12:top\" (the connection site of object s12, on the same slide, nearest the middle of its top; or right, bottom, left), \"s12:3\" (the site by its number, from 0, as read --detail sites shows n), \"$name:right\", or \"none\". from is then that site's point, unless given."
    )]
    pub start: Opt<String>,
    #[tag(json = "to_glue", doc = "The same for a connector's end.")]
    pub end: Opt<String>,
    #[tag(
        json = "from",
        type_ = "list of 2 lengths",
        doc = "[x, y], a connector's start on the slide."
    )]
    pub from: Opt<[f64; 2]>,
    #[tag(
        json = "to",
        type_ = "list of 2 lengths",
        doc = "[x, y], a connector's end on the slide."
    )]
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
/// raster fallback is image, or "none"; crop and fill_rect are sides in
/// percent; fit is stretch (or tile, writable back unchanged only);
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
        doc = "What is cut off the image at each side, in percent of its size: one number for all four, or an object; sides left out keep their value."
    )]
    pub crop: Opt<cli::Sides>,
    #[tag(
        json = "fit",
        doc = "How the image fills the picture; tile is taken only where read shows it.",
        enum_ = "stretch,tile"
    )]
    pub fit: Opt<String>,
    #[tag(
        json = "fill_rect",
        doc = "How far inside the picture's sides the image is drawn, in percent of the picture's size: one number for all four, or an object; sides left out keep their value."
    )]
    pub fill_rect: Opt<cli::Sides>,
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
        doc = "A preset shape by its name in OOXML, such as rect, round_rect, ellipse or right_arrow; for a connector straight_connector1, bent_connector3 or curved_connector3."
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
        doc = "\"none\", or a colour: \"#FF0000\", {\"scheme\": \"accent1\"}."
    )]
    pub fill: Opt<FillSpec>,
    #[tag(
        json = "line",
        doc = "\"none\", or the properties of the outline to set; those left out keep their value. A line with no colour of its own or from a style gets the text colour, tx1."
    )]
    pub line: Opt<LineSpec>,
    #[tag(json = "html", doc = "The text, as read shows html (see help html).")]
    pub html: Opt<String>,
    #[tag(
        json = "text_block",
        doc = "Properties of the text's frame; those left out keep their value."
    )]
    pub text_block: Opt<BodySpec>,
    #[tag(
        json = "from_glue",
        doc = "What a connector's start is glued to: \"s12:top\" (the connection site of object s12, on the same slide, nearest the middle of its top; or right, bottom, left), \"s12:3\" (the site by its number, from 0, as read --detail sites shows n), \"$name:right\", or \"none\". It does not move the end: give from too."
    )]
    pub start: Opt<String>,
    #[tag(json = "to_glue", doc = "The same for a connector's end; give to too.")]
    pub end: Opt<String>,
    #[tag(
        json = "from",
        type_ = "list of 2 lengths",
        doc = "[x, y], a connector's start on the slide."
    )]
    pub from: Opt<[f64; 2]>,
    #[tag(
        json = "to",
        type_ = "list of 2 lengths",
        doc = "[x, y], a connector's end on the slide."
    )]
    pub to: Opt<[f64; 2]>,
    #[tag(
        json = "first",
        doc = "Which way an elbow connector leaves its start: h, level, or v, upright.",
        enum_ = "h,v"
    )]
    pub first: Opt<String>,
    #[tag(
        json = "elbows",
        type_ = "list of list of 2 lengths",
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
        type_ = "length",
        doc = "In the plan's units; with units emu a whole number. At most 2147483647 EMU either way."
    )]
    pub dx: Opt<f64>,
    #[tag(json = "dy", type_ = "length", doc = "As dx.")]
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
    #[tag(
        json = "name",
        doc = "The copy's name; without it the copy has the original's."
    )]
    pub name: Opt<String>,
    #[tag(json = "dx", type_ = "length", doc = "As object.move's dx.")]
    pub dx: Opt<f64>,
    #[tag(json = "dy", type_ = "length", doc = "As object.move's dy.")]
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

/// GroupCreateSpec is object.group.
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
        doc = "The group's name; left out, the one PowerPoint gives: \"Group 5\", its id less one."
    )]
    pub name: Opt<String>,
}

impl PlanOp for GroupCreateSpec {
    fn op_name(&self) -> String {
        "object.group".into()
    }
}

/// GroupUngroupSpec is object.ungroup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupUngroupSpec {
    #[tag(json = "at", doc = "The group (slide3/s40), or $name.")]
    pub target: String,
}

impl PlanOp for GroupUngroupSpec {
    fn op_name(&self) -> String {
        "object.ungroup".into()
    }
}

/// GroupFitSpec is object.fit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct GroupFitSpec {
    #[tag(json = "at", doc = "The group (slide3/s40), or $name.")]
    pub target: String,
}

impl PlanOp for GroupFitSpec {
    fn op_name(&self) -> String {
        "object.fit".into()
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
        doc = "The object, as read shows its id (slide3/s17), or $name; or a table cell, slide3/s17/row:2/cell:1; or \"document\", every text find searches: the shapes, table cells and speaker notes of every slide."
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
            add.fill.v.color.unwrap().fields.scheme,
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
                r#"{"ops": [{"op": "table.insert", "at": "slide1"}]}"#,
                r#"unknown operation "table.insert""#,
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
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "fill": 4}]}"#,
                "or an object, found a number",
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "line": "red"}]}"#,
                r#"want "none" or an object"#,
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text_block": {"insets": {}}}]}"#,
                "insets: give at least one of left, top, right, bottom",
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text_block": {"insets": [1,2,3,4]}}]}"#,
                "found a list",
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text": {"wrap": "none"}}]}"#,
                r#"unknown field "text""#,
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "line": {"head": "oval"}}]}"#,
                r#"unknown field "head""#,
            ),
            (
                r#"{"ops": [{"op": "object.move", "at": "slide1/s1", "dx": "2px"}]}"#,
                r#""2px" is not a length"#,
            ),
            (
                r#"{"ops": [{"op": "object.set", "at": "slide1/s1", "crop": "2cm"}]}"#,
                "expected a number for all four sides",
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
            br#"{"ops": [{"op": "object.set", "at": "slide1/s1", "text_block": {"valign": "middle", "insets": {"top": 3.6, "bottom": 1e300},
            "rot": 0.5, "num_col": 2, "rtl_col": false, "upright": true, "font_scale": 62.5}}]}"#,
        )
        .unwrap();
        let body = spec::<SetSpec>(&p, 0).text_block.v;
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
        assert_eq!(err.to_string(), "text_block.rot: 1e+06 is out of range");
    }
}
