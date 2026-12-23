use cli::Encoded;
use std::sync::LazyLock;

/// Points is a non-negative length in twentieths of a point (twips). The
/// wire form is points, a multiple of 0.05; it is written back as an
/// integer when whole and as a float otherwise.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct Points(pub i64);

/// SignedPoints is a paragraph indentation in twentieths of a point; the
/// rules bound it (indentMsg). It is always written as a float.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SignedPoints(pub i64);

/// Whole is a whole number a plan gives: a count, a position, a level, a
/// start. Its size is bounded by its field's rule, and by what a JSON
/// number holds exactly (maxWhole).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct Whole(pub u64);

/// maxWhole is the largest whole number up to which every one is exact as
/// a JSON number (2^53 - 1).
pub(crate) const MAX_WHOLE: u64 = 9007199254740991;

impl Whole {
    /// Int is w as an int, the largest int when it does not fit.
    pub fn int(self) -> i64 {
        i64::try_from(self.0).unwrap_or(i64::MAX)
    }
}

/// pointsFrom converts points to twips. The number must be the one a
/// multiple of 0.05 is written as (the float64 nearest it), with no
/// tolerance: 0.15 is, 12.000000000001 is not.
pub(crate) fn points_from(f: f64) -> std::result::Result<i64, &'static str> {
    let n = (f * 20.0).round();
    if n / 20.0 != f {
        return Err("point values must be multiples of 0.05");
    }
    // The cast saturates.
    Ok(n as i64)
}

impl Points {
    /// Float returns the length in points.
    pub fn float(self) -> f64 {
        self.0 as f64 / 20.0
    }

    /// encodeJSON returns the Points value as an integer or float.
    pub fn encode_plan(&self) -> Encoded {
        if self.0 % 20 == 0 {
            let n = self.0 / 20;
            return u64::try_from(n).map_or(Encoded::I64(n), Encoded::U64);
        }
        Encoded::F64(self.float())
    }
}

impl SignedPoints {
    /// Float returns the length in points.
    pub fn float(self) -> f64 {
        self.0 as f64 / 20.0
    }

    /// encodeJSON returns signed points as a float value.
    pub fn encode_plan(&self) -> Encoded {
        Encoded::F64(self.float())
    }
}

/// ParagraphAddress is a paragraph id (eight uppercase hexadecimal digits,
/// any value: a stored w14:paraId outside ECMA-376's 00000001 to 7FFFFFFF
/// is still the paragraph's address, as read shows it; with "~N" for the
/// Nth paragraph sharing a duplicated stored id) or an alias ("$name") an
/// earlier operation defined.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ParagraphAddress(pub String);

impl ParagraphAddress {
    /// IsAlias reports whether the address is an alias.
    pub fn is_alias(&self) -> bool {
        self.0.starts_with('$')
    }
}

/// InsertAnchor is where insert_paragraph inserts: a paragraph address or
/// "table:N" (N >= 1, written back without sign or leading zeros).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertAnchor(pub String);

/// ParagraphContent is paragraph.insert's html: one paragraph's inline
/// content, or a list of them (List set).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ParagraphContent {
    #[tag(go = "Items")]
    pub items: Vec<String>,
    #[tag(go = "List")]
    pub list: bool,
}

impl ParagraphContent {
    /// encodeJSON returns paragraph content as one string or a list.
    pub fn encode_plan(&self) -> Encoded {
        if !self.list {
            return Encoded::String(self.items.first().cloned().unwrap_or_default());
        }
        Encoded::Array(self.items.iter().cloned().map(Encoded::String).collect())
    }
}

/// SourceHash is the plan's base: "sha256:" and 64 lowercase hex digits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SourceHash(pub String);

/// ChangeMode is how a plan's edits are recorded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ChangeMode(pub String);

/// The change modes.
pub const MODE_TRACK: &str = "track";

pub const MODE_DIRECT: &str = "direct";

/// Redline is how a tracked replacement is marked (docs/contract.md,
/// section 3).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct Redline(pub String);

/// The redlines: the words that differ, or the old text and the new whole.
pub const REDLINE_AUTO: &str = "auto";

pub const REDLINE_EXACT: &str = "exact";

/// InsertPosition is before or after an anchor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertPosition(pub String);

/// CommentStatus is a comment's open or resolved state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentStatus(pub String);

