use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Element local names of the Visio parts (MS-VSDX section 2.3; format
/// notes sections 2 to 8).
pub const ELEM_VISIO_DOCUMENT: &str = "VisioDocument";

pub const ELEM_PAGES: &str = "Pages";

pub const ELEM_PAGE: &str = "Page";

pub const ELEM_PAGE_SHEET: &str = "PageSheet";

pub const ELEM_MASTERS: &str = "Masters";

pub const ELEM_MASTER: &str = "Master";

pub const ELEM_PAGE_CONTENTS: &str = "PageContents";

pub const ELEM_MASTER_CONTENTS: &str = "MasterContents";

pub const ELEM_SHAPES: &str = "Shapes";

pub const ELEM_SHAPE: &str = "Shape";

pub const ELEM_CELL: &str = "Cell";

pub const ELEM_SECTION: &str = "Section";

pub const ELEM_ROW: &str = "Row";

pub const ELEM_TEXT: &str = "Text";

pub const ELEM_CONNECTS: &str = "Connects";

pub const ELEM_CONNECT: &str = "Connect";

pub const ELEM_STYLE_SHEETS: &str = "StyleSheets";

pub const ELEM_STYLE_SHEET: &str = "StyleSheet";

pub const ELEM_FACE_NAMES: &str = "FaceNames";

pub const ELEM_FOREIGN_DATA: &str = "ForeignData";

pub const ELEM_COMMENTS: &str = "Comments";

pub const ELEM_REL: &str = "Rel";

pub const ELEM_CHAR_MARK: &str = "cp";

pub const ELEM_PARA_MARK: &str = "pp";

pub const ELEM_TAB_MARK: &str = "tp";

pub const ELEM_FIELD: &str = "fld";

pub const FORMULA_INHERITED: &str = "Inh";

pub const FORMULA_NONE: &str = "No Formula";

pub const VALUE_THEMED: &str = "Themed";

pub const SHAPE_TYPE_GROUP: &str = "Group";

pub const SHAPE_TYPE_FOREIGN: &str = "Foreign";

pub const SHAPE_TYPE_GUIDE: &str = "Guide";

pub const SECTION_PROPERTY: &str = "Property";

pub const SECTION_CHARACTER: &str = "Character";

pub const SECTION_PARAGRAPH: &str = "Paragraph";

pub const SECTION_CONNECTION: &str = "Connection";

pub const SECTION_LAYER: &str = "Layer";

pub const SECTION_GEOMETRY: &str = "Geometry";

pub const SECTION_FIELD: &str = "Field";

pub const SECTION_HYPERLINK: &str = "Hyperlink";

pub const TO_CELL_PIN: &str = "PinX";

pub const TO_CELL_CONNECTION_PFX: &str = "Connections.X";

pub const FROM_CELL_BEGIN: &str = "BeginX";

pub const FROM_CELL_END: &str = "EndX";

/// Shape-level cell names the reader shows (format notes section 3).
pub const CELL_PIN_X: &str = "PinX";

pub const CELL_PIN_Y: &str = "PinY";

pub const CELL_WIDTH: &str = "Width";

pub const CELL_HEIGHT: &str = "Height";

pub const CELL_LOC_PIN_X: &str = "LocPinX";

pub const CELL_LOC_PIN_Y: &str = "LocPinY";

pub const CELL_ANGLE: &str = "Angle";

pub const CELL_FLIP_X: &str = "FlipX";

pub const CELL_FLIP_Y: &str = "FlipY";

pub const CELL_BEGIN_X: &str = "BeginX";

pub const CELL_BEGIN_Y: &str = "BeginY";

pub const CELL_END_X: &str = "EndX";

pub const CELL_END_Y: &str = "EndY";

pub const CELL_PAGE_WIDTH: &str = "PageWidth";

pub const CELL_PAGE_HEIGHT: &str = "PageHeight";

pub const CELL_ORIENTATION: &str = "PrintPageOrientation";

pub const CELL_LAYER_MEMBER: &str = "LayerMember";

pub const CELL_FILL_FOREGND: &str = "FillForegnd";

pub const CELL_FILL_PATTERN: &str = "FillPattern";

pub const CELL_FILL_BKGND: &str = "FillBkgnd";

/// CellFillBkgndTrans is the background's transparency, a fraction
/// from 0 (opaque) to 1 (clear).
pub const CELL_FILL_BKGND_TRANS: &str = "FillBkgndTrans";

pub const CELL_LINE_COLOR: &str = "LineColor";

pub const CELL_LINE_WEIGHT: &str = "LineWeight";

pub const CELL_LINE_PATTERN: &str = "LinePattern";

pub const CELL_BEGIN_ARROW: &str = "BeginArrow";

pub const CELL_END_ARROW: &str = "EndArrow";

pub const CELL_BEGIN_ARROW_SIZE: &str = "BeginArrowSize";

pub const CELL_END_ARROW_SIZE: &str = "EndArrowSize";

pub const CELL_SHDW_PATTERN: &str = "ShdwPattern";

pub const CELL_SHDW_FOREGND: &str = "ShdwForegnd";

pub const CELL_SHDW_FOREGND_TRANS: &str = "ShdwForegndTrans";

pub const CELL_SHAPE_SHDW_TYPE: &str = "ShapeShdwType";

pub const CELL_SHAPE_SHDW_OFFSET_X: &str = "ShapeShdwOffsetX";

pub const CELL_SHAPE_SHDW_OFFSET_Y: &str = "ShapeShdwOffsetY";

pub const CELL_SHAPE_SHDW_BLUR: &str = "ShapeShdwBlur";

pub const CELL_SHAPE_SHDW_OBLIQUE: &str = "ShapeShdwObliqueAngle";

pub const CELL_SHAPE_SHDW_SCALE: &str = "ShapeShdwScaleFactor";

/// Text block and text layout cells the drawing view reads
/// (model.Options.Draw) and the text_block field writes: the text
/// block's transform in the shape's local space, its margins, its
/// vertical alignment, its background colour and transparency, the
/// Character and Paragraph cells of a row, and a Geometry section's
/// flags.
pub const CELL_TXT_PIN_X: &str = "TxtPinX";

pub const CELL_TXT_PIN_Y: &str = "TxtPinY";

pub const CELL_TXT_WIDTH: &str = "TxtWidth";

pub const CELL_TXT_HEIGHT: &str = "TxtHeight";

pub const CELL_TXT_LOC_PIN_X: &str = "TxtLocPinX";

pub const CELL_TXT_LOC_PIN_Y: &str = "TxtLocPinY";

/// 1 when the text is written top to bottom.
pub const CELL_TEXT_DIRECTION: &str = "TextDirection";
pub const CELL_TXT_ANGLE: &str = "TxtAngle";

pub const CELL_LEFT_MARGIN: &str = "LeftMargin";

pub const CELL_RIGHT_MARGIN: &str = "RightMargin";

pub const CELL_TOP_MARGIN: &str = "TopMargin";

pub const CELL_BOTTOM_MARGIN: &str = "BottomMargin";

pub const CELL_VERTICAL_ALIGN: &str = "VerticalAlign";

pub const CELL_TEXT_BKGND: &str = "TextBkgnd";

pub const CELL_TEXT_BKGND_TRANS: &str = "TextBkgndTrans";

pub const CELL_CHAR_FONT: &str = "Font";

pub const CELL_CHAR_SIZE: &str = "Size";

pub const CELL_CHAR_COLOR: &str = "Color";

pub const CELL_CHAR_STYLE: &str = "Style";

pub const CELL_CHAR_STRIKE: &str = "Strikethru";

pub const CELL_PARA_HORZ_ALIGN: &str = "HorzAlign";

pub const CELL_PARA_BULLET: &str = "Bullet";

pub const CELL_PARA_BULLET_STR: &str = "BulletStr";

pub const CELL_PARA_SP_LINE: &str = "SpLine";

pub const CELL_GEOM_NO_FILL: &str = "NoFill";

pub const CELL_GEOM_NO_LINE: &str = "NoLine";

pub const CELL_GEOM_NO_SHOW: &str = "NoShow";

/// Hyperlink row cells (MS-VSDX Hyperlink section; the ShapeSheet's
/// Hyperlinks columns), in the order HyperlinkCells lists them, which
/// is the order a Hyperlink row is written in.
pub const CELL_LINK_DESCRIPTION: &str = "Description";

pub const CELL_LINK_ADDRESS: &str = "Address";

pub const CELL_LINK_SUB_ADDRESS: &str = "SubAddress";

pub const CELL_LINK_EXTRA_INFO: &str = "ExtraInfo";

pub const CELL_LINK_FRAME: &str = "Frame";

pub const CELL_LINK_SORT_KEY: &str = "SortKey";

pub const CELL_LINK_NEW_WINDOW: &str = "NewWindow";

pub const CELL_LINK_DEFAULT: &str = "Default";

pub const CELL_LINK_INVISIBLE: &str = "Invisible";

/// HyperlinkCells are the cells of a Hyperlink row in the order vsdx
/// writes them: the six text cells, then the three boolean cells.
pub static HYPERLINK_CELLS: [&str; 9] = [
    "Description",
    "Address",
    "SubAddress",
    "ExtraInfo",
    "Frame",
    "SortKey",
    "NewWindow",
    "Default",
    "Invisible",
];

/// Layer row cells (MS-VSDX Layer section, a page sheet's indexed
/// rows), in the order LayerCells lists them.
pub const CELL_LAYER_NAME: &str = "Name";

pub const CELL_LAYER_COLOR: &str = "Color";

pub const CELL_LAYER_STATUS: &str = "Status";

pub const CELL_LAYER_VISIBLE: &str = "Visible";

pub const CELL_LAYER_PRINT: &str = "Print";

pub const CELL_LAYER_ACTIVE: &str = "Active";

pub const CELL_LAYER_LOCK: &str = "Lock";

pub const CELL_LAYER_SNAP: &str = "Snap";

pub const CELL_LAYER_GLUE: &str = "Glue";

pub const CELL_LAYER_NAME_UNIV: &str = "NameUniv";

pub const CELL_LAYER_COLOR_TRANS: &str = "ColorTrans";

/// LayerCells are the cells of a Layer row in the order Visio writes
/// them (the corpus's Visio-saved drawings, e.g. vsdx-js
/// tests/Connectors.vsdx, visio/pages/pages.xml), which is the order a
/// new Layer row is written in.
pub static LAYER_CELLS: [&str; 11] = [
    "Name",
    "Color",
    "Status",
    "Visible",
    "Print",
    "Active",
    "Lock",
    "Snap",
    "Glue",
    "NameUniv",
    "ColorTrans",
];

/// ArrowNames maps the stored arrow indexes the contract names
/// (docs/contract.md §3, Line ends) to their names; ArrowIndex is the
/// reverse. An index not in the table is shown as its stored string
/// (ArrowStored decides what a plan's arrow writes).
pub static ARROW_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> = LazyLock::new(|| {
    BTreeMap::from([
        ("0", "none"),
        ("10", "dot"),
        ("4", "triangle"),
        ("5", "stealth"),
    ])
});

pub static ARROW_INDEX: LazyLock<BTreeMap<&'static str, &'static str>> = LazyLock::new(|| {
    BTreeMap::from([
        ("dot", "10"),
        ("none", "0"),
        ("stealth", "5"),
        ("triangle", "4"),
    ])
});

/// FillPatternNames maps the stored FillPattern numbers the contract
/// names (docs/contract.md §3, Pattern fills) to their names;
/// FillPatternIndex is the reverse. A pattern from FillPatternMin to
/// FillPatternMax not in the table is shown as its stored number. The
/// numbers are the Fill dialog's pattern list in order (0 transparent,
/// 1 solid, 2 "Dark upward diagonal", ...), and LibreOffice's import
/// (libvisio) draws each as the hatch the name says, except dots (8)
/// and cross_hatch_fine (24), which it draws as a dense triple hatch.
/// That Visio draws them so is Visio unconfirmed (VE19).
pub static FILL_PATTERN_NAMES: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("19", "horizontal_fine"),
            ("2", "hatch_up"),
            ("20", "vertical_fine"),
            ("21", "hatch_down_fine"),
            ("22", "hatch_up_fine"),
            ("23", "grid_fine"),
            ("24", "cross_hatch_fine"),
            ("3", "grid"),
            ("4", "cross_hatch"),
            ("5", "hatch_down"),
            ("6", "horizontal"),
            ("7", "vertical"),
            ("8", "dots"),
        ])
    });

pub static FILL_PATTERN_INDEX: LazyLock<BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        BTreeMap::from([
            ("cross_hatch", "4"),
            ("cross_hatch_fine", "24"),
            ("dots", "8"),
            ("grid", "3"),
            ("grid_fine", "23"),
            ("hatch_down", "5"),
            ("hatch_down_fine", "21"),
            ("hatch_up", "2"),
            ("hatch_up_fine", "22"),
            ("horizontal", "6"),
            ("horizontal_fine", "19"),
            ("vertical", "7"),
            ("vertical_fine", "20"),
        ])
    });

/// FillPatternMin and FillPatternMax bound the stored FillPattern
/// numbers that are patterns (MS-VSDX FillPattern cell: 0 none, 1
/// solid, 2 to 24 patterns, 25 to 40 gradients).
pub const FILL_PATTERN_MIN: i64 = 2;

pub const FILL_PATTERN_MAX: i64 = 24;

/// FillGradientMin and FillGradientMax bound the stored FillPattern
/// numbers that are gradients (MS-VSDX FillPattern cell, 25 to 40),
/// which read does not show (docs/contract.md §3, Pattern fills).
pub const FILL_GRADIENT_MIN: i64 = 25;

pub const FILL_GRADIENT_MAX: i64 = 40;
