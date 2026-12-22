use crate::*;

/// Category is which style attribute of a shape governs a cell when the
/// shape and its master leave it out (format notes section 2,
/// inheritance step 3).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Category {
    #[default]
    NoStyle = 0,
    LineCategory = 1,
    FillCategory = 2,
    TextCategory = 3,
    PageCategory = 4,
}

/// StyleCategory returns the category of a shape-level cell, or of a
/// section's cells (Character, Paragraph, Tabs are text). The table
/// is designer-owned with provenance (MS-VSDX StyleSheet_Type and the
/// ShapeSheet reference); a cell not on it is NoStyle and never comes
/// from a style. Chunk V1 fills the table from the design note.
pub fn style_category(section: &str, cell: &str) -> Category {
    match section {
        SECTION_CHARACTER | SECTION_PARAGRAPH | "Tabs" => return Category::TextCategory,
        "" => {}
        _ => return Category::NoStyle,
    }
    match cell {
        "LineWeight" | "LineColor" | "LinePattern" | "Rounding" | "EndArrowSize" | "BeginArrow"
        | "EndArrow" | "LineCap" | "BeginArrowSize" | "LineColorTrans" | "CompoundType" => {
            Category::LineCategory
        }
        "FillForegnd"
        | "FillBkgnd"
        | "FillPattern"
        | "ShdwForegnd"
        | "ShdwBkgnd"
        | "ShdwPattern"
        | "FillForegndTrans"
        | "FillBkgndTrans"
        | "ShdwForegndTrans"
        | "ShdwBkgndTrans"
        | "ShapeShdwType"
        | "ShapeShdwOffsetX"
        | "ShapeShdwOffsetY"
        | "ShapeShdwObliqueAngle"
        | "ShapeShdwScaleFactor"
        | "ShapeShdwBlur"
        | "ShapeShdwShow" => Category::FillCategory,
        "LeftMargin" | "RightMargin" | "TopMargin" | "BottomMargin" | "VerticalAlign"
        | "TextBkgnd" | "DefaultTabStop" | "TextDirection" | "TextBkgndTrans" => {
            Category::TextCategory
        }
        CELL_ORIENTATION => Category::PageCategory,
        _ => Category::NoStyle,
    }
}