/// ChromeKind is a header or footer slot: default, first or even.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ChromeKind(pub String);

/// unitEnums are the plan's unit enums by type name, each in the order the
/// reference lists them.
pub(crate) static UNIT_ENUMS: LazyLock<
    std::collections::BTreeMap<&'static str, &'static [&'static str]>,
> = LazyLock::new(|| {
    std::collections::BTreeMap::from([
        ("ChangeMode", &["track", "direct"][..]),
        ("Redline", &["auto", "exact"][..]),
        ("ChromeKind", &["default", "first", "even"][..]),
        ("CommentStatus", &["open", "resolved"][..]),
        (
            "HighlightColor",
            &[
                "black",
                "blue",
                "cyan",
                "green",
                "magenta",
                "red",
                "yellow",
                "white",
                "darkBlue",
                "darkCyan",
                "darkGreen",
                "darkMagenta",
                "darkRed",
                "darkYellow",
                "darkGray",
                "lightGray",
                "none",
            ][..],
        ),
        ("InsertPosition", &["before", "after"][..]),
    ])
});

/// UnitEnum returns the values of the plan's unit enum named by its
/// type name ("ChangeMode", "HighlightColor"), or nil.
pub fn unit_enum(name: &str) -> &'static [&'static str] {
    UNIT_ENUMS.get(name).copied().unwrap_or_default()
}

/// HighlightColor is an ST_HighlightColor palette entry; none is an
/// explicit off override.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct HighlightColor(pub String);

/// TableWidth is a table or cell width: auto, points, or a percentage.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct TableWidth {
    /// auto, points or percent
    #[tag(go = "Unit")]
    pub unit: String,
    #[tag(go = "Points")]
    pub points: Points,
    #[tag(go = "Percent")]
    pub percent: f64,
}

impl TableWidth {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        let mut unit = cli::field_doc(
            "unit",
            "!string",
            "What value counts; auto lets Word choose the width.",
        );
        unit.enum_ = ["auto", "points", "percent"].map(String::from).into();
        cli::ObjectHelp {
            name: "Width",
            fields: vec![
                unit,
                cli::field_doc(
                    "value",
                    "number",
                    "Points, 0 to 1584, or a percentage above 0, at most 100; not with auto.",
                ),
            ],
            forms: &[],
        }
    }

    /// encodeJSON returns the table width with its unit and value.
    pub fn encode_plan(&self) -> Encoded {
        let mut out = vec![("unit".to_string(), Encoded::String(self.unit.clone()))];
        match self.unit.as_str() {
            "points" => out.push(("value".to_string(), self.points.encode_plan())),
            "percent" => out.push(("value".to_string(), Encoded::F64(self.percent))),
            _ => {}
        }
        Encoded::Object(out)
    }
}

/// LineSpacing is a paragraph's line spacing: a multiple of single
/// spacing, or an exact or minimum height in points.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct LineSpacing {
    /// multiple, exact or at_least
    #[tag(go = "Mode")]
    pub mode: String,
    #[tag(go = "Multiple")]
    pub multiple: f64,
    #[tag(go = "Points")]
    pub points: Points,
}

impl LineSpacing {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        let mut mode = cli::field_doc("mode", "!string", "What value counts.");
        mode.enum_ = ["multiple", "exact", "at_least"].map(String::from).into();
        cli::ObjectHelp {
            name: "LineSpacing",
            fields: vec![
                mode,
                cli::field_doc(
                    "value",
                    "!number",
                    "Lines, at most 132, for multiple; points, 0 to 1584, for exact and at_least.",
                ),
            ],
            forms: &[],
        }
    }

    /// encodeJSON returns the line spacing with its mode and value.
    pub fn encode_plan(&self) -> Encoded {
        let val = if self.mode == "multiple" {
            Encoded::F64(self.multiple)
        } else {
            self.points.encode_plan()
        };
        Encoded::Object(vec![
            ("mode".to_string(), Encoded::String(self.mode.clone())),
            ("value".to_string(), val),
        ])
    }
}

