use std::collections::BTreeMap;
use std::sync::LazyLock;

/// OpStatus is the status of one operation on one object kind.
pub type OpStatus = &'static str;

/// Operation statuses.
pub const IMPLEMENTED: &str = "implemented";

/// the plan fails with a reason the design gives
pub const REFUSED_BY_DESIGN: &str = "refused-by-design";

/// the plan fails with ops.ErrNotImplemented
pub const NOT_YET: &str = "not-yet";

/// the design excludes it
pub const OP_NON_GOAL: &str = "non-goal";

/// Kinds are the matrix's columns: the design's object kinds, slide
/// for the slide operations, and document for the operations on the
/// package (document.set_properties).
pub static KINDS: &[&str] = &["shape", "connector", "group", "picture", "other", "slide", "document"];

/// OpRow is one row of the operation matrix: an operation of the design's
/// table, or one field of object.set, with its status per kind ("" where
/// the operation does not apply to the kind).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpRow {
    pub op: &'static str,
    pub field: &'static str,
    pub cells: BTreeMap<&'static str, OpStatus>,
    pub notes: BTreeMap<&'static str, String>,
}

/// otherReadOnly notes the cells refused because graphic frames and
/// content parts are read-only (design: Objects).
const OTHER_READ_ONLY: &str =
    "graphic frames and ink are read-only (id, kind, bounds, raw XML); refused when the operation resolves its target";

/// tableShapeNote begins the notes of the row and column operations.
const TABLE_SHAPE_NOTE: &str = "tables only (graphic frames holding an a:tbl), run on the merged table fixture (pptxtest.MergedTableSlide)";

/// The status of a row per kind.
macro_rules! cells {
    ($($kind:literal: $status:ident),* $(,)?) => { BTreeMap::from([$(($kind, $status)),*]) };
}

/// The notes of a row per kind, each a sum of fragments.
macro_rules! notes {
    ($($kind:literal: $first:tt $(+ $more:tt)*),* $(,)?) => { BTreeMap::from([$(($kind, [$first $(, $more)*].concat())),*]) };
}

