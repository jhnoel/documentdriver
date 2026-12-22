use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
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
pub fn some<T: Clone + 'static>(v: &T) -> Opt<T> {
    todo!()
}

impl<T: Clone + 'static> Opt<T> {}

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
pub trait PlanOp {
    fn op_name(&self) -> String;
}

/// OpDef is one entry of the operation table: the name, a constructor of
/// its spec (whose struct tags give the plan fields) and its reference
/// text. The table drives decoding and `pptx help ops`.
#[derive(Clone)]
pub struct OpDef {
    pub name: String,
    pub new: Rc<dyn Fn() -> Rc<dyn PlanOp>>,
    pub summary: String,
    /// Pending operations are in the plan grammar but not implemented.
    pub pending: bool,
}

/// Ops is the operation table.
// PORT: the Go variable Ops (plan.go:58); use a LazyLock or thread_local if building it per call costs.
pub fn ops() -> Vec<OpDef> {
    todo!()
}

/// LookupOp returns the table entry named name.
pub fn lookup_op(name: &str) -> Option<OpDef> {
    todo!()
}

/// DecodePlan reads a plan (ParsePlan).
pub fn decode_plan(r: &mut dyn std::io::Read) -> std::result::Result<Plan, gostd::Error> {
    todo!()
}

/// ParsePlan decodes a plan's text with the shared plan decoder
/// (internal/cli): unknown fields anywhere, unknown operations, null
/// values and duplicate keys are errors, each with the path of the value
/// it is about. The error is a cli.Errors holding every fault found.
pub fn parse_plan(text: &[u8]) -> std::result::Result<Plan, gostd::Error> {
    todo!()
}

/// Transform holds the transform fields of object.add and object.set, in
/// slide space and the plan's units: box [x, y, w, h], rotation in
/// degrees, flips.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct Transform {
    #[tag(json = "box")]
    pub box_: Opt<[f64; 4]>,
    #[tag(json = "rot", doc = "Degrees clockwise; any number, stored modulo 360 as read shows it (-90 is 270).")]
    pub rot: Opt<f64>,
    #[tag(json = "flip_h")]
    pub flip_h: Opt<bool>,
    #[tag(json = "flip_v")]
    pub flip_v: Opt<bool>,
}

/// ColorSpec is a colour in the views' form: {"scheme": "accent1"} or
/// {"hex": "#FF0000"}, optionally with modifiers ("mods": [{"lumMod":
/// 75000}, "inv"]); {"rgb": "FF0000", "mods": [...]} for an sRGB colour
/// with modifiers; {"sys": ...} and {"preset": ...} as read. A "hex" next
/// to a reference is the displayed value the views derive: it may be given
/// back, and must then match. Type is a non-solid line fill shown as
/// {"type": "gradFill"}, writable only unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct ColorSpec {
    #[tag(json = "scheme")]
    pub scheme: Opt<String>,
    #[tag(json = "rgb")]
    pub rgb: Opt<String>,
    #[tag(json = "sys")]
    pub sys: Opt<String>,
    #[tag(json = "preset")]
    pub preset: Opt<String>,
    #[tag(json = "hsl")]
    pub hsl: Opt<[i64; 3]>,
    #[tag(json = "scrgb")]
    pub sc_rgb: Opt<[i64; 3]>,
    #[tag(json = "mods")]
    pub mods: Opt<Vec<gostd::json::RawMessage>>,
    #[tag(json = "hex")]
    pub hex: Opt<String>,
    #[tag(json = "type")]
    pub type_: Opt<String>,
    /// XML is the raw fill element read --detail full shows beside type:
    /// sent back, it must be the fill the object holds.
    #[tag(json = "xml")]
    pub xml: Opt<String>,
}

/// FillSpec is a fill in the views' form: "none", a colour (a solid fill),
/// or {"type": "gradFill"} for a fill shown as raw XML, writable only
/// unchanged.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct FillSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "Color")]
    pub color: Option<ColorSpec>,
}