/// TableBorder is one border of a table or cell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TableBorder {
    #[tag(
        json = "style",
        enum_ = "nil,none,single,double,dotted,dashed,dotDash,dotDotDash,triple,wave,doubleWave",
        schema = "w:ST_Border",
        doc = "nil and none draw no line."
    )]
    pub style: String,
    #[tag(
        json = "color",
        default_ = "null",
        doc = "#RRGGBB, with A to F in upper case."
    )]
    pub color: Option<String>,
    #[tag(
        json = "width",
        default_ = "null",
        doc = "0.25 to 12, in steps of 0.25."
    )]
    pub width: Option<Points>,
}

/// TableBorders are the borders of a table or cell.
#[derive(Clone, Default, godrive::Plan)]
pub struct TableBorders {
    #[tag(json = "top", default_ = "null", doc = "The top edge.")]
    pub top: Option<TableBorder>,
    #[tag(json = "left", default_ = "null", doc = "The left edge.")]
    pub left: Option<TableBorder>,
    #[tag(json = "bottom", default_ = "null", doc = "The bottom edge.")]
    pub bottom: Option<TableBorder>,
    #[tag(json = "right", default_ = "null", doc = "The right edge.")]
    pub right: Option<TableBorder>,
    #[tag(
        json = "inside_horizontal",
        default_ = "null",
        doc = "The lines between rows."
    )]
    pub inside_horizontal: Option<TableBorder>,
    #[tag(
        json = "inside_vertical",
        default_ = "null",
        doc = "The lines between columns."
    )]
    pub inside_vertical: Option<TableBorder>,
}

/// CellPadding is the space between a cell's border and its content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CellPadding {
    #[tag(json = "top", default_ = "null", doc = "0 to 1584.")]
    pub top: Option<Points>,
    #[tag(json = "right", default_ = "null", doc = "0 to 1584.")]
    pub right: Option<Points>,
    #[tag(json = "bottom", default_ = "null", doc = "0 to 1584.")]
    pub bottom: Option<Points>,
    #[tag(json = "left", default_ = "null", doc = "0 to 1584.")]
    pub left: Option<Points>,
}

/// TableFormat is format_table's properties.
#[derive(Clone, Default, godrive::Plan)]
pub struct TableFormat {
    #[tag(
        json = "width",
        default_ = "null",
        doc = "{\"unit\": \"points\", \"value\": 200}, {\"unit\": \"percent\", \"value\": 50} or {\"unit\": \"auto\"}."
    )]
    pub width: Option<TableWidth>,
    #[tag(
        json = "column_widths",
        default_ = "null",
        doc = "One width for each column of the grid."
    )]
    pub column_widths: Option<Vec<Points>>,
    #[tag(
        json = "layout",
        default_ = "null",
        enum_ = "autofit,fixed",
        schema = "w:ST_TblLayoutType",
        doc = "fixed keeps the column widths; autofit lets Word fit them to the content."
    )]
    pub layout: Option<String>,
    #[tag(
        json = "alignment",
        default_ = "null",
        enum_ = "left,center,right",
        schema = "w:ST_JcTable",
        doc = "Where the table stands between the margins."
    )]
    pub alignment: Option<String>,
    #[tag(
        json = "borders",
        default_ = "null",
        doc = "The sides given are set, the others stay."
    )]
    pub borders: Option<TableBorders>,
    #[tag(
        json = "cell_spacing",
        default_ = "null",
        doc = "The space between cells."
    )]
    pub cell_spacing: Option<Points>,
    #[tag(
        json = "padding",
        default_ = "null",
        doc = "The space inside every cell; the sides given are set."
    )]
    pub padding: Option<CellPadding>,
    #[tag(
        json = "style",
        default_ = "null",
        doc = "The id of a table style of the document."
    )]
    pub style: Option<String>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "width,column_widths,layout,alignment,borders,cell_spacing,padding,style",
        doc = "Properties to remove, so that the table has its style's."
    )]
    pub clear: Vec<String>,
}

