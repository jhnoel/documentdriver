use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pmlTypes holds each tabulated PresentationML complex type's children in schema
/// order.
pub(crate) static PML_TYPES: &'static [(&'static str, &'static [Slot])] = &[
    ("p:CT_Connector", &[
    Slot { names: &[Child { prefix: "p", local: "nvCxnSpPr", type_: "p:CT_ConnectorNonVisual" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "spPr", type_: "a:CT_ShapeProperties" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "style", type_: "a:CT_ShapeStyle" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "extLst", type_: "p:CT_ExtensionListModify" }], multi: false },
]),
    ("p:CT_ConnectorNonVisual", &[
    Slot { names: &[Child { prefix: "p", local: "cNvPr", type_: "a:CT_NonVisualDrawingProps" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "cNvCxnSpPr", type_: "a:CT_NonVisualConnectorProperties" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "nvPr", type_: "p:CT_ApplicationNonVisualDrawingProps" }], multi: false },
]),
    ("p:CT_GroupShape", &[
    Slot { names: &[Child { prefix: "p", local: "nvGrpSpPr", type_: "p:CT_GroupShapeNonVisual" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "grpSpPr", type_: "a:CT_GroupShapeProperties" }], multi: false },
    Slot { names: &[
    Child { prefix: "p", local: "sp", type_: "p:CT_Shape" },
    Child { prefix: "p", local: "grpSp", type_: "p:CT_GroupShape" },
    Child { prefix: "p", local: "graphicFrame", type_: "p:CT_GraphicalObjectFrame" },
    Child { prefix: "p", local: "cxnSp", type_: "p:CT_Connector" },
    Child { prefix: "p", local: "pic", type_: "p:CT_Picture" },
    Child { prefix: "p", local: "contentPart", type_: "p:CT_Rel" },
], multi: true },
    Slot { names: &[Child { prefix: "p", local: "extLst", type_: "p:CT_ExtensionListModify" }], multi: false },
]),
    ("p:CT_GroupShapeNonVisual", &[
    Slot { names: &[Child { prefix: "p", local: "cNvPr", type_: "a:CT_NonVisualDrawingProps" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "cNvGrpSpPr", type_: "a:CT_NonVisualGroupDrawingShapeProps" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "nvPr", type_: "p:CT_ApplicationNonVisualDrawingProps" }], multi: false },
]),
    ("p:CT_Picture", &[
    Slot { names: &[Child { prefix: "p", local: "nvPicPr", type_: "p:CT_PictureNonVisual" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "blipFill", type_: "a:CT_BlipFillProperties" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "spPr", type_: "a:CT_ShapeProperties" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "style", type_: "a:CT_ShapeStyle" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "extLst", type_: "p:CT_ExtensionListModify" }], multi: false },
]),
    ("p:CT_PictureNonVisual", &[
    Slot { names: &[Child { prefix: "p", local: "cNvPr", type_: "a:CT_NonVisualDrawingProps" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "cNvPicPr", type_: "a:CT_NonVisualPictureProperties" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "nvPr", type_: "p:CT_ApplicationNonVisualDrawingProps" }], multi: false },
]),
    ("p:CT_Presentation", &[
    Slot { names: &[Child { prefix: "p", local: "sldMasterIdLst", type_: "p:CT_SlideMasterIdList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "notesMasterIdLst", type_: "p:CT_NotesMasterIdList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "handoutMasterIdLst", type_: "p:CT_HandoutMasterIdList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "sldIdLst", type_: "p:CT_SlideIdList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "sldSz", type_: "p:CT_SlideSize" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "notesSz", type_: "a:CT_PositiveSize2D" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "smartTags", type_: "p:CT_SmartTags" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "embeddedFontLst", type_: "p:CT_EmbeddedFontList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "custShowLst", type_: "p:CT_CustomShowList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "photoAlbum", type_: "p:CT_PhotoAlbum" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "custDataLst", type_: "p:CT_CustomerDataList" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "kinsoku", type_: "p:CT_Kinsoku" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "defaultTextStyle", type_: "a:CT_TextListStyle" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "modifyVerifier", type_: "p:CT_ModifyVerifier" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "extLst", type_: "p:CT_ExtensionList" }], multi: false },
]),
    ("p:CT_Shape", &[
    Slot { names: &[Child { prefix: "p", local: "nvSpPr", type_: "p:CT_ShapeNonVisual" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "spPr", type_: "a:CT_ShapeProperties" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "style", type_: "a:CT_ShapeStyle" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "txBody", type_: "a:CT_TextBody" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "extLst", type_: "p:CT_ExtensionListModify" }], multi: false },
]),
    ("p:CT_ShapeNonVisual", &[
    Slot { names: &[Child { prefix: "p", local: "cNvPr", type_: "a:CT_NonVisualDrawingProps" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "cNvSpPr", type_: "a:CT_NonVisualDrawingShapeProps" }], multi: false },
    Slot { names: &[Child { prefix: "p", local: "nvPr", type_: "p:CT_ApplicationNonVisualDrawingProps" }], multi: false },
]),
];