impl FillSpec {
    /// DecodePlan implements cli.PlanDecoder: "none" or a colour object, with
    /// the path of any fault inside it.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// LineSpec is an outline in the views' form: "none", or the properties to
/// set: w in the plan's units, color, dash and cap as DrawingML names them,
/// head and tail as "triangle" or "triangle w=sm len=lg". Properties left
/// out keep the value shown.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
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

impl LineSpec {
    /// DecodePlan implements cli.PlanDecoder: "none" or an object of the
    /// properties to set, with the path of any fault inside it.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// InsetsSpec is a text body's insets in the plan's units: Sides are
/// left, top, right, bottom (lIns, tIns, rIns, bIns), each set only when
/// the plan gives it. The wire form is the array [left, top, right,
/// bottom] that --detail full shows (all four; not CSS order), or the
/// object {"left", "top", "right", "bottom"} with any non-empty subset,
/// the sides left out keeping the value shown.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct InsetsSpec {
    #[tag(go = "Sides")]
    pub sides: [Opt<f64>; 4],
}

impl InsetsSpec {
    // PORT: Go's HelpType on a pointer receiver is never consulted: left out.

    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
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
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct BodySpec {
    #[tag(json = "anchor")]
    pub anchor: Opt<String>,
    #[tag(json = "wrap")]
    pub wrap: Opt<String>,
    #[tag(json = "insets", doc = "[left, top, right, bottom], not CSS order; or {\"left\",\"top\",\"right\",\"bottom\"}, any subset, the rest keep their shown values.")]
    pub insets: Option<InsetsSpec>,
    #[tag(json = "autofit")]
    pub autofit: Opt<String>,
    #[tag(json = "font_scale")]
    pub font_scale: Opt<f64>,
    #[tag(json = "ln_spc_reduction")]
    pub ln_spc_reduction: Opt<f64>,
    #[tag(json = "vert")]
    pub vert: Opt<String>,
    #[tag(json = "rot")]
    pub rot: Opt<f64>,
    #[tag(json = "num_col")]
    pub num_col: Opt<i64>,
    #[tag(json = "spc_col")]
    pub spc_col: Opt<f64>,
    #[tag(json = "rtl_col")]
    pub rtl_col: Opt<bool>,
    #[tag(json = "anchor_ctr")]
    pub anchor_ctr: Opt<bool>,
    #[tag(json = "upright")]
    pub upright: Opt<bool>,
    #[tag(json = "vert_overflow")]
    pub vert_overflow: Opt<String>,
    #[tag(json = "horz_overflow")]
    pub horz_overflow: Opt<String>,
    #[tag(json = "compat_ln_spc")]
    pub compat_ln_spc: Opt<bool>,
    #[tag(json = "spc_first_last_para")]
    pub spc_first_last_para: Opt<bool>,
    #[tag(json = "from_word_art")]
    pub from_word_art: Opt<bool>,
    #[tag(json = "force_aa")]
    pub force_aa: Opt<bool>,
}

impl BodySpec {
    /// attrs returns the stored a:bodyPr attribute values the spec gives,
    /// in derive.BodyAttrs order (the insets and lengths rounded to whole EMU
    /// in units u), and the stored autofit scales. Values are checked by the
    /// caller against the schema.
    pub(crate) fn attrs(&self, u: &dyn std::any::Any) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
        todo!()
    }
}

/// emuString rounds an EMU length to whole EMU, out of range values
/// becoming a string the schema check refuses.
pub(crate) fn emu_string(x: f64) -> String {
    todo!()
}

/// AddSpec is object.add.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct AddSpec {
    /// At is the slide ("slide3") or group ("slide3/s40", "$name") to add
    /// into, in front.
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "as")]
    pub alias: Opt<String>,
    #[tag(json = "kind", enum_ = "shape,connector,picture")]
    pub kind: String,
    #[tag(json = "name", plan = "needed", doc = "Every object has a name; \"\" is allowed.")]
    pub name: Opt<String>,
    #[tag(json = "geom")]
    pub geom: Opt<String>,
    #[tag(json = "path")]
    pub path: Opt<PathSpec>,
    #[tag(embed)]
    pub transform: Transform,
    #[tag(json = "custom")]
    pub custom: Opt<CustomSpec>,
    /// the group to add into, from At (Compile)
    #[tag(json = "-")]
    pub parent: Opt<String>,
    #[tag(json = "fill")]
    pub fill: Opt<FillSpec>,
    #[tag(json = "line")]
    pub line: Opt<LineSpec>,
    #[tag(json = "html")]
    pub html: Opt<String>,
    #[tag(json = "text")]
    pub text: Opt<BodySpec>,
    /// glue: "s12:3" or "$name:1"
    #[tag(json = "from_glue")]
    pub start: Opt<String>,
    #[tag(json = "to_glue")]
    pub end: Opt<String>,
    #[tag(json = "from")]
    pub from: Opt<[f64; 2]>,
    #[tag(json = "to")]
    pub to: Opt<[f64; 2]>,
    #[tag(json = "first")]
    pub first: Opt<String>,
    #[tag(json = "adj")]
    pub adj: Opt<std::collections::BTreeMap<String, gostd::json::Value>>,
    #[tag(embed)]
    pub picture_fields: PictureFields,
    #[tag(embed)]
    pub non_visual: NonVisual,
}