/// CellFormat is format_cell's properties.
#[derive(Clone, Default, godrive::Plan)]
pub struct CellFormat {
    #[tag(
        json = "width",
        default_ = "null",
        doc = "{\"unit\": \"points\", \"value\": 200}, {\"unit\": \"percent\", \"value\": 50} or {\"unit\": \"auto\"}."
    )]
    pub width: Option<TableWidth>,
    #[tag(
        json = "borders",
        default_ = "null",
        doc = "The sides given are set, the others stay."
    )]
    pub borders: Option<TableBorders>,
    #[tag(
        json = "fill",
        default_ = "null",
        doc = "#RRGGBB, with A to F in upper case."
    )]
    pub fill: Option<String>,
    #[tag(
        json = "padding",
        default_ = "null",
        doc = "The space inside the cell; the sides given are set."
    )]
    pub padding: Option<CellPadding>,
    #[tag(
        json = "vertical_alignment",
        default_ = "null",
        enum_ = "top,center,bottom",
        schema = "w:ST_VerticalJc",
        doc = "Where the content stands in the cell."
    )]
    pub vertical_alignment: Option<String>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "width,borders,fill,padding,vertical_alignment",
        doc = "Properties to remove, so that the cell has its table's."
    )]
    pub clear: Vec<String>,
}

/// RowFormat is format_row's properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RowFormat {
    #[tag(
        json = "height",
        default_ = "null",
        doc = "The height height_rule speaks of."
    )]
    pub height: Option<Points>,
    #[tag(
        json = "height_rule",
        default_ = "null",
        enum_ = "auto,at_least=atLeast,exact",
        schema = "w:ST_HeightRule",
        doc = "auto: as high as the content; at_least: height or more; exact: height, whatever the content."
    )]
    pub height_rule: Option<String>,
    #[tag(
        json = "repeating_header",
        default_ = "null",
        doc = "The row is repeated at the top of each page (with the rows above it)."
    )]
    pub repeating_header: Option<bool>,
    #[tag(
        json = "allow_split",
        default_ = "null",
        doc = "The row may break across pages."
    )]
    pub allow_split: Option<bool>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "height,height_rule,repeating_header,allow_split",
        doc = "Properties to remove from the row."
    )]
    pub clear: Vec<String>,
}

/// ListLevel is one level of a new multilevel list; its array position is
/// the level (0..8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ListLevel {
    #[tag(
        json = "format",
        enum_ = "bullet,decimal,lowerLetter,upperLetter,lowerRoman,upperRoman",
        schema = "w:ST_NumberFormat",
        doc = "Bullets, or numbers of this kind."
    )]
    pub format: String,
    #[tag(
        json = "label",
        doc = "The marker's text: \"%1.\" is the level's own number at level 0, \"%1.%2\" with the one above at level 1; for a bullet the character."
    )]
    pub label: String,
    #[tag(json = "start", default_ = "null", doc = "The level's first number.")]
    pub start: Option<Whole>,
    #[tag(
        json = "restart_after",
        doc = "Restart after this zero-based ancestor level; omitted uses Word's default.",
        default_ = "null"
    )]
    pub restart_after: Option<Whole>,
    #[tag(
        json = "indent_left",
        default_ = "null",
        doc = "From the left margin, -1584 to 1584."
    )]
    pub indent_left: Option<SignedPoints>,
    #[tag(
        json = "indent_right",
        default_ = "null",
        doc = "From the right margin, -1584 to 1584."
    )]
    pub indent_right: Option<SignedPoints>,
    #[tag(
        json = "first_line_indent",
        default_ = "null",
        doc = "The first line's, from indent_left; negative is hanging. -1584 to 1584."
    )]
    pub first_line_indent: Option<SignedPoints>,
    #[tag(json = "marker_bold", default_ = "null", doc = "The marker is bold.")]
    pub marker_bold: Option<bool>,
    #[tag(
        json = "marker_italic",
        default_ = "null",
        doc = "The marker is italic."
    )]
    pub marker_italic: Option<bool>,
    #[tag(json = "marker_font", default_ = "null", doc = "The marker's font.")]
    pub marker_font: Option<String>,
    #[tag(json = "marker_color", default_ = "null", doc = "RRGGBB, without #.")]
    pub marker_color: Option<String>,
}

/// TextEdit is one replacement inside a revise_text scope.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct TextEdit {
    #[tag(json = "select", doc = "The exact text, as read shows it.")]
    pub select: String,
    #[tag(
        json = "with",
        doc = "The new text; \"\" deletes. Plain text: a tab is \\t, a line break \\n."
    )]
    pub with: String,
    #[tag(
        json = "occurrence",
        doc = "1-based match within the scope; omit when `select` is unique there.",
        default_ = "null"
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "all,omitzero",
        doc = "Replace every match within the scope.",
        default_ = "false"
    )]
    pub all: bool,
}