/// Operations is the operation matrix, checked by running each cell's plan
/// on the probe deck (TestOperationsMatchBehaviour): implemented cells
/// must succeed, not-yet cells fail with ops.ErrNotImplemented, refused
/// and non-goal cells fail with another error.
pub static OPERATIONS: LazyLock<Vec<OpRow>> = LazyLock::new(|| {
    vec![
        OpRow {
            op: "object.add",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["group": "groups come from group.create", "picture": "from a PNG, JPEG or GIF file, or an SVG with its raster fallback; identical media bytes share one part", "other": "adding charts, SmartArt or OLE objects is a non-goal"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.add",
            field: "path",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN],
            notes: notes!["shape": "a freeform: box plus path; open paths with fill none and arrows on the line", "connector": "a connector is drawn by its preset"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.add",
            field: "at (a group)",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "picture": IMPLEMENTED],
            notes: notes!["shape": "into a group (its front); the box is in slide space; the frame is not refitted (group-frame hazard)"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "name",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "box, rot, flip_h, flip_v",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "geom, adj",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["group": "a group has no geometry"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "path",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["shape": "a preset becomes a custom geometry; geom with a preset switches back", "connector": "a connector is drawn by its preset; an open path is a shape", "group": "a group has no geometry", "picture": "the picture is clipped to the path"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "custom (cxn, rect)",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["shape": "sites and the text rectangle; adjust values, guides and handles are formulas, writable back as shown", "connector": "a connector is drawn by its preset", "group": "a group has no geometry"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "fill",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": IMPLEMENTED, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["connector": "a connector's fill is never drawn: only none (fill none row)", "picture": "a picture's fill is its image"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "fill none",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["connector": "a:noFill, as PowerPoint writes it on connectors", "picture": "a picture's fill is its image"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "line",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["group": "a group has no outline"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "from_glue, to_glue",
            cells: cells!["shape": REFUSED_BY_DESIGN, "connector": IMPLEMENTED, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["shape": "only connectors are glued"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "from, to",
            cells: cells!["shape": REFUSED_BY_DESIGN, "connector": IMPLEMENTED, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["shape": "endpoints need a connector preset"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "html",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["connector": "only shapes hold text"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "text (anchor, wrap, insets)",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["shape": "on a shape with a text body; object.add takes it with html", "connector": "only shapes hold text"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "text (autofit, vert, columns, flags)",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["shape": "on a shape with a text body; a new normAutofit holds only the scales given", "connector": "only shapes hold text"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "descr, title, hidden",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "tx_box",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": REFUSED_BY_DESIGN],
            notes: notes!["connector": "only shapes are text boxes", "other": "graphic frames and ink are read-only"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "image, svg",
            cells: cells!["shape": REFUSED_BY_DESIGN, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["shape": "picture fills of shapes are shown by type and replaced only by none or solid", "picture": "a new or shared media part; the old one is removed only when nothing refers to it"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "crop, fit, fill_rect",
            cells: cells!["shape": REFUSED_BY_DESIGN, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["shape": "only pictures have a blip fill of their own", "picture": "fit becomes stretch; a tile is writable back unchanged only"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.set",
            field: "locks",
            cells: cells!["shape": REFUSED_BY_DESIGN, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": IMPLEMENTED, "other": OP_NON_GOAL],
            notes: notes!["shape": "a:picLocks belongs to pictures"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.move",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY],
            ..OpRow::default()
        },
        OpRow {
            op: "object.delete",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY, "picture": "its media is removed when nothing else refers to it (a group's pictures too)"],
            ..OpRow::default()
        },
        OpRow {
            op: "object.duplicate",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY],
            ..OpRow::default()
        },
        OpRow {
            op: "object.reorder",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": REFUSED_BY_DESIGN],
            notes: notes!["other": OTHER_READ_ONLY],
            ..OpRow::default()
        },
        OpRow {
            op: "group.create",
            cells: cells!["shape": IMPLEMENTED, "connector": IMPLEMENTED, "group": IMPLEMENTED, "picture": IMPLEMENTED, "other": IMPLEMENTED],
            notes: notes!["shape": "objects of one container; the frame encloses them with chOff/chExt equal to off/ext, so no child changes", "other": "a read-only object moves into the group; its own XML is not written"],
            ..OpRow::default()
        },
        OpRow {
            op: "group.ungroup",
            cells: cells!["group": IMPLEMENTED],
            notes: notes!["group": "children baked into the container's space (Place, Unplace); refused when a child cannot be expressed, the group is hidden or has effects, or a child takes the group's fill"],
            ..OpRow::default()
        },
        OpRow {
            op: "group.fit",
            cells: cells!["group": IMPLEMENTED],
            notes: notes!["group": "the frame recomputed from the children, which do not move (within 2 EMU)"],
            ..OpRow::default()
        },
        OpRow {
            op: "text.set",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            notes: notes!["connector": "only shapes hold text"],
            ..OpRow::default()
        },
        OpRow {
            op: "text.replace",
            cells: cells!["shape": IMPLEMENTED, "connector": REFUSED_BY_DESIGN, "group": REFUSED_BY_DESIGN, "picture": REFUSED_BY_DESIGN, "other": OP_NON_GOAL],
            ..OpRow::default()
        },
        OpRow {
            op: "row.insert",
            cells: cells!["other": IMPLEMENTED],
            notes: notes!["other": TABLE_SHAPE_NOTE + "; the new rows copy the row's height and cell properties, empty; a row span the insertion falls inside grows"],
            ..OpRow::default()
        },
        OpRow {
            op: "row.delete",
            cells: cells!["other": IMPLEMENTED],
            notes: notes!["other": TABLE_SHAPE_NOTE + "; a row span loses the deleted rows; refused for every row and for a merge's anchor row when the merge reaches past"],
            ..OpRow::default()
        },
        OpRow {
            op: "column.insert",
            cells: cells!["other": IMPLEMENTED],
            notes: notes!["other": TABLE_SHAPE_NOTE + "; the new columns copy the column's width and cells, empty; the frame grows"],
            ..OpRow::default()
        },
        OpRow {
            op: "column.delete",
            cells: cells!["other": IMPLEMENTED],
            notes: notes!["other": TABLE_SHAPE_NOTE + "; a column span loses the deleted columns; the frame shrinks"],
            ..OpRow::default()
        },
        OpRow {
            op: "xml.set",
            cells: cells!["shape": NOT_YET, "connector": NOT_YET, "group": NOT_YET, "picture": NOT_YET, "other": NOT_YET],
            ..OpRow::default()
        },
        OpRow {
            op: "slide.add",
            cells: cells!["slide": IMPLEMENTED],
            notes: notes!["slide": "run on the probe deck and the layouts fixture (testdeck.SlidesLayouts): a slide part with the layout's placeholders, empty, as PowerPoint writes a new slide, placed at the end or beside to and in its section; a deck with no slide list gets one where CT_Presentation places it"],
            ..OpRow::default()
        },
        OpRow {
            op: "slide.delete",
            cells: cells!["slide": IMPLEMENTED],
            notes: notes!["slide": "run on the four-slide fixture (testdeck.Slides): the slide list, custom shows, sections and what only the slide reaches; refused for the only slide and a slide another part links to"],
            ..OpRow::default()
        },
        OpRow {
            op: "slide.reorder",
            cells: cells!["slide": IMPLEMENTED],
            notes: notes!["slide": "run on the four-slide fixture: the slide list, and the target's section"],
            ..OpRow::default()
        },
        OpRow {
            op: "slide.duplicate",
            cells: cells!["slide": IMPLEMENTED],
            notes: notes!["slide": "run on the four-slide fixture and its chart variant (testdeck.SlidesChart): the slide part, its notes slide, comments, tags, chart and embedded workbook copied, layout and media shared, placed in the slide list and its section; refused for modern comments"],
            ..OpRow::default()
        },
        OpRow {
            op: "slide.set_speaker_notes",
            cells: cells!["slide": IMPLEMENTED],
            notes: notes!["slide": "run on the notes fixture (testdeck.Notes): the body placeholder of the slide's notes slide written through text.set's writer, or a notes slide made from the notes master; refused without a notes master or a body placeholder"],
            ..OpRow::default()
        },
        OpRow {
            op: "document.set_properties",
            cells: cells!["document": IMPLEMENTED],
            notes: notes!["document": "run on the probe deck, which has no core properties: docProps/core.xml added with its Override and package relationship (coreprops.Set); on a deck with the part, only the properties given change"],
            ..OpRow::default()
        },
    ]
});