impl PlanOp for AddSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// NonVisual holds the non-visual properties of object.add and object.set
/// in the views' form: descr (alternative text) and title as strings (""
/// removes them), hidden as a boolean, and txBox (a shape that is
/// PowerPoint's text box) as a boolean.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct NonVisual {
    #[tag(json = "descr")]
    pub descr: Opt<String>,
    #[tag(json = "title")]
    pub title: Opt<String>,
    #[tag(json = "hidden")]
    pub hidden: Opt<bool>,
    #[tag(json = "tx_box")]
    pub tx_box: Opt<bool>,
}

/// PictureFields are a picture's fields on object.add and object.set, in
/// the views' form. image is the image part as shown (a part of the deck)
/// or a local PNG, JPEG or GIF file; svg likewise for an SVG file, whose
/// raster fallback is image, or "none"; crop and fillRect are [l, t, r, b]
/// in percent; fit is stretch (or tile, writable back unchanged only);
/// locks sets the a:picLocks flags given, true or false, keeping the
/// others.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct PictureFields {
    #[tag(json = "image")]
    pub image: Opt<String>,
    #[tag(json = "svg")]
    pub svg: Opt<String>,
    #[tag(json = "crop")]
    pub crop: Opt<[f64; 4]>,
    #[tag(json = "fit")]
    pub fit: Opt<String>,
    #[tag(json = "fill_rect")]
    pub fill_rect: Opt<[f64; 4]>,
    #[tag(json = "locks")]
    pub locks: Opt<std::collections::BTreeMap<String, bool>>,
}

impl PictureFields {
    /// any reports whether any picture field is given.
    pub(crate) fn any(&self) -> bool {
        todo!()
    }
}

/// SetSpec is object.set: every written field is set, every absent field
/// is left as it is. Fields take the form the views show them in.
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct SetSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "name")]
    pub name: Opt<String>,
    #[tag(embed)]
    pub transform: Transform,
    #[tag(json = "geom")]
    pub geom: Opt<String>,
    #[tag(json = "adj")]
    pub adj: Opt<std::collections::BTreeMap<String, gostd::json::Value>>,
    #[tag(json = "path")]
    pub path: Opt<PathSpec>,
    #[tag(json = "custom")]
    pub custom: Opt<CustomSpec>,
    #[tag(json = "fill")]
    pub fill: Opt<FillSpec>,
    #[tag(json = "line")]
    pub line: Opt<LineSpec>,
    #[tag(json = "html")]
    pub html: Opt<String>,
    #[tag(json = "text")]
    pub text: Opt<BodySpec>,
    #[tag(json = "from_glue")]
    pub start: Opt<String>,
    #[tag(json = "to_glue")]
    pub end: Opt<String>,
    #[tag(json = "from")]
    pub from: Opt<[f64; 2]>,
    #[tag(json = "to")]
    pub to: Opt<[f64; 2]>,
    #[tag(json = "first")]
    pub first: Opt<String>,
    #[tag(json = "elbows")]
    pub elbows: Opt<Vec<[f64; 2]>>,
    #[tag(embed)]
    pub picture_fields: PictureFields,
    #[tag(embed)]
    pub non_visual: NonVisual,
}

