use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// planField is one plan field of a spec, for decodeFields: its wire
/// name, whether a rule of the operation's grammar requires it, the
/// decode of a present value, and whether its strings reach the
/// drawing's XML as they are (XML: decodeFields refuses a character XML
/// cannot store, cli.Decoder.XMLText).
#[derive(Clone)]
pub(crate) struct PlanField {
    pub name: String,
    pub required: bool,
    pub decode: Rc<dyn Fn(&cli::Value, &str, &cli::Decoder)>,
    pub xml: bool,
}

/// decodeFields decodes the object v into the handlers fields at path:
/// the op member is skipped, an unknown member and a missing required
/// member are invalid_plan faults with the member's or the operation's
/// path, and each present member is handed to its handler in text order.
/// Only a missing required member is recorded here; a handler records
/// the faults of its own value.
pub(crate) fn decode_fields(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder, fields: &[PlanField]) {
    todo!()
}

impl PaintSpec {
    /// DecodePlan implements cli.PlanDecoder: "none", {"hex": "#RRGGBB"}
    /// (solid), or a pattern fill {"pattern", "hex", "bg"} (docs/contract.md
    /// §3, Pattern fills): pattern a name of vsd.FillPatternIndex or a
    /// FillPattern number from 2 to 24 (a number or its string), hex the
    /// pattern's colour (default #000000), bg the background, a colour
    /// (#RRGGBB or {"hex"}) or "none" (the default). A colour that is not
    /// #RRGGBB and a pattern that is neither are invalid_operation faults
    /// at the member; an unknown member, a missing hex on a solid fill and
    /// any other form are invalid_plan faults.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// defaultPatternHex is a pattern fill's colour when the plan gives
/// none: black, the colour of line art (docs/contract.md §3).
pub(crate) const DEFAULT_PATTERN_HEX: &str = "#000000";

/// decodeFillColor decodes a fill colour at path: a string "#RRGGBB",
/// or, when object is true (bg), also {"hex": "#RRGGBB"}; it returns the
/// upper-case hex and false after recording a fault.
pub(crate) fn decode_fill_color(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder, object: bool) -> Option<String> {
    todo!()
}

/// checkFillHex returns hex in upper case, or records an
/// invalid_operation fault at path when it is not #RRGGBB.
pub(crate) fn check_fill_hex(hex: &str, path: &str, v: Option<&cli::Value>, d: &mut cli::Decoder) -> Option<String> {
    todo!()
}

/// decodeFillPattern decodes a pattern at path to its stored FillPattern
/// number as a string: a name of vsd.FillPatternIndex, or a whole
/// number from vsd.FillPatternMin to vsd.FillPatternMax given as a
/// number or a string. Anything else is an invalid_operation fault
/// naming the names, and "" is returned.
pub(crate) fn decode_fill_pattern(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> String {
    todo!()
}

impl LineSpec {
    /// DecodePlan implements cli.PlanDecoder: "none" or an object with w, a
    /// colour (a string #RRGGBB or {"hex": "#RRGGBB"}) and dash (a string or
    /// a number, as stored), with an invalid_operation fault for a colour
    /// that is not #RRGGBB.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// decodeLineEnd decodes one arrowhead: a string (a name, "none", or
/// an index string) or {arrow, size}; size must be a number from 0 to
/// 6 (invalid_operation otherwise). Whether the arrow is written is
/// decided against the document when the op runs.
pub(crate) fn decode_line_end(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Option<Rc<LineEndSpec>> {
    todo!()
}

impl ShadowSpec {
    /// DecodePlan implements cli.PlanDecoder: "none" or {color,
    /// transparency, offset}; color as line.color, transparency 0 to 100,
    /// offset two finite numbers.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// decodeLineColor decodes one line colour value into l: a string
/// #RRGGBB stored in upper case, or an object {"hex": "#RRGGBB"}.
pub(crate) fn decode_line_color(l: &mut LineSpec, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
    todo!()
}

impl ObjectAddSpec {
    /// DecodePlan implements cli.PlanDecoder for object.add.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl ObjectSetSpec {
    /// DecodePlan implements cli.PlanDecoder for object.set.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl TextSetSpec {
    /// DecodePlan implements cli.PlanDecoder for text.set.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl PropAddSpec {
    /// DecodePlan implements cli.PlanDecoder for prop.add.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl PropSetSpec {
    /// DecodePlan implements cli.PlanDecoder for prop.set.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl PageAddSpec {
    /// DecodePlan implements cli.PlanDecoder for page.add.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl PageRenameSpec {
    /// DecodePlan implements cli.PlanDecoder for page.rename.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl PageSetSpec {
    /// DecodePlan implements cli.PlanDecoder for page.set.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl TextBlockSpec {
    /// DecodePlan implements cli.PlanDecoder: an object {box, angle,
    /// valign, margins, background} with at least one member. box is four
    /// finite numbers (positive width and height are checked when it is
    /// written, as the box read shows is a no-op whatever its size), angle finite
    /// degrees; valign is top, middle or
    /// bottom; margins one number (all four sides) or four, each finite and
    /// 0 or more; background "none", #RRGGBB, or {hex, transparency} with
    /// transparency 0 to 100. A value out of range is an invalid_operation
    /// fault at the member; an unknown member, an empty object and any
    /// other form are invalid_plan faults.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// decodeMargins decodes text margins: one number for all four sides or
/// [left, top, right, bottom], each finite and 0 or more; nil after a
/// fault.
pub(crate) fn decode_margins(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Vec<f64> {
    todo!()
}

/// decodeTextBg decodes a text background: "none", "#RRGGBB", or
/// {"hex", "transparency"}; nil after a fault.
pub(crate) fn decode_text_bg(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Option<Rc<TextBgSpec>> {
    todo!()
}

/// decodePaths decodes object.add's paths: a non-empty array of
/// objects {points, closed}, points required. A value of another form,
/// an unknown member and a missing points are invalid_plan faults; the
/// points themselves are checked by the path rules.
pub(crate) fn decode_paths(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Vec<PathSpec> {
    todo!()
}