/// pmlAttrs maps the tabulated PresentationML complex types, and the types of
/// tabulated types' children, to their attributes' simple types (xsd: for
/// built-ins).
pub(crate) static PML_ATTRS: &'static [(&'static str, &'static [(&'static str, &'static str)])] = &[
    ("p:CT_ApplicationNonVisualDrawingProps", &[("isPhoto", "xsd:boolean"), ("userDrawn", "xsd:boolean")]),
    ("p:CT_ExtensionListModify", &[("mod", "xsd:boolean")]),
    ("p:CT_GraphicalObjectFrame", &[("bwMode", "a:ST_BlackWhiteMode")]),
    ("p:CT_Kinsoku", &[("invalEndChars", "xsd:string"), ("invalStChars", "xsd:string"), ("lang", "xsd:string")]),
    ("p:CT_ModifyVerifier", &[
    ("algIdExt", "xsd:unsignedInt"),
    ("algIdExtSource", "xsd:string"),
    ("algorithmName", "xsd:string"),
    ("cryptAlgorithmClass", "s:ST_AlgClass"),
    ("cryptAlgorithmSid", "xsd:unsignedInt"),
    ("cryptAlgorithmType", "s:ST_AlgType"),
    ("cryptProvider", "xsd:string"),
    ("cryptProviderType", "s:ST_CryptProv"),
    ("cryptProviderTypeExt", "xsd:unsignedInt"),
    ("cryptProviderTypeExtSource", "xsd:string"),
    ("hashData", "xsd:base64Binary"),
    ("hashValue", "xsd:base64Binary"),
    ("saltData", "xsd:base64Binary"),
    ("saltValue", "xsd:base64Binary"),
    ("spinCount", "xsd:unsignedInt"),
    ("spinValue", "xsd:unsignedInt"),
]),
    ("p:CT_PhotoAlbum", &[
    ("bw", "xsd:boolean"),
    ("frame", "p:ST_PhotoAlbumFrameShape"),
    ("layout", "p:ST_PhotoAlbumLayout"),
    ("showCaptions", "xsd:boolean"),
]),
    ("p:CT_Presentation", &[
    ("autoCompressPictures", "xsd:boolean"),
    ("bookmarkIdSeed", "p:ST_BookmarkIdSeed"),
    ("compatMode", "xsd:boolean"),
    ("conformance", "s:ST_ConformanceClass"),
    ("embedTrueTypeFonts", "xsd:boolean"),
    ("firstSlideNum", "xsd:int"),
    ("removePersonalInfoOnSave", "xsd:boolean"),
    ("rtl", "xsd:boolean"),
    ("saveSubsetFonts", "xsd:boolean"),
    ("serverZoom", "a:ST_Percentage"),
    ("showSpecialPlsOnTitleSld", "xsd:boolean"),
    ("strictFirstAndLastChars", "xsd:boolean"),
]),
    ("p:CT_Shape", &[("useBgFill", "xsd:boolean")]),
    ("p:CT_SlideSize", &[
    ("cx", "p:ST_SlideSizeCoordinate"),
    ("cy", "p:ST_SlideSizeCoordinate"),
    ("type", "p:ST_SlideSizeType"),
]),
];

/// pmlSimple holds the PresentationML simple types the attribute tables use,
/// each resolved through its restriction chain: the built-in it ends in,
/// union members, enumeration, inclusive integer bounds, patterns (each
/// must match) and lengths.
pub(crate) static PML_SIMPLE: &'static [(&'static str, Simple)] = &[
    ("p:ST_BookmarkIdSeed", Simple { base: "xsd:unsignedInt", union: &[], list: "", enum_: &[], min: 1, max: 2147483647, has_min: true, has_max: true, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("p:ST_PhotoAlbumFrameShape", Simple { base: "xsd:token", union: &[], list: "", enum_: &[
    "frameStyle1",
    "frameStyle2",
    "frameStyle3",
    "frameStyle4",
    "frameStyle5",
    "frameStyle6",
    "frameStyle7",
], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("p:ST_PhotoAlbumLayout", Simple { base: "xsd:token", union: &[], list: "", enum_: &["fitToSlide", "1pic", "2pic", "4pic", "1picTitle", "2picTitle", "4picTitle"], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("p:ST_SlideSizeCoordinate", Simple { base: "xsd:int", union: &[], list: "", enum_: &[], min: 914400, max: 51206400, has_min: true, has_max: true, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
    ("p:ST_SlideSizeType", Simple { base: "xsd:token", union: &[], list: "", enum_: &[
    "screen4x3",
    "letter",
    "A4",
    "35mm",
    "overhead",
    "banner",
    "custom",
    "ledger",
    "A3",
    "B4ISO",
    "B5ISO",
    "B4JIS",
    "B5JIS",
    "hagakiCard",
    "screen16x9",
    "screen16x10",
], min: 0, max: 0, has_min: false, has_max: false, patterns: &[], length: 0, min_len: 0, max_len: 0 }),
];