impl PlanOp for SetSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// MoveSpec is object.move: translate by dx, dy applied to the exact
/// stored EMU.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct MoveSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "dx", doc = "In the plan's units; with units emu a whole number. At most what a coordinate holds (a:ST_Coordinate).")]
    pub dx: Opt<f64>,
    #[tag(json = "dy", doc = "As dx.")]
    pub dy: Opt<f64>,
}

impl PlanOp for MoveSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// DeleteSpec is object.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DeleteSpec {
    #[tag(json = "at")]
    pub target: String,
}

impl PlanOp for DeleteSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// DuplicateSpec is object.duplicate.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct DuplicateSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "as")]
    pub alias: Opt<String>,
    #[tag(json = "dx", doc = "As object.move's dx.")]
    pub dx: Opt<f64>,
    #[tag(json = "dy", doc = "As object.move's dy.")]
    pub dy: Opt<f64>,
}

impl PlanOp for DuplicateSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// ReorderSpec is object.reorder: to is front or back, or the address of
/// another object with position before or after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ReorderSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "to", doc = "front, back, or the address of another object on the slide.")]
    pub to: String,
    #[tag(json = "position", doc = "Required when to is an address.", enum_ = "before,after")]
    pub pos: Opt<String>,
    /// the object To addresses, from To (Compile)
    #[tag(json = "-")]
    pub ref_: Opt<String>,
}

impl PlanOp for ReorderSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// GroupCreateSpec is group.create.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct GroupCreateSpec {
    #[tag(json = "at")]
    pub targets: Vec<String>,
    #[tag(json = "as")]
    pub alias: Opt<String>,
    #[tag(json = "name", plan = "needed")]
    pub name: Opt<String>,
}

impl PlanOp for GroupCreateSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// GroupUngroupSpec is group.ungroup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct GroupUngroupSpec {
    #[tag(json = "at")]
    pub target: String,
}

impl PlanOp for GroupUngroupSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// GroupFitSpec is group.fit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct GroupFitSpec {
    #[tag(json = "at")]
    pub target: String,
}

impl PlanOp for GroupFitSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// TextSetSpec is text.set: the object's text body becomes html, in the
/// grammar the read view emits (internal/pptx/ops/text). "" is a body with one
/// empty paragraph; the field itself is required. Delete lists the
/// equations html leaves out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TextSetSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "html", plan = "needed")]
    pub html: Opt<String>,
    #[tag(json = "delete", doc = "Addresses of equations (slide3/s17/equation:1, as read shows them in data-ref; $name/equation:1 for an object an earlier op made with as) that html leaves out: they are deleted. An equation html leaves out and delete does not list is refused.")]
    pub delete: Opt<Vec<String>>,
}

impl PlanOp for TextSetSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// TextReplaceSpec is text.replace: select (non-empty) replaced by with
/// ("" deletes), in the run where each match starts. More than one match
/// needs occurrence (1-based) or all.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TextReplaceSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "select", plan = "needed", doc = "Exact text, not empty.")]
    pub find: Opt<String>,
    #[tag(json = "with", plan = "needed", doc = "Plain text; \"\" deletes.")]
    pub with: Opt<String>,
    #[tag(json = "all", doc = "Replace every match. Not with occurrence.")]
    pub all: Opt<bool>,
    #[tag(json = "occurrence", doc = "Which match, counting from 1.")]
    pub occ: Opt<i64>,
}

impl PlanOp for TextReplaceSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// SlideAddSpec is slide.add: a new slide made from the layout, at the
/// end of the deck or before or after the slide to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SlideAddSpec {
    #[tag(json = "layout", doc = "A slide layout as read lists it, such as slideLayout2.")]
    pub layout: String,
    #[tag(json = "as", doc = "An alias for the new slide: $name names it in later operations, as a slide and as the first segment of an object address ($name/s2).")]
    pub alias: Opt<String>,
    #[tag(json = "to", doc = "A slide to place the new slide beside, such as slide1; with position.")]
    pub to: Opt<String>,
    #[tag(json = "position", doc = "before or after to; only with to.", enum_ = "before,after")]
    pub pos: Opt<String>,
}

impl PlanOp for SlideAddSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// SlideDeleteSpec is slide.delete: at is the slide to delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SlideDeleteSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
}

impl PlanOp for SlideDeleteSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// SlideReorderSpec is slide.reorder: the slide at moves immediately
/// before or after the slide to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SlideReorderSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
    #[tag(json = "to", doc = "Another slide, such as slide1.")]
    pub to: String,
    #[tag(json = "position", plan = "needed", enum_ = "before,after")]
    pub pos: Opt<String>,
}

impl PlanOp for SlideReorderSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// SlideDuplicateSpec is slide.duplicate: the slide at is copied to a
/// new slide, right after it, or before or after the slide to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SlideDuplicateSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
    #[tag(json = "as", doc = "An alias for the copy: $name names it in later operations, as a slide and as the first segment of an object address ($name/s2).")]
    pub alias: Opt<String>,
    #[tag(json = "to", doc = "Another slide to place the copy beside, such as slide1; with position.")]
    pub to: Opt<String>,
    #[tag(json = "position", doc = "before or after to; only with to.", enum_ = "before,after")]
    pub pos: Opt<String>,
}

impl PlanOp for SlideDuplicateSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// SlideSetSpeakerNotesSpec is slide.set_speaker_notes: the speaker notes of the slide
/// at become html, in text.set's grammar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SlideSetSpeakerNotesSpec {
    #[tag(json = "at", doc = "A slide, such as slide3.")]
    pub at: String,
    #[tag(json = "html", plan = "needed", doc = "The notes in text.set's grammar; \"\" is one empty paragraph.")]
    pub html: Opt<String>,
}

impl PlanOp for SlideSetSpeakerNotesSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// XMLSetSpec is xml.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct XMLSetSpec {
    #[tag(json = "at")]
    pub target: String,
    #[tag(json = "xml")]
    pub xml: String,
}

impl PlanOp for XMLSetSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

impl AddSpec {
    /// opName returns "object.add" for an AddSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl SetSpec {
    /// opName returns "object.set" for a SetSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl MoveSpec {
    /// opName returns "object.move" for a MoveSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl DeleteSpec {
    /// opName returns "object.delete" for a DeleteSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl DuplicateSpec {
    /// opName returns "object.duplicate" for a DuplicateSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl ReorderSpec {
    /// opName returns "object.reorder" for a ReorderSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl GroupCreateSpec {
    /// opName returns "group.create" for a GroupCreateSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl GroupUngroupSpec {
    /// opName returns "group.ungroup" for a GroupUngroupSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl GroupFitSpec {
    /// opName returns "group.fit" for a GroupFitSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl TextSetSpec {
    /// opName returns "text.set" for a TextSetSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl TextReplaceSpec {
    /// opName returns "text.replace" for a TextReplaceSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl SlideAddSpec {
    /// opName returns "slide.add" for a SlideAddSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl SlideDeleteSpec {
    /// opName returns "slide.delete" for a SlideDeleteSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl SlideReorderSpec {
    /// opName returns "slide.reorder" for a SlideReorderSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl SlideDuplicateSpec {
    /// opName returns "slide.duplicate" for a SlideDuplicateSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl SlideSetSpeakerNotesSpec {
    /// opName returns "slide.set_speaker_notes" for a SlideSetSpeakerNotesSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl XMLSetSpec {
    /// opName returns "xml.set" for an XMLSetSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}
