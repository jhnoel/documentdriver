use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Content types used by at least 2 Office-authored files (see provenance.json).
pub const CT_APPLICATION_INKML_XML: &str = "application/inkml+xml";

pub const CT_APPLICATION_MSWORD: &str = "application/msword";

pub const CT_APPLICATION_OCTET_STREAM: &str = "application/octet-stream";

pub const CTMS_EXCEL: &str = "application/vnd.ms-excel";

pub const CTMS_EXCEL_CONTROLPROPERTIES: &str = "application/vnd.ms-excel.controlproperties+xml";

pub const CTMS_EXCEL_MACROSHEET: &str = "application/vnd.ms-excel.macrosheet+xml";

pub const CTMS_EXCEL_PERSON: &str = "application/vnd.ms-excel.person+xml";

pub const CTMS_EXCEL_RDRICHVALUE: &str = "application/vnd.ms-excel.rdrichvalue+xml";

pub const CTMS_EXCEL_RDRICHVALUESTRUCTURE: &str = "application/vnd.ms-excel.rdrichvaluestructure+xml";

pub const CTMS_EXCEL_RDRICHVALUETYPES: &str = "application/vnd.ms-excel.rdrichvaluetypes+xml";

pub const CTMS_EXCEL_RICHVALUEREL: &str = "application/vnd.ms-excel.richvaluerel+xml";

pub const CTMS_EXCEL_SHEET_MACRO_ENABLED12: &str = "application/vnd.ms-excel.sheet.macroEnabled.12";

pub const CTMS_EXCEL_SHEET_MACRO_ENABLED_MAIN: &str = "application/vnd.ms-excel.sheet.macroEnabled.main+xml";

pub const CTMS_EXCEL_TEMPLATE_MACRO_ENABLED_MAIN: &str = "application/vnd.ms-excel.template.macroEnabled.main+xml";

pub const CTMS_OFFICE_ACTIVE_X: &str = "application/vnd.ms-office.activeX";

pub const CT_APPLICATION_VND_MS_OFFICE_ACTIVE_X_XML: &str = "application/vnd.ms-office.activeX+xml";

pub const CTMS_OFFICE_CHARTCOLORSTYLE: &str = "application/vnd.ms-office.chartcolorstyle+xml";

pub const CTMS_OFFICE_CHARTEX: &str = "application/vnd.ms-office.chartex+xml";

pub const CTMS_OFFICE_CHARTSTYLE: &str = "application/vnd.ms-office.chartstyle+xml";

pub const CTMS_OFFICE_CLASSIFICATIONLABELS: &str = "application/vnd.ms-office.classificationlabels+xml";

pub const CTMS_OFFICE_DRAWINGML_DIAGRAM_DRAWING: &str = "application/vnd.ms-office.drawingml.diagramDrawing+xml";

pub const CTMS_OFFICE_VBA_PROJECT: &str = "application/vnd.ms-office.vbaProject";

pub const CTMS_OFFICE_WEBEXTENSION: &str = "application/vnd.ms-office.webextension+xml";

pub const CTMS_POWERPOINT_AUTHORS: &str = "application/vnd.ms-powerpoint.authors+xml";

pub const CTMS_POWERPOINT_CHANGESINFO: &str = "application/vnd.ms-powerpoint.changesinfo+xml";

pub const CTMS_POWERPOINT_REVISIONINFO: &str = "application/vnd.ms-powerpoint.revisioninfo+xml";

pub const CTMS_VISIO_DRAWING_MACRO_ENABLED_MAIN: &str = "application/vnd.ms-visio.drawing.macroEnabled.main+xml";

pub const CTMS_VISIO_DRAWING_MAIN: &str = "application/vnd.ms-visio.drawing.main+xml";

pub const CTMS_VISIO_MASTER: &str = "application/vnd.ms-visio.master+xml";

pub const CTMS_VISIO_MASTERS: &str = "application/vnd.ms-visio.masters+xml";

pub const CTMS_VISIO_PAGE: &str = "application/vnd.ms-visio.page+xml";

pub const CTMS_VISIO_PAGES: &str = "application/vnd.ms-visio.pages+xml";

pub const CTMS_VISIO_VALIDATION: &str = "application/vnd.ms-visio.validation+xml";

pub const CTMS_VISIO_WINDOWS: &str = "application/vnd.ms-visio.windows+xml";

pub const CTMS_WORD_KEY_MAP_CUSTOMIZATIONS: &str = "application/vnd.ms-word.keyMapCustomizations+xml";

pub const CTMS_WORD_STYLES_WITH_EFFECTS: &str = "application/vnd.ms-word.stylesWithEffects+xml";

pub const CT_CUSTOM_PROPERTIES: &str = "application/vnd.openxmlformats-officedocument.custom-properties+xml";

pub const CT_CUSTOM_XML_PROPERTIES: &str = "application/vnd.openxmlformats-officedocument.customXmlProperties+xml";

pub const CT_DRAWING: &str = "application/vnd.openxmlformats-officedocument.drawing+xml";

pub const CT_DRAWINGML_CHART: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";

pub const CT_DRAWINGML_CHARTSHAPES: &str = "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml";

pub const CT_DRAWINGML_DIAGRAM_COLORS: &str = "application/vnd.openxmlformats-officedocument.drawingml.diagramColors+xml";

pub const CT_DRAWINGML_DIAGRAM_DATA: &str = "application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml";

pub const CT_DRAWINGML_DIAGRAM_LAYOUT: &str = "application/vnd.openxmlformats-officedocument.drawingml.diagramLayout+xml";

pub const CT_DRAWINGML_DIAGRAM_STYLE: &str = "application/vnd.openxmlformats-officedocument.drawingml.diagramStyle+xml";

pub const CT_EXTENDED_PROPERTIES: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";

pub const CT_MODEL_DATA: &str = "application/vnd.openxmlformats-officedocument.model+data";

pub const CT_OLE_OBJECT: &str = "application/vnd.openxmlformats-officedocument.oleObject";

pub const CT_PRESENTATIONML_COMMENT_AUTHORS: &str = "application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml";

pub const CT_PRESENTATIONML_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.presentationml.comments+xml";

pub const CT_PRESENTATIONML_HANDOUT_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.handoutMaster+xml";

pub const CT_PRESENTATIONML_NOTES_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml";

pub const CT_PRESENTATIONML_NOTES_SLIDE: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml";

pub const CT_PRESENTATIONML_PRES_PROPS: &str = "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml";

pub const CT_PRESENTATIONML_PRESENTATION: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";

pub const CT_PRESENTATIONML_PRESENTATION_MAIN: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";

pub const CT_PRESENTATIONML_PRINTER_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.presentationml.printerSettings";

pub const CT_PRESENTATIONML_SLIDE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide";

pub const CT_APPLICATION_VND_OPENXMLFORMATS_OFFICEDOCUMENT_PRESENTATIONML_SLIDE_XML: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";

pub const CT_PRESENTATIONML_SLIDE_LAYOUT: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml";

pub const CT_PRESENTATIONML_SLIDE_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml";

pub const CT_PRESENTATIONML_TABLE_STYLES: &str = "application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml";

pub const CT_PRESENTATIONML_TAGS: &str = "application/vnd.openxmlformats-officedocument.presentationml.tags+xml";

pub const CT_PRESENTATIONML_TEMPLATE_MAIN: &str = "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml";

pub const CT_PRESENTATIONML_VIEW_PROPS: &str = "application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml";

pub const CT_SPREADSHEETML_CALC_CHAIN: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml";

pub const CT_SPREADSHEETML_CHARTSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml";

pub const CT_SPREADSHEETML_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";

pub const CT_SPREADSHEETML_CONNECTIONS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.connections+xml";

pub const CT_SPREADSHEETML_CUSTOM_PROPERTY: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.customProperty";

pub const CT_SPREADSHEETML_DIALOGSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.dialogsheet+xml";

pub const CT_SPREADSHEETML_EXTERNAL_LINK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.externalLink+xml";

pub const CT_SPREADSHEETML_PIVOT_CACHE_DEFINITION: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml";

pub const CT_SPREADSHEETML_PIVOT_CACHE_RECORDS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheRecords+xml";

pub const CT_SPREADSHEETML_PIVOT_TABLE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotTable+xml";

pub const CT_SPREADSHEETML_PRINTER_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings";

pub const CT_SPREADSHEETML_QUERY_TABLE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.queryTable+xml";

pub const CT_SPREADSHEETML_REVISION_HEADERS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.revisionHeaders+xml";

pub const CT_SPREADSHEETML_REVISION_LOG: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.revisionLog+xml";

pub const CT_SPREADSHEETML_SHARED_STRINGS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml";

pub const CT_SPREADSHEETML_SHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

pub const CT_SPREADSHEETML_SHEET_MAIN: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";

pub const CT_SPREADSHEETML_SHEET_METADATA: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml";

pub const CT_SPREADSHEETML_STYLES: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml";

pub const CT_SPREADSHEETML_TABLE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";

pub const CT_SPREADSHEETML_TABLE_SINGLE_CELLS: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.tableSingleCells+xml";

pub const CT_SPREADSHEETML_TEMPLATE_MAIN: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml";

pub const CT_SPREADSHEETML_USER_NAMES: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.userNames+xml";

pub const CT_SPREADSHEETML_VOLATILE_DEPENDENCIES: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.volatileDependencies+xml";

pub const CT_SPREADSHEETML_WORKSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";

pub const CT_THEME: &str = "application/vnd.openxmlformats-officedocument.theme+xml";

pub const CT_THEME_OVERRIDE: &str = "application/vnd.openxmlformats-officedocument.themeOverride+xml";

pub const CT_VML_DRAWING: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";

pub const CT_WORDPROCESSINGML_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";

pub const CT_WORDPROCESSINGML_COMMENTS_EXTENDED: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml";

pub const CT_WORDPROCESSINGML_COMMENTS_EXTENSIBLE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtensible+xml";

pub const CT_WORDPROCESSINGML_COMMENTS_IDS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsIds+xml";

pub const CT_WORDPROCESSINGML_DOCUMENT: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

pub const CT_WORDPROCESSINGML_DOCUMENT_GLOSSARY: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.glossary+xml";

pub const CT_WORDPROCESSINGML_DOCUMENT_MAIN: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

pub const CT_WORDPROCESSINGML_ENDNOTES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml";

pub const CT_WORDPROCESSINGML_FONT_TABLE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml";

pub const CT_WORDPROCESSINGML_FOOTER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";

pub const CT_WORDPROCESSINGML_FOOTNOTES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";

pub const CT_WORDPROCESSINGML_HEADER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";

pub const CT_WORDPROCESSINGML_NUMBERING: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";

pub const CT_WORDPROCESSINGML_PEOPLE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.people+xml";

pub const CT_WORDPROCESSINGML_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";

pub const CT_WORDPROCESSINGML_STYLES: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml";

pub const CT_WORDPROCESSINGML_WEB_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.webSettings+xml";

pub const CT_PACKAGE_CORE_PROPERTIES: &str = "application/vnd.openxmlformats-package.core-properties+xml";

pub const CT_PACKAGE_DIGITAL_SIGNATURE_ORIGIN: &str = "application/vnd.openxmlformats-package.digital-signature-origin";

pub const CT_PACKAGE_DIGITAL_SIGNATURE_XMLSIGNATURE: &str = "application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml";

pub const CT_PACKAGE_RELATIONSHIPS: &str = "application/vnd.openxmlformats-package.relationships+xml";

pub const CT_APPLICATION_X_FONTDATA: &str = "application/x-fontdata";

pub const CT_APPLICATION_XML: &str = "application/xml";

pub const CT_AUDIO_MPEG: &str = "audio/mpeg";

pub const CT_AUDIO_WAV: &str = "audio/wav";

pub const CT_AUDIO_X_WAV: &str = "audio/x-wav";

pub const CT_IMAGE_GIF: &str = "image/gif";

pub const CT_IMAGE_JPEG: &str = "image/jpeg";

pub const CT_IMAGE_JPG: &str = "image/jpg";

pub const CT_IMAGE_PNG: &str = "image/png";

pub const CT_IMAGE_SVG_XML: &str = "image/svg+xml";

pub const CT_IMAGE_TIFF: &str = "image/tiff";

pub const CT_IMAGE_VND_MS_PHOTO: &str = "image/vnd.ms-photo";

pub const CT_IMAGE_X_EMF: &str = "image/x-emf";

pub const CT_IMAGE_X_WMF: &str = "image/x-wmf";

pub const CT_VIDEO_MP4: &str = "video/mp4";

pub const CT_VIDEO_UNKNOWN: &str = "video/unknown";

pub const CT_VIDEO_X_MSVIDEO: &str = "video/x-msvideo";

/// Relationship types used by at least 2 Office-authored files.
pub const REL_HMAC_FILE: &str = "http://schemas.dell.com/ddp/2016/relationships/hmacFile";

pub const REL_METADATA_FILE: &str = "http://schemas.dell.com/ddp/2016/relationships/metadataFile";

pub const REL_XEN_FILE: &str = "http://schemas.dell.com/ddp/2016/relationships/xenFile";

pub const REL_ACTIVE_X_CONTROL_BINARY: &str = "http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary";

pub const REL_KEY_MAP_CUSTOMIZATIONS: &str = "http://schemas.microsoft.com/office/2006/relationships/keyMapCustomizations";

pub const REL_VBA_PROJECT: &str = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";

pub const REL_XL_PATH_MISSING: &str = "http://schemas.microsoft.com/office/2006/relationships/xlExternalLinkPath/xlPathMissing";

pub const REL_XL_MACROSHEET: &str = "http://schemas.microsoft.com/office/2006/relationships/xlMacrosheet";

pub const REL_DIAGRAM_DRAWING: &str = "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing";

pub const REL_HDPHOTO: &str = "http://schemas.microsoft.com/office/2007/relationships/hdphoto";

pub const REL_MEDIA: &str = "http://schemas.microsoft.com/office/2007/relationships/media";

pub const REL_STYLES_WITH_EFFECTS: &str = "http://schemas.microsoft.com/office/2007/relationships/stylesWithEffects";

pub const REL_CHART_COLOR_STYLE: &str = "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle";

pub const REL_CHART_STYLE: &str = "http://schemas.microsoft.com/office/2011/relationships/chartStyle";

pub const REL_COMMENTS_EXTENDED: &str = "http://schemas.microsoft.com/office/2011/relationships/commentsExtended";

pub const REL_PEOPLE: &str = "http://schemas.microsoft.com/office/2011/relationships/people";

pub const REL_WEBEXTENSION: &str = "http://schemas.microsoft.com/office/2011/relationships/webextension";

pub const REL_CHART_EX: &str = "http://schemas.microsoft.com/office/2014/relationships/chartEx";

pub const REL_REVISION_INFO: &str = "http://schemas.microsoft.com/office/2015/10/relationships/revisionInfo";

pub const REL_COMMENTS_IDS: &str = "http://schemas.microsoft.com/office/2016/09/relationships/commentsIds";

pub const REL_CHANGES_INFO: &str = "http://schemas.microsoft.com/office/2016/11/relationships/changesInfo";

pub const REL_MODEL3D: &str = "http://schemas.microsoft.com/office/2017/06/relationships/model3d";

pub const REL_RD_RICH_VALUE: &str = "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValue";

pub const REL_RD_RICH_VALUE_STRUCTURE: &str = "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueStructure";

pub const REL_RD_RICH_VALUE_TYPES: &str = "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueTypes";

pub const REL_PERSON: &str = "http://schemas.microsoft.com/office/2017/10/relationships/person";

pub const REL_COMMENTS_EXTENSIBLE: &str = "http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible";

pub const REL_AUTHORS: &str = "http://schemas.microsoft.com/office/2018/10/relationships/authors";

pub const REL_CLASSIFICATIONLABELS: &str = "http://schemas.microsoft.com/office/2020/02/relationships/classificationlabels";

pub const REL_RICH_VALUE_REL: &str = "http://schemas.microsoft.com/office/2022/10/relationships/richValueRel";

pub const REL_DOCUMENT: &str = "http://schemas.microsoft.com/visio/2010/relationships/document";

pub const REL_MASTER: &str = "http://schemas.microsoft.com/visio/2010/relationships/master";

pub const REL_MASTERS: &str = "http://schemas.microsoft.com/visio/2010/relationships/masters";

pub const REL_PAGE: &str = "http://schemas.microsoft.com/visio/2010/relationships/page";

pub const REL_PAGES: &str = "http://schemas.microsoft.com/visio/2010/relationships/pages";

pub const REL_VALIDATION: &str = "http://schemas.microsoft.com/visio/2010/relationships/validation";

pub const REL_WINDOWS: &str = "http://schemas.microsoft.com/visio/2010/relationships/windows";

pub const REL_ATTACHED_TEMPLATE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/attachedTemplate";

pub const REL_AUDIO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio";

pub const REL_CALC_CHAIN: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/calcChain";

pub const REL_CHART: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";

pub const REL_CHART_USER_SHAPES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartUserShapes";

pub const REL_CHARTSHEET: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet";

pub const REL_COMMENT_AUTHORS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors";

pub const REL_COMMENTS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";

pub const REL_CONNECTIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/connections";

pub const REL_CONTROL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control";

pub const REL_CTRL_PROP: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/ctrlProp";

pub const REL_CUSTOM_PROPERTIES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties";

pub const REL_CUSTOM_PROPERTY: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customProperty";

pub const REL_CUSTOM_XML: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";

pub const REL_CUSTOM_XML_PROPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps";

pub const REL_DIAGRAM_COLORS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramColors";

pub const REL_DIAGRAM_DATA: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData";

pub const REL_DIAGRAM_LAYOUT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramLayout";

pub const REL_DIAGRAM_QUICK_STYLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramQuickStyle";

pub const REL_DIALOGSHEET: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/dialogsheet";

pub const REL_DRAWING: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing";

pub const REL_ENDNOTES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";

pub const REL_EXTENDED_PROPERTIES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties";

pub const REL_EXTERNAL_LINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/externalLink";

pub const REL_EXTERNAL_LINK_PATH: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/externalLinkPath";

pub const REL_FONT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font";

pub const REL_FONT_TABLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable";

pub const REL_FOOTER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer";

pub const REL_FOOTNOTES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";

pub const REL_GLOSSARY_DOCUMENT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/glossaryDocument";

pub const REL_HANDOUT_MASTER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/handoutMaster";

pub const REL_HEADER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";

pub const REL_HYPERLINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";

pub const REL_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

pub const REL_CORE_PROPERTIES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties";

pub const REL_NOTES_MASTER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster";

pub const REL_NOTES_SLIDE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide";

pub const REL_NUMBERING: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";

pub const REL_OFFICE_DOCUMENT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

pub const REL_OLE_OBJECT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";

pub const REL_PACKAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package";

pub const REL_PIVOT_CACHE_DEFINITION: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition";

pub const REL_PIVOT_CACHE_RECORDS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheRecords";

pub const REL_PIVOT_TABLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable";

pub const REL_POWER_PIVOT_DATA: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/powerPivotData";

pub const REL_PRES_PROPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps";

pub const REL_PRINTER_SETTINGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings";

pub const REL_QUERY_TABLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/queryTable";

pub const REL_REVISION_HEADERS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionHeaders";

pub const REL_REVISION_LOG: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionLog";

pub const REL_SETTINGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";

pub const REL_SHARED_STRINGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings";

pub const REL_SHEET_METADATA: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata";

pub const REL_SLIDE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";

pub const REL_SLIDE_LAYOUT: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";

pub const REL_SLIDE_MASTER: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster";

pub const REL_STYLES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

pub const REL_TABLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table";

pub const REL_TABLE_SINGLE_CELLS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableSingleCells";

pub const REL_TABLE_STYLES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles";

pub const REL_TAGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags";

pub const REL_THEME: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";

pub const REL_THEME_OVERRIDE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride";

pub const REL_USERNAMES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/usernames";

pub const REL_VIDEO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video";

pub const REL_VIEW_PROPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps";

pub const REL_VML_DRAWING: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing";

pub const REL_VOLATILE_DEPENDENCIES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/volatileDependencies";

pub const REL_WEB_SETTINGS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/webSettings";

pub const REL_WORKSHEET: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";

pub const REL_XML_MAPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/xmlMaps";

pub const REL_HTTP_SCHEMAS_OPENXMLFORMATS_ORG_OFFICEDOCUMENT2006_RELATIONSHIPS_METADATA_CORE_PROPERTIES: &str = "http://schemas.openxmlformats.org/officedocument/2006/relationships/metadata/core-properties";

pub const REL_ORIGIN: &str = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";

pub const REL_SIGNATURE: &str = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature";

pub const REL_MEATADATA_CORE_PROPERTIES: &str = "http://schemas.openxmlformats.org/package/2006/relationships/meatadata/core-properties";

pub const REL_METADATA_CORE_PROPERTIES: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";

pub const REL_METADATA_EXTENDED_PROPERTIES: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/extended-properties";

pub const REL_THUMBNAIL: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail";

pub const REL_N2006_FONT_TABLE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/fontTable";

pub(crate) static CONTENT_TYPES: &'static [Entry] = &[
    Entry { name: "CTApplicationInkmlXml", value: "application/inkml+xml", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "CTApplicationMsword", value: "application/msword", files: 7, word: 1, power_point: 4, excel: 2, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug62513.pptx", sha256: "cd841112bd5b53f21e8434d080af8b2eeca78a07bc820e9ea0b97a0962c85c79" },
    Entry { name: "CTApplicationOctetStream", value: "application/octet-stream", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx", sha256: "cb8118434f9b91438dd83fc2abaaa1ae0f7cf8a0ed67ebeac91869351e41ff04" },
    Entry { name: "CTMsExcel", value: "application/vnd.ms-excel", files: 6, word: 2, power_point: 3, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "CTMsExcelControlproperties", value: "application/vnd.ms-excel.controlproperties+xml", files: 23, word: 0, power_point: 0, excel: 23, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/62629_target.xlsm", sha256: "45734b66da5ae8c5268129b4ec7272d1850ac649afe1330fcb15b1962877e56c" },
    Entry { name: "CTMsExcelMacrosheet", value: "application/vnd.ms-excel.macrosheet+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/64420.xlsm", sha256: "a60d8b0163e1d2f0699ab55c588e674dd28a1d31dd666e88af7a62b251c5112b" },
    Entry { name: "CTMsExcelPerson", value: "application/vnd.ms-excel.person+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/64759.xlsx", sha256: "43f3c765678160e26fab0e3963782a941fb3d41a6a4a9904a48656aa284d68e8" },
    Entry { name: "CTMsExcelRdrichvalue", value: "application/vnd.ms-excel.rdrichvalue+xml", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "CTMsExcelRdrichvaluestructure", value: "application/vnd.ms-excel.rdrichvaluestructure+xml", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "CTMsExcelRdrichvaluetypes", value: "application/vnd.ms-excel.rdrichvaluetypes+xml", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "CTMsExcelRichvaluerel", value: "application/vnd.ms-excel.richvaluerel+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "CTMsExcelSheetMacroEnabled12", value: "application/vnd.ms-excel.sheet.macroEnabled.12", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/fdo76098.docx", sha256: "72e7239635dee3b7790392ce9490218db3868e7a6519ecb7db1fa72c9e376b48" },
    Entry { name: "CTMsExcelSheetMacroEnabledMain", value: "application/vnd.ms-excel.sheet.macroEnabled.main+xml", files: 45, word: 0, power_point: 0, excel: 45, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "CTMsExcelTemplateMacroEnabledMain", value: "application/vnd.ms-excel.template.macroEnabled.main+xml", files: 4, word: 0, power_point: 0, excel: 4, visio: 0, external: 0, source: "xlsx-repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testEXCEL_macro_enabled_template.xltm", sha256: "70146cac3a4030b4eb0f97b0c1922ac90b493e0895df0c5f7ff7fd4b2577f658" },
    Entry { name: "CTMsOfficeActiveX", value: "application/vnd.ms-office.activeX", files: 23, word: 5, power_point: 13, excel: 5, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/activex_checkbox.pptx", sha256: "9d366c0627b0c0af5c643a7c3b1d02983c9752d28f6d26b86a2a7568e08b0888" },
    Entry { name: "CTApplicationVndMsOfficeActiveXXml", value: "application/vnd.ms-office.activeX+xml", files: 26, word: 5, power_point: 14, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/keyframes.pptx", sha256: "bc9dd90cee7318ef1637c4e6175d44756004e67c7cb68c2e320f62ff2e7ce6a0" },
    Entry { name: "CTMsOfficeChartcolorstyle", value: "application/vnd.ms-office.chartcolorstyle+xml", files: 111, word: 7, power_point: 79, excel: 25, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/chart-picture-bg.pptx", sha256: "97bad7041fa5f23408eea513cd85bf7fed47a8ba218d8791a59be14cb53fdaa5" },
    Entry { name: "CTMsOfficeChartex", value: "application/vnd.ms-office.chartex+xml", files: 6, word: 0, power_point: 6, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/chart2/qa/extras/data/pptx/funnel-pp1.pptx", sha256: "8f971346a21010dfdb22799be79bbb883497cc260129cba41d5c9b06967fc3e3" },
    Entry { name: "CTMsOfficeChartstyle", value: "application/vnd.ms-office.chartstyle+xml", files: 111, word: 7, power_point: 79, excel: 25, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/chart-picture-bg.pptx", sha256: "97bad7041fa5f23408eea513cd85bf7fed47a8ba218d8791a59be14cb53fdaa5" },
    Entry { name: "CTMsOfficeClassificationlabels", value: "application/vnd.ms-office.classificationlabels+xml", files: 16, word: 0, power_point: 14, excel: 2, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/multiplelayoutfooter.pptx", sha256: "68ef133fa15fd995f4b649209c78a3173cc29e8567c18ad210f7a6f181045661" },
    Entry { name: "CTMsOfficeDrawingmlDiagramDrawing", value: "application/vnd.ms-office.drawingml.diagramDrawing+xml", files: 86, word: 8, power_point: 72, excel: 6, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTMsOfficeVbaProject", value: "application/vnd.ms-office.vbaProject", files: 36, word: 0, power_point: 1, excel: 33, visio: 2, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/keyframes.pptx", sha256: "bc9dd90cee7318ef1637c4e6175d44756004e67c7cb68c2e320f62ff2e7ce6a0" },
    Entry { name: "CTMsOfficeWebextension", value: "application/vnd.ms-office.webextension+xml", files: 4, word: 1, power_point: 0, excel: 3, visio: 0, external: 0, source: "docx-lo/ooxmlimport/n820504.docx", sha256: "e8080d155808c49fc445502f163a9d709cd5147ea5196db7a17aff5cf5874e77" },
    Entry { name: "CTMsPowerpointAuthors", value: "application/vnd.ms-powerpoint.authors+xml", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/modern-comments.pptx", sha256: "0450cf856d80ea8826540cceadb2c4b13fef28b7c613fd4db657611fa804c600" },
    Entry { name: "CTMsPowerpointChangesinfo", value: "application/vnd.ms-powerpoint.changesinfo+xml", files: 8, word: 0, power_point: 8, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/ArtisticEffectSample.pptx", sha256: "55c9b01d60efc8245f5d28097e702e1921e06aebfab522b6de574dcb435d66b7" },
    Entry { name: "CTMsPowerpointRevisioninfo", value: "application/vnd.ms-powerpoint.revisioninfo+xml", files: 65, word: 0, power_point: 65, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug65228.pptx", sha256: "96ba120b25d18416746ab3388c7e4cdbf883585b7e3ea74c5904a53dc5b75488" },
    Entry { name: "CTMsVisioDrawingMacroEnabledMain", value: "application/vnd.ms-visio.drawing.macroEnabled.main+xml", files: 3, word: 0, power_point: 0, excel: 0, visio: 3, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/SimpleMacro.vsdm", sha256: "c2ce0edb7d5b53b536af1937068b347817489193de6ae11ae4e51dc8e69447fc" },
    Entry { name: "CTMsVisioDrawingMain", value: "application/vnd.ms-visio.drawing.main+xml", files: 48, word: 0, power_point: 0, excel: 0, visio: 48, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "CTMsVisioMaster", value: "application/vnd.ms-visio.master+xml", files: 40, word: 0, power_point: 0, excel: 0, visio: 40, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "CTMsVisioMasters", value: "application/vnd.ms-visio.masters+xml", files: 40, word: 0, power_point: 0, excel: 0, visio: 40, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "CTMsVisioPage", value: "application/vnd.ms-visio.page+xml", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "CTMsVisioPages", value: "application/vnd.ms-visio.pages+xml", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "CTMsVisioValidation", value: "application/vnd.ms-visio.validation+xml", files: 2, word: 0, power_point: 0, excel: 0, visio: 2, external: 0, source: "vsdx-repos/libvisio/src/test/data/tdf154379-QuickStyleFillMatrix.vsdx", sha256: "4a2c8a08567f9c6e59d4784affea1ecf024d6890dd8c2c9020e0c71d64d37783" },
    Entry { name: "CTMsVisioWindows", value: "application/vnd.ms-visio.windows+xml", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "CTMsWordKeyMapCustomizations", value: "application/vnd.ms-word.keyMapCustomizations+xml", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/bnc837302.docx", sha256: "2b6017c3a1fae75825f14e810fa14b4234e0b6d3d7eff800c38d78454075d612" },
    Entry { name: "CTMsWordStylesWithEffects", value: "application/vnd.ms-word.stylesWithEffects+xml", files: 514, word: 514, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/2-id.docx", sha256: "1fe1bf55237a9164e1a689f3a5ee42ac8451c1426c212d823d6ee2fca9ccba96" },
    Entry { name: "CTCustomProperties", value: "application/vnd.openxmlformats-officedocument.custom-properties+xml", files: 470, word: 138, power_point: 179, excel: 100, visio: 53, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx", sha256: "61afceb0365523ceba6fc00a525157148c2ddbdb3b5d843992ac3c107e9921bf" },
    Entry { name: "CTCustomXmlProperties", value: "application/vnd.openxmlformats-officedocument.customXmlProperties+xml", files: 383, word: 319, power_point: 36, excel: 28, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx", sha256: "61afceb0365523ceba6fc00a525157148c2ddbdb3b5d843992ac3c107e9921bf" },
    Entry { name: "CTDrawing", value: "application/vnd.openxmlformats-officedocument.drawing+xml", files: 210, word: 0, power_point: 0, excel: 210, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "CTDrawingmlChart", value: "application/vnd.openxmlformats-officedocument.drawingml.chart+xml", files: 228, word: 14, power_point: 140, excel: 74, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTDrawingmlChartshapes", value: "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml", files: 7, word: 0, power_point: 6, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "CTDrawingmlDiagramColors", value: "application/vnd.openxmlformats-officedocument.drawingml.diagramColors+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTDrawingmlDiagramData", value: "application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTDrawingmlDiagramLayout", value: "application/vnd.openxmlformats-officedocument.drawingml.diagramLayout+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTDrawingmlDiagramStyle", value: "application/vnd.openxmlformats-officedocument.drawingml.diagramStyle+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTExtendedProperties", value: "application/vnd.openxmlformats-officedocument.extended-properties+xml", files: 3609, word: 1218, power_point: 1162, excel: 1176, visio: 53, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTModelData", value: "application/vnd.openxmlformats-officedocument.model+data", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/Other/Cubes/CubeFromRange-Input.xlsx", sha256: "042ab4453b5a5829130853adf74106210cd7646071ff370a3a0fafae96579de3" },
    Entry { name: "CTOleObject", value: "application/vnd.openxmlformats-officedocument.oleObject", files: 56, word: 14, power_point: 35, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/alterman_security.pptx", sha256: "71000335a83a16ded97f6d43c1e49ccfee71becf3338cb9b87296466be9ebbd4" },
    Entry { name: "CTPresentationmlCommentAuthors", value: "application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml", files: 48, word: 0, power_point: 48, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "CTPresentationmlComments", value: "application/vnd.openxmlformats-officedocument.presentationml.comments+xml", files: 5, word: 0, power_point: 5, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testComment.pptx", sha256: "2bffe1e73e6b9e57cf07307f3e959f730c057ae3b9e498f1a6b362df83ca4676" },
    Entry { name: "CTPresentationmlHandoutMaster", value: "application/vnd.openxmlformats-officedocument.presentationml.handoutMaster+xml", files: 124, word: 0, power_point: 124, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/openxml4j/at.pzp.www_uploads_media_PP_Scheinecker-jdk6error.pptx", sha256: "97700fb0a34fa3e3864bfc2356519d60e04a3b3065a2b7561fc52455534887f0" },
    Entry { name: "CTPresentationmlNotesMaster", value: "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml", files: 352, word: 0, power_point: 352, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "CTPresentationmlNotesSlide", value: "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml", files: 267, word: 0, power_point: 267, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "CTPresentationmlPresProps", value: "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPresentationmlPresentation", value: "application/vnd.openxmlformats-officedocument.presentationml.presentation", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/ExcelWithAttachments.xlsm", sha256: "34779a3208c1625d22058ae1f9dbe5afbde9c815785b77b1d883b4ef03ff42ee" },
    Entry { name: "CTPresentationmlPresentationMain", value: "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml", files: 1116, word: 0, power_point: 1116, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPresentationmlPrinterSettings", value: "application/vnd.openxmlformats-officedocument.presentationml.printerSettings", files: 77, word: 0, power_point: 77, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/2411-Performance_Up.pptx", sha256: "a387861a0066ad11ba85aba9572830c1ec1ab9a24380728ead34d2b5b26662c0" },
    Entry { name: "CTPresentationmlSlide", value: "application/vnd.openxmlformats-officedocument.presentationml.slide", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/fdo79968.docx", sha256: "75c7c17aa38b4d4f9bab96cab2f5550ebe4b6c6a6fab38dafa41bbb6465e7560" },
    Entry { name: "CTApplicationVndOpenxmlformatsOfficedocumentPresentationmlSlideXml", value: "application/vnd.openxmlformats-officedocument.presentationml.slide+xml", files: 1147, word: 0, power_point: 1147, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPresentationmlSlideLayout", value: "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPresentationmlSlideMaster", value: "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPresentationmlTableStyles", value: "application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPresentationmlTags", value: "application/vnd.openxmlformats-officedocument.presentationml.tags+xml", files: 30, word: 0, power_point: 30, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "CTPresentationmlTemplateMain", value: "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml", files: 44, word: 0, power_point: 44, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug59273.potx", sha256: "a69207b33c69e171dd35fab165e498802a46759bca24f5eb614deb3503aa5ee6" },
    Entry { name: "CTPresentationmlViewProps", value: "application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTSpreadsheetmlCalcChain", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml", files: 311, word: 0, power_point: 0, excel: 311, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "CTSpreadsheetmlChartsheet", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml", files: 23, word: 0, power_point: 0, excel: 23, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/47813.xlsx", sha256: "24ee6b9018780f1159126e1c7ed7e987fbe719b91c0da9a7a23286aea1d391cd" },
    Entry { name: "CTSpreadsheetmlComments", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml", files: 53, word: 0, power_point: 0, excel: 53, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/45544.xlsx", sha256: "a6ed1a727f7b741128565512d4b55d9cb74b52efec391109d783ece5dcbe81d8" },
    Entry { name: "CTSpreadsheetmlConnections", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.connections+xml", files: 36, word: 0, power_point: 0, excel: 36, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55923.xlsx", sha256: "0ed4cebe5c65232841640364468187f6b60daa9459a05c93ffa734e322910508" },
    Entry { name: "CTSpreadsheetmlCustomProperty", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.customProperty", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/60512.xlsm", sha256: "bc94f5699255e8c093908e56f909827861b5baeed0b9c13bfc792530e2065268" },
    Entry { name: "CTSpreadsheetmlDialogsheet", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.dialogsheet+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/TryToLoad/DialogSheet.xlsx", sha256: "d17c80f003b171a7575fe300c65f3dd0701abec548dfd1b2606694394144ff78" },
    Entry { name: "CTSpreadsheetmlExternalLink", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.externalLink+xml", files: 32, word: 0, power_point: 0, excel: 32, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/46535.xlsx", sha256: "3aefff05aa9eab15b18ecfac53d0dd733eae82f7655139422db562a19e412324" },
    Entry { name: "CTSpreadsheetmlPivotCacheDefinition", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml", files: 139, word: 0, power_point: 0, excel: 139, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx", sha256: "658dd3273ddb40f1984c38bd587973546b7adffaab1135c0c8bb47035bba0e52" },
    Entry { name: "CTSpreadsheetmlPivotCacheRecords", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheRecords+xml", files: 129, word: 0, power_point: 0, excel: 129, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx", sha256: "658dd3273ddb40f1984c38bd587973546b7adffaab1135c0c8bb47035bba0e52" },
    Entry { name: "CTSpreadsheetmlPivotTable", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotTable+xml", files: 135, word: 0, power_point: 0, excel: 135, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx", sha256: "658dd3273ddb40f1984c38bd587973546b7adffaab1135c0c8bb47035bba0e52" },
    Entry { name: "CTSpreadsheetmlPrinterSettings", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings", files: 380, word: 0, power_point: 0, excel: 380, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/1_NoIden.xlsx", sha256: "87c8aa12cc031a54be9e2a3b1d6aec37b095eaafbb874218ad829528f13d286e" },
    Entry { name: "CTSpreadsheetmlQueryTable", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.queryTable+xml", files: 9, word: 0, power_point: 0, excel: 9, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/StructuredRefs-lots-with-lookups.xlsx", sha256: "09af82b9abae2ffcff04777b69cbb23dfd15df788426153bcfa1e9359c3552be" },
    Entry { name: "CTSpreadsheetmlRevisionHeaders", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.revisionHeaders+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx", sha256: "257afc6f7b67869647569d8fda3285351e1a496741a3409a5ab28983ddfbc737" },
    Entry { name: "CTSpreadsheetmlRevisionLog", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.revisionLog+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx", sha256: "257afc6f7b67869647569d8fda3285351e1a496741a3409a5ab28983ddfbc737" },
    Entry { name: "CTSpreadsheetmlSharedStrings", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml", files: 873, word: 0, power_point: 0, excel: 873, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "CTSpreadsheetmlSheet", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", files: 147, word: 16, power_point: 130, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTSpreadsheetmlSheetMain", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml", files: 1082, word: 0, power_point: 0, excel: 1082, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/123233_charts.xlsx", sha256: "47e9e8dea87494d17dbacce9aa3a9ec31cb2b26b288de05ca95c0a4622ca7f80" },
    Entry { name: "CTSpreadsheetmlSheetMetadata", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml", files: 11, word: 0, power_point: 0, excel: 11, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "CTSpreadsheetmlStyles", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml", files: 1173, word: 0, power_point: 0, excel: 1173, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "CTSpreadsheetmlTable", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml", files: 132, word: 0, power_point: 0, excel: 132, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/50867_with_table.xlsx", sha256: "142c5e3e48bde3adb5378f7c143b7374f24177d949b6117e4cbfd7ab1e7bae1a" },
    Entry { name: "CTSpreadsheetmlTableSingleCells", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.tableSingleCells+xml", files: 15, word: 0, power_point: 0, excel: 15, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55850.xlsx", sha256: "fc8393fc5f9d4d8b436aa65abb6b79ed744ab5c71ff0bcf42b2aade78a5a8a5f" },
    Entry { name: "CTSpreadsheetmlTemplateMain", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml", files: 45, word: 0, power_point: 0, excel: 45, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/test.xltx", sha256: "9e1322b8e16429aaef818ced79d3a5b031dd593b13142708c186d82b92ec5178" },
    Entry { name: "CTSpreadsheetmlUserNames", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.userNames+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx", sha256: "257afc6f7b67869647569d8fda3285351e1a496741a3409a5ab28983ddfbc737" },
    Entry { name: "CTSpreadsheetmlVolatileDependencies", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.volatileDependencies+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/Other/Cubes/CubeFromRange-Input.xlsx", sha256: "042ab4453b5a5829130853adf74106210cd7646071ff370a3a0fafae96579de3" },
    Entry { name: "CTSpreadsheetmlWorksheet", value: "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml", files: 1175, word: 0, power_point: 0, excel: 1175, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "CTTheme", value: "application/vnd.openxmlformats-officedocument.theme+xml", files: 3564, word: 1213, power_point: 1162, excel: 1160, visio: 29, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTThemeOverride", value: "application/vnd.openxmlformats-officedocument.themeOverride+xml", files: 16, word: 0, power_point: 14, excel: 2, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTVmlDrawing", value: "application/vnd.openxmlformats-officedocument.vmlDrawing", files: 143, word: 0, power_point: 49, excel: 94, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "CTWordprocessingmlComments", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml", files: 21, word: 21, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlCommentsExtended", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml", files: 10, word: 10, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CommentDone.docx", sha256: "f0c35b661ee60f281a23d23b4ab99c97dd8820cd9d2bfa8efb1f37e02a910a79" },
    Entry { name: "CTWordprocessingmlCommentsExtensible", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtensible+xml", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CommentDone.docx", sha256: "f0c35b661ee60f281a23d23b4ab99c97dd8820cd9d2bfa8efb1f37e02a910a79" },
    Entry { name: "CTWordprocessingmlCommentsIds", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsIds+xml", files: 10, word: 10, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CommentDone.docx", sha256: "f0c35b661ee60f281a23d23b4ab99c97dd8820cd9d2bfa8efb1f37e02a910a79" },
    Entry { name: "CTWordprocessingmlDocument", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.document", files: 10, word: 3, power_point: 6, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug62513.pptx", sha256: "cd841112bd5b53f21e8434d080af8b2eeca78a07bc820e9ea0b97a0962c85c79" },
    Entry { name: "CTWordprocessingmlDocumentGlossary", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.document.glossary+xml", files: 56, word: 56, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/Cool15788_symbolContentControl.docx", sha256: "1c300e5a723257e2149e5c6245bc5cd7c85a6cfc931be7f779dcaf1287321b1d" },
    Entry { name: "CTWordprocessingmlDocumentMain", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml", files: 1217, word: 1217, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlEndnotes", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml", files: 456, word: 456, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlFontTable", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml", files: 1213, word: 1213, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlFooter", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml", files: 274, word: 274, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlFootnotes", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml", files: 456, word: 456, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlHeader", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml", files: 261, word: 261, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlNumbering", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml", files: 353, word: 353, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlPeople", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.people+xml", files: 32, word: 32, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CT-with-frame.docx", sha256: "810cd0dffb0895d66e99c3ceb10a577612e279b62894405cd146d604b288c7d7" },
    Entry { name: "CTWordprocessingmlSettings", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml", files: 1212, word: 1212, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlStyles", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml", files: 1215, word: 1215, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTWordprocessingmlWebSettings", value: "application/vnd.openxmlformats-officedocument.wordprocessingml.webSettings+xml", files: 1189, word: 1189, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "CTPackageCoreProperties", value: "application/vnd.openxmlformats-package.core-properties+xml", files: 3607, word: 1218, power_point: 1161, excel: 1175, visio: 53, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTPackageDigitalSignatureOrigin", value: "application/vnd.openxmlformats-package.digital-signature-origin", files: 5, word: 0, power_point: 4, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/xmldsign/PPT2016withComment.pptx", sha256: "eb9c7e7ab89fb0fd4d7e18c5910228398ebcc0700a3f4b4f5175beac8f4f455d" },
    Entry { name: "CTPackageDigitalSignatureXmlsignature", value: "application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml", files: 5, word: 0, power_point: 4, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/xmldsign/PPT2016withComment.pptx", sha256: "eb9c7e7ab89fb0fd4d7e18c5910228398ebcc0700a3f4b4f5175beac8f4f455d" },
    Entry { name: "CTPackageRelationships", value: "application/vnd.openxmlformats-package.relationships+xml", files: 3609, word: 1218, power_point: 1162, excel: 1176, visio: 53, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTApplicationXFontdata", value: "application/x-fontdata", files: 9, word: 0, power_point: 9, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/placeholder-layout-color.pptx", sha256: "b683af99cf4e71db112fe87db15840846c53dbc7a6839cbf84804980d21af9ce" },
    Entry { name: "CTApplicationXml", value: "application/xml", files: 414, word: 327, power_point: 37, excel: 50, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx", sha256: "61afceb0365523ceba6fc00a525157148c2ddbdb3b5d843992ac3c107e9921bf" },
    Entry { name: "CTAudioMpeg", value: "audio/mpeg", files: 4, word: 0, power_point: 4, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedAudio.pptx", sha256: "c5ae4274e2bf5504a56aef9c8d7c5d2381ece69c9bf68f7749ad5eae3e675edb" },
    Entry { name: "CTAudioWav", value: "audio/wav", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, external: 0, source: "pptx-repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/assets/TestDataStorage/v2FxTestFiles/presentation/SoundTest.pptx", sha256: "ed683a69046922d46695db8d1fb81d36caedfad9c92db2b21f390b75b03ad61f" },
    Entry { name: "CTAudioXWav", value: "audio/x-wav", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf114848.pptx", sha256: "bd5d9a229c2335e1d4fcdb51d71a31831bfdc756087da4a26c84632f54a921c9" },
    Entry { name: "CTImageGif", value: "image/gif", files: 32, word: 16, power_point: 16, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "CTImageJpeg", value: "image/jpeg", files: 1142, word: 64, power_point: 1014, excel: 64, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "CTImageJpg", value: "image/jpg", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/python-pptx/features/steps/test_files/test-image-jpg-mime.pptx", sha256: "2e1c940af0aaff1c456bb53ffa8047425a5054f779a5757648a3cce4935de6ea" },
    Entry { name: "CTImagePng", value: "image/png", files: 392, word: 109, power_point: 248, excel: 35, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "CTImageSvgXml", value: "image/svg+xml", files: 17, word: 2, power_point: 14, excel: 1, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf169496_hidden_graphic.pptx", sha256: "f717ca4657257b538466c772eca2a4d4886cb5b919c2ad5f044377fcee124fc8" },
    Entry { name: "CTImageTiff", value: "image/tiff", files: 6, word: 4, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/ArtisticEffectSample.pptx", sha256: "55c9b01d60efc8245f5d28097e702e1921e06aebfab522b6de574dcb435d66b7" },
    Entry { name: "CTImageVndMsPhoto", value: "image/vnd.ms-photo", files: 8, word: 4, power_point: 3, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug65523.pptx", sha256: "a37c15125aa21ac5226bac07f4459a200cf8070040c06093c1dc1db19e28c12c" },
    Entry { name: "CTImageXEmf", value: "image/x-emf", files: 174, word: 64, power_point: 41, excel: 20, visio: 49, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/KEY02.pptx", sha256: "426b532f79586c354750ba41f7ce6b0a3e153263b2a6db15c885a0c20e0fa6c4" },
    Entry { name: "CTImageXWmf", value: "image/x-wmf", files: 99, word: 19, power_point: 34, excel: 46, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/openxml4j/at.pzp.www_uploads_media_PP_Scheinecker-jdk6error.pptx", sha256: "97700fb0a34fa3e3864bfc2356519d60e04a3b3065a2b7561fc52455534887f0" },
    Entry { name: "CTVideoMp4", value: "video/mp4", files: 9, word: 0, power_point: 9, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedVideo.pptx", sha256: "7940e3b1a339db11f00b65399a2fe77e0e85a5da3a30ac8d6c8a0a77527b2ab2" },
    Entry { name: "CTVideoUnknown", value: "video/unknown", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/open-xml-powertools/TestFiles/PP006-Videos.pptx", sha256: "208b4b19f17cd665b905b38e197d54d6337224a95d01e6c506b335c33f34aa42" },
    Entry { name: "CTVideoXMsvideo", value: "video/x-msvideo", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf106867.pptx", sha256: "d46a098caa019a2219ac91592c6e1e444cc9cafb207895208390092ef70c28ed" },
];

pub(crate) static REL_TYPES: &'static [Entry] = &[
    Entry { name: "RelHmacFile", value: "http://schemas.dell.com/ddp/2016/relationships/hmacFile", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx", sha256: "cb8118434f9b91438dd83fc2abaaa1ae0f7cf8a0ed67ebeac91869351e41ff04" },
    Entry { name: "RelMetadataFile", value: "http://schemas.dell.com/ddp/2016/relationships/metadataFile", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx", sha256: "cb8118434f9b91438dd83fc2abaaa1ae0f7cf8a0ed67ebeac91869351e41ff04" },
    Entry { name: "RelXenFile", value: "http://schemas.dell.com/ddp/2016/relationships/xenFile", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx", sha256: "cb8118434f9b91438dd83fc2abaaa1ae0f7cf8a0ed67ebeac91869351e41ff04" },
    Entry { name: "RelActiveXControlBinary", value: "http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary", files: 23, word: 5, power_point: 13, excel: 5, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/activex_checkbox.pptx", sha256: "9d366c0627b0c0af5c643a7c3b1d02983c9752d28f6d26b86a2a7568e08b0888" },
    Entry { name: "RelKeyMapCustomizations", value: "http://schemas.microsoft.com/office/2006/relationships/keyMapCustomizations", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/bnc837302.docx", sha256: "2b6017c3a1fae75825f14e810fa14b4234e0b6d3d7eff800c38d78454075d612" },
    Entry { name: "RelVbaProject", value: "http://schemas.microsoft.com/office/2006/relationships/vbaProject", files: 37, word: 0, power_point: 1, excel: 34, visio: 2, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/keyframes.pptx", sha256: "bc9dd90cee7318ef1637c4e6175d44756004e67c7cb68c2e320f62ff2e7ce6a0" },
    Entry { name: "RelXlPathMissing", value: "http://schemas.microsoft.com/office/2006/relationships/xlExternalLinkPath/xlPathMissing", files: 5, word: 0, power_point: 0, excel: 5, visio: 0, external: 5, source: "xlsx-repos/calamine/tests/errors.xlsx", sha256: "8d2b17a3170a47647f18798dc3dbe7504aaeb256f9b73485c69d103b0e0021f8" },
    Entry { name: "RelXlMacrosheet", value: "http://schemas.microsoft.com/office/2006/relationships/xlMacrosheet", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/64420.xlsm", sha256: "a60d8b0163e1d2f0699ab55c588e674dd28a1d31dd666e88af7a62b251c5112b" },
    Entry { name: "RelDiagramDrawing", value: "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing", files: 87, word: 8, power_point: 73, excel: 6, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelHdphoto", value: "http://schemas.microsoft.com/office/2007/relationships/hdphoto", files: 8, word: 4, power_point: 3, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug65523.pptx", sha256: "a37c15125aa21ac5226bac07f4459a200cf8070040c06093c1dc1db19e28c12c" },
    Entry { name: "RelMedia", value: "http://schemas.microsoft.com/office/2007/relationships/media", files: 17, word: 0, power_point: 17, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedAudio.pptx", sha256: "c5ae4274e2bf5504a56aef9c8d7c5d2381ece69c9bf68f7749ad5eae3e675edb" },
    Entry { name: "RelStylesWithEffects", value: "http://schemas.microsoft.com/office/2007/relationships/stylesWithEffects", files: 515, word: 515, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/2-id.docx", sha256: "1fe1bf55237a9164e1a689f3a5ee42ac8451c1426c212d823d6ee2fca9ccba96" },
    Entry { name: "RelChartColorStyle", value: "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle", files: 111, word: 7, power_point: 79, excel: 25, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/chart-picture-bg.pptx", sha256: "97bad7041fa5f23408eea513cd85bf7fed47a8ba218d8791a59be14cb53fdaa5" },
    Entry { name: "RelChartStyle", value: "http://schemas.microsoft.com/office/2011/relationships/chartStyle", files: 111, word: 7, power_point: 79, excel: 25, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/chart-picture-bg.pptx", sha256: "97bad7041fa5f23408eea513cd85bf7fed47a8ba218d8791a59be14cb53fdaa5" },
    Entry { name: "RelCommentsExtended", value: "http://schemas.microsoft.com/office/2011/relationships/commentsExtended", files: 10, word: 10, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CommentDone.docx", sha256: "f0c35b661ee60f281a23d23b4ab99c97dd8820cd9d2bfa8efb1f37e02a910a79" },
    Entry { name: "RelPeople", value: "http://schemas.microsoft.com/office/2011/relationships/people", files: 32, word: 32, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CT-with-frame.docx", sha256: "810cd0dffb0895d66e99c3ceb10a577612e279b62894405cd146d604b288c7d7" },
    Entry { name: "RelWebextension", value: "http://schemas.microsoft.com/office/2011/relationships/webextension", files: 4, word: 1, power_point: 0, excel: 3, visio: 0, external: 0, source: "docx-lo/ooxmlimport/n820504.docx", sha256: "e8080d155808c49fc445502f163a9d709cd5147ea5196db7a17aff5cf5874e77" },
    Entry { name: "RelChartEx", value: "http://schemas.microsoft.com/office/2014/relationships/chartEx", files: 6, word: 0, power_point: 6, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/chart2/qa/extras/data/pptx/funnel-pp1.pptx", sha256: "8f971346a21010dfdb22799be79bbb883497cc260129cba41d5c9b06967fc3e3" },
    Entry { name: "RelRevisionInfo", value: "http://schemas.microsoft.com/office/2015/10/relationships/revisionInfo", files: 65, word: 0, power_point: 65, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug65228.pptx", sha256: "96ba120b25d18416746ab3388c7e4cdbf883585b7e3ea74c5904a53dc5b75488" },
    Entry { name: "RelCommentsIds", value: "http://schemas.microsoft.com/office/2016/09/relationships/commentsIds", files: 10, word: 10, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CommentDone.docx", sha256: "f0c35b661ee60f281a23d23b4ab99c97dd8820cd9d2bfa8efb1f37e02a910a79" },
    Entry { name: "RelChangesInfo", value: "http://schemas.microsoft.com/office/2016/11/relationships/changesInfo", files: 8, word: 0, power_point: 8, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/ArtisticEffectSample.pptx", sha256: "55c9b01d60efc8245f5d28097e702e1921e06aebfab522b6de574dcb435d66b7" },
    Entry { name: "RelModel3d", value: "http://schemas.microsoft.com/office/2017/06/relationships/model3d", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/assets/TestFiles/3dtestdash.pptx", sha256: "d02922ba45387aab0742a9fb3e3eee2523fe9cbd0fffc2043ad78fb4727a5d67" },
    Entry { name: "RelRdRichValue", value: "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValue", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "RelRdRichValueStructure", value: "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueStructure", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "RelRdRichValueTypes", value: "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueTypes", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "RelPerson", value: "http://schemas.microsoft.com/office/2017/10/relationships/person", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/64759.xlsx", sha256: "43f3c765678160e26fab0e3963782a941fb3d41a6a4a9904a48656aa284d68e8" },
    Entry { name: "RelCommentsExtensible", value: "http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/CommentDone.docx", sha256: "f0c35b661ee60f281a23d23b4ab99c97dd8820cd9d2bfa8efb1f37e02a910a79" },
    Entry { name: "RelAuthors", value: "http://schemas.microsoft.com/office/2018/10/relationships/authors", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/modern-comments.pptx", sha256: "0450cf856d80ea8826540cceadb2c4b13fef28b7c613fd4db657611fa804c600" },
    Entry { name: "RelClassificationlabels", value: "http://schemas.microsoft.com/office/2020/02/relationships/classificationlabels", files: 16, word: 0, power_point: 14, excel: 2, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/multiplelayoutfooter.pptx", sha256: "68ef133fa15fd995f4b649209c78a3173cc29e8567c18ad210f7a6f181045661" },
    Entry { name: "RelRichValueRel", value: "http://schemas.microsoft.com/office/2022/10/relationships/richValueRel", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "RelDocument", value: "http://schemas.microsoft.com/visio/2010/relationships/document", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "RelMaster", value: "http://schemas.microsoft.com/visio/2010/relationships/master", files: 40, word: 0, power_point: 0, excel: 0, visio: 40, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "RelMasters", value: "http://schemas.microsoft.com/visio/2010/relationships/masters", files: 40, word: 0, power_point: 0, excel: 0, visio: 40, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "RelPage", value: "http://schemas.microsoft.com/visio/2010/relationships/page", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "RelPages", value: "http://schemas.microsoft.com/visio/2010/relationships/pages", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "RelValidation", value: "http://schemas.microsoft.com/visio/2010/relationships/validation", files: 2, word: 0, power_point: 0, excel: 0, visio: 2, external: 0, source: "vsdx-repos/libvisio/src/test/data/tdf154379-QuickStyleFillMatrix.vsdx", sha256: "4a2c8a08567f9c6e59d4784affea1ecf024d6890dd8c2c9020e0c71d64d37783" },
    Entry { name: "RelWindows", value: "http://schemas.microsoft.com/visio/2010/relationships/windows", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, external: 0, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx", sha256: "15494702ecb5554c1dfaee2c09ac35e2ea656e2eed7ba4ba0cf1039e6125fbe1" },
    Entry { name: "RelAttachedTemplate", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/attachedTemplate", files: 44, word: 44, power_point: 0, excel: 0, visio: 0, external: 44, source: "docx-lo/ooxmlexport/1_page.docx", sha256: "454e14c2c6eb7cd54e0caef81cbfc99c3722edc43d2458cf623744639c201540" },
    Entry { name: "RelAudio", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio", files: 15, word: 0, power_point: 15, excel: 0, visio: 0, external: 4, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedAudio.pptx", sha256: "c5ae4274e2bf5504a56aef9c8d7c5d2381ece69c9bf68f7749ad5eae3e675edb" },
    Entry { name: "RelCalcChain", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/calcChain", files: 311, word: 0, power_point: 0, excel: 311, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "RelChart", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart", files: 227, word: 14, power_point: 139, excel: 74, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelChartUserShapes", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartUserShapes", files: 7, word: 0, power_point: 6, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "RelChartsheet", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet", files: 23, word: 0, power_point: 0, excel: 23, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/47813.xlsx", sha256: "24ee6b9018780f1159126e1c7ed7e987fbe719b91c0da9a7a23286aea1d391cd" },
    Entry { name: "RelCommentAuthors", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors", files: 48, word: 0, power_point: 48, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "RelComments", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments", files: 79, word: 21, power_point: 5, excel: 53, visio: 0, external: 0, source: "pptx-repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testComment.pptx", sha256: "2bffe1e73e6b9e57cf07307f3e959f730c057ae3b9e498f1a6b362df83ca4676" },
    Entry { name: "RelConnections", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/connections", files: 36, word: 0, power_point: 0, excel: 36, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55923.xlsx", sha256: "0ed4cebe5c65232841640364468187f6b60daa9459a05c93ffa734e322910508" },
    Entry { name: "RelControl", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control", files: 26, word: 5, power_point: 14, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/keyframes.pptx", sha256: "bc9dd90cee7318ef1637c4e6175d44756004e67c7cb68c2e320f62ff2e7ce6a0" },
    Entry { name: "RelCtrlProp", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/ctrlProp", files: 23, word: 0, power_point: 0, excel: 23, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/62629_target.xlsm", sha256: "45734b66da5ae8c5268129b4ec7272d1850ac649afe1330fcb15b1962877e56c" },
    Entry { name: "RelCustomProperties", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties", files: 468, word: 138, power_point: 179, excel: 98, visio: 53, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx", sha256: "61afceb0365523ceba6fc00a525157148c2ddbdb3b5d843992ac3c107e9921bf" },
    Entry { name: "RelCustomProperty", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customProperty", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/60512.xlsm", sha256: "bc94f5699255e8c093908e56f909827861b5baeed0b9c13bfc792530e2065268" },
    Entry { name: "RelCustomXml", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml", files: 385, word: 318, power_point: 39, excel: 28, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "RelCustomXmlProps", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps", files: 383, word: 319, power_point: 36, excel: 28, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx", sha256: "61afceb0365523ceba6fc00a525157148c2ddbdb3b5d843992ac3c107e9921bf" },
    Entry { name: "RelDiagramColors", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramColors", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelDiagramData", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelDiagramLayout", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramLayout", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelDiagramQuickStyle", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramQuickStyle", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelDialogsheet", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/dialogsheet", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/TryToLoad/DialogSheet.xlsx", sha256: "d17c80f003b171a7575fe300c65f3dd0701abec548dfd1b2606694394144ff78" },
    Entry { name: "RelDrawing", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing", files: 210, word: 0, power_point: 0, excel: 210, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "RelEndnotes", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes", files: 457, word: 457, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelExtendedProperties", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties", files: 3505, word: 1218, power_point: 1061, excel: 1173, visio: 53, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelExternalLink", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/externalLink", files: 33, word: 0, power_point: 0, excel: 33, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/46535.xlsx", sha256: "3aefff05aa9eab15b18ecfac53d0dd733eae82f7655139422db562a19e412324" },
    Entry { name: "RelExternalLinkPath", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/externalLinkPath", files: 34, word: 0, power_point: 0, excel: 34, visio: 0, external: 34, source: "xlsx-repos/apache-poi/test-data/spreadsheet/46535.xlsx", sha256: "3aefff05aa9eab15b18ecfac53d0dd733eae82f7655139422db562a19e412324" },
    Entry { name: "RelFont", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font", files: 9, word: 0, power_point: 9, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/placeholder-layout-color.pptx", sha256: "b683af99cf4e71db112fe87db15840846c53dbc7a6839cbf84804980d21af9ce" },
    Entry { name: "RelFontTable", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable", files: 1215, word: 1215, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelFooter", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer", files: 281, word: 281, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelFootnotes", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes", files: 457, word: 457, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelGlossaryDocument", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/glossaryDocument", files: 58, word: 58, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/Cool15788_symbolContentControl.docx", sha256: "1c300e5a723257e2149e5c6245bc5cd7c85a6cfc931be7f779dcaf1287321b1d" },
    Entry { name: "RelHandoutMaster", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/handoutMaster", files: 124, word: 0, power_point: 124, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/openxml4j/at.pzp.www_uploads_media_PP_Scheinecker-jdk6error.pptx", sha256: "97700fb0a34fa3e3864bfc2356519d60e04a3b3065a2b7561fc52455534887f0" },
    Entry { name: "RelHeader", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header", files: 262, word: 262, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelHyperlink", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink", files: 129, word: 55, power_point: 35, excel: 39, visio: 0, external: 123, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "RelImage", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", files: 733, word: 231, power_point: 407, excel: 94, visio: 1, external: 8, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "RelCoreProperties", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, external: 0, source: "pptx-repos/libreoffice-core/oox/qa/unit/data/tdf165180_standardConnectorsISO29500.potx", sha256: "f73f1ee8995200169b0173af3d90a31359a44a38cac1c906d4ffcacc766be688" },
    Entry { name: "RelNotesMaster", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster", files: 352, word: 0, power_point: 352, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "RelNotesSlide", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide", files: 267, word: 0, power_point: 267, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx", sha256: "1b794eee93373a81593465aeb7cd83b78d5a58185434aef44373278c794ece86" },
    Entry { name: "RelNumbering", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering", files: 354, word: 354, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelOfficeDocument", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", files: 3555, word: 1218, power_point: 1162, excel: 1175, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelOleObject", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject", files: 86, word: 20, power_point: 58, excel: 8, visio: 0, external: 28, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelPackage", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", files: 162, word: 27, power_point: 132, excel: 3, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelPivotCacheDefinition", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition", files: 139, word: 0, power_point: 0, excel: 139, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx", sha256: "658dd3273ddb40f1984c38bd587973546b7adffaab1135c0c8bb47035bba0e52" },
    Entry { name: "RelPivotCacheRecords", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheRecords", files: 129, word: 0, power_point: 0, excel: 129, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx", sha256: "658dd3273ddb40f1984c38bd587973546b7adffaab1135c0c8bb47035bba0e52" },
    Entry { name: "RelPivotTable", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable", files: 135, word: 0, power_point: 0, excel: 135, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx", sha256: "658dd3273ddb40f1984c38bd587973546b7adffaab1135c0c8bb47035bba0e52" },
    Entry { name: "RelPowerPivotData", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/powerPivotData", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, external: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/Other/Cubes/CubeFromRange-Input.xlsx", sha256: "042ab4453b5a5829130853adf74106210cd7646071ff370a3a0fafae96579de3" },
    Entry { name: "RelPresProps", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelPrinterSettings", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings", files: 457, word: 0, power_point: 77, excel: 380, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/2411-Performance_Up.pptx", sha256: "a387861a0066ad11ba85aba9572830c1ec1ab9a24380728ead34d2b5b26662c0" },
    Entry { name: "RelQueryTable", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/queryTable", files: 9, word: 0, power_point: 0, excel: 9, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/StructuredRefs-lots-with-lookups.xlsx", sha256: "09af82b9abae2ffcff04777b69cbb23dfd15df788426153bcfa1e9359c3552be" },
    Entry { name: "RelRevisionHeaders", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionHeaders", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx", sha256: "257afc6f7b67869647569d8fda3285351e1a496741a3409a5ab28983ddfbc737" },
    Entry { name: "RelRevisionLog", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionLog", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx", sha256: "257afc6f7b67869647569d8fda3285351e1a496741a3409a5ab28983ddfbc737" },
    Entry { name: "RelSettings", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings", files: 1213, word: 1213, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelSharedStrings", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings", files: 874, word: 0, power_point: 0, excel: 874, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "RelSheetMetadata", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata", files: 11, word: 0, power_point: 0, excel: 11, visio: 0, external: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx", sha256: "d530b333405b18ce9f29fcc5be54b7a7b0d3a9e1cdfea1d1b91f65991377c585" },
    Entry { name: "RelSlide", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide", files: 1147, word: 0, power_point: 1147, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelSlideLayout", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelSlideMaster", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelStyles", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles", files: 2389, word: 1216, power_point: 0, excel: 1173, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelTable", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table", files: 132, word: 0, power_point: 0, excel: 132, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/50867_with_table.xlsx", sha256: "142c5e3e48bde3adb5378f7c143b7374f24177d949b6117e4cbfd7ab1e7bae1a" },
    Entry { name: "RelTableSingleCells", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableSingleCells", files: 15, word: 0, power_point: 0, excel: 15, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55850.xlsx", sha256: "fc8393fc5f9d4d8b436aa65abb6b79ed744ab5c71ff0bcf42b2aade78a5a8a5f" },
    Entry { name: "RelTableStyles", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelTags", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags", files: 30, word: 0, power_point: 30, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "RelTheme", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme", files: 3564, word: 1212, power_point: 1162, excel: 1161, visio: 29, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelThemeOverride", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride", files: 16, word: 0, power_point: 14, excel: 2, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx", sha256: "443016bb8dfe45d080cce2db36f21f8727c86477f72698aa4086c32a41a16160" },
    Entry { name: "RelUsernames", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/usernames", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx", sha256: "257afc6f7b67869647569d8fda3285351e1a496741a3409a5ab28983ddfbc737" },
    Entry { name: "RelVideo", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video", files: 13, word: 0, power_point: 13, excel: 0, visio: 0, external: 1, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedVideo.pptx", sha256: "7940e3b1a339db11f00b65399a2fe77e0e85a5da3a30ac8d6c8a0a77527b2ab2" },
    Entry { name: "RelViewProps", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelVmlDrawing", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing", files: 143, word: 0, power_point: 49, excel: 94, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx", sha256: "5df09eff2c5fbb2bea72971421dc5507d68cab10ce3af8791969fdee35e76991" },
    Entry { name: "RelVolatileDependencies", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/volatileDependencies", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, external: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/Other/Cubes/CubeFromRange-Input.xlsx", sha256: "042ab4453b5a5829130853adf74106210cd7646071ff370a3a0fafae96579de3" },
    Entry { name: "RelWebSettings", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/webSettings", files: 1190, word: 1190, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx", sha256: "085e8dbbb0674ac78906710dcd1a431d162fe3432d86adaa18f578a514a83125" },
    Entry { name: "RelWorksheet", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet", files: 1175, word: 0, power_point: 0, excel: 1175, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm", sha256: "8108853394e1ab8964f13d0ee81c122ebabd0c5587a9dfeb934340e7a8d333f1" },
    Entry { name: "RelXmlMaps", value: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/xmlMaps", files: 17, word: 0, power_point: 0, excel: 17, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55850.xlsx", sha256: "fc8393fc5f9d4d8b436aa65abb6b79ed744ab5c71ff0bcf42b2aade78a5a8a5f" },
    Entry { name: "RelHttpSchemasOpenxmlformatsOrgOfficedocument2006RelationshipsMetadataCoreProperties", value: "http://schemas.openxmlformats.org/officedocument/2006/relationships/metadata/core-properties", files: 15, word: 12, power_point: 1, excel: 2, visio: 0, external: 0, source: "pptx-repos/python-pptx/tests/test_files/test_slides.pptx", sha256: "8442cac5daafd3211a6a1fff393640cbe5f01faed54d4e00d9aa4fdcba23f7e0" },
    Entry { name: "RelOrigin", value: "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin", files: 5, word: 0, power_point: 4, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/xmldsign/PPT2016withComment.pptx", sha256: "eb9c7e7ab89fb0fd4d7e18c5910228398ebcc0700a3f4b4f5175beac8f4f455d" },
    Entry { name: "RelSignature", value: "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature", files: 5, word: 0, power_point: 4, excel: 1, visio: 0, external: 0, source: "pptx-repos/apache-poi/test-data/xmldsign/PPT2016withComment.pptx", sha256: "eb9c7e7ab89fb0fd4d7e18c5910228398ebcc0700a3f4b4f5175beac8f4f455d" },
    Entry { name: "RelMeatadataCoreProperties", value: "http://schemas.openxmlformats.org/package/2006/relationships/meatadata/core-properties", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, external: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/bug66675.xlsx", sha256: "3a1ad731e168ebec18a2ddee93455511d70d8ca8b489c44bbd189ef9cd8ed403" },
    Entry { name: "RelMetadataCoreProperties", value: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", files: 3600, word: 1218, power_point: 1159, excel: 1170, visio: 53, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelMetadataExtendedProperties", value: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/extended-properties", files: 101, word: 0, power_point: 101, excel: 0, visio: 0, external: 0, source: "pptx-repos/pandoc/test/pptx-reader/lists-writer.pptx", sha256: "24f93672ad527d427ea416c6e69363c78f71c3721883b7f293cf94791d48dbc5" },
    Entry { name: "RelThumbnail", value: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail", files: 1117, word: 39, power_point: 959, excel: 70, visio: 49, external: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx", sha256: "79e1d218bfb2903e8dc8425a6b1997d9c1976f5a5f025bada85b0c47b5777969" },
    Entry { name: "RelN2006FontTable", value: "http://schemas.openxmlformats.org/wordprocessingml/2006/fontTable", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, external: 0, source: "docx-lo/ooxmlexport/tdf90789-2.docx", sha256: "836b334c3ba0765476b297ba8855782c3a81908bb0f81b7acb78a3fab3412bbb" },
];

/// relTargets lists, per relationship type, the content types of the parts
/// it targeted in Office-authored files.
pub(crate) static REL_TARGETS: &'static [Target] = &[
    Target { rel: "http://schemas.dell.com/ddp/2016/relationships/hmacFile", content_type: "application/xml", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx" },
    Target { rel: "http://schemas.dell.com/ddp/2016/relationships/metadataFile", content_type: "application/xml", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx" },
    Target { rel: "http://schemas.dell.com/ddp/2016/relationships/xenFile", content_type: "application/octet-stream", files: 3, word: 0, power_point: 1, excel: 2, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/customxml.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary", content_type: "application/vnd.ms-office.activeX", files: 23, word: 5, power_point: 13, excel: 5, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/activex_checkbox.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2006/relationships/keyMapCustomizations", content_type: "application/vnd.ms-word.keyMapCustomizations+xml", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/bnc837302.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2006/relationships/vbaProject", content_type: "application/vnd.ms-office.vbaProject", files: 36, word: 0, power_point: 1, excel: 33, visio: 2, source: "pptx-repos/apache-poi/test-data/slideshow/keyframes.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2006/relationships/xlMacrosheet", content_type: "application/vnd.ms-excel.macrosheet+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/64420.xlsm" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing", content_type: "application/vnd.ms-office.drawingml.diagramDrawing+xml", files: 86, word: 8, power_point: 72, excel: 6, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/hdphoto", content_type: "image/vnd.ms-photo", files: 8, word: 4, power_point: 3, excel: 1, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug65523.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/media", content_type: "audio/mpeg", files: 4, word: 0, power_point: 4, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedAudio.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/media", content_type: "video/mp4", files: 9, word: 0, power_point: 9, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedVideo.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/media", content_type: "video/unknown", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/open-xml-powertools/TestFiles/PP006-Videos.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/media", content_type: "video/x-msvideo", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf106867.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2007/relationships/stylesWithEffects", content_type: "application/vnd.ms-word.stylesWithEffects+xml", files: 514, word: 514, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/2-id.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2011/relationships/chartColorStyle", content_type: "application/vnd.ms-office.chartcolorstyle+xml", files: 111, word: 7, power_point: 79, excel: 25, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/chart-picture-bg.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2011/relationships/chartStyle", content_type: "application/vnd.ms-office.chartstyle+xml", files: 111, word: 7, power_point: 79, excel: 25, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/chart-picture-bg.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2011/relationships/commentsExtended", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml", files: 10, word: 10, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/CommentDone.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2011/relationships/people", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.people+xml", files: 32, word: 32, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/CT-with-frame.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2011/relationships/webextension", content_type: "application/vnd.ms-office.webextension+xml", files: 4, word: 1, power_point: 0, excel: 3, visio: 0, source: "docx-lo/ooxmlimport/n820504.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2014/relationships/chartEx", content_type: "application/vnd.ms-office.chartex+xml", files: 6, word: 0, power_point: 6, excel: 0, visio: 0, source: "pptx-repos/libreoffice-core/chart2/qa/extras/data/pptx/funnel-pp1.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2015/10/relationships/revisionInfo", content_type: "application/vnd.ms-powerpoint.revisioninfo+xml", files: 65, word: 0, power_point: 65, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug65228.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2016/09/relationships/commentsIds", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsIds+xml", files: 10, word: 10, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/CommentDone.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2016/11/relationships/changesInfo", content_type: "application/vnd.ms-powerpoint.changesinfo+xml", files: 8, word: 0, power_point: 8, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/ArtisticEffectSample.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValue", content_type: "application/vnd.ms-excel.rdrichvalue+xml", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx" },
    Target { rel: "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueStructure", content_type: "application/vnd.ms-excel.rdrichvaluestructure+xml", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx" },
    Target { rel: "http://schemas.microsoft.com/office/2017/06/relationships/rdRichValueTypes", content_type: "application/vnd.ms-excel.rdrichvaluetypes+xml", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx" },
    Target { rel: "http://schemas.microsoft.com/office/2017/10/relationships/person", content_type: "application/vnd.ms-excel.person+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/64759.xlsx" },
    Target { rel: "http://schemas.microsoft.com/office/2018/08/relationships/commentsExtensible", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtensible+xml", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/CommentDone.docx" },
    Target { rel: "http://schemas.microsoft.com/office/2018/10/relationships/authors", content_type: "application/vnd.ms-powerpoint.authors+xml", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/modern-comments.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2020/02/relationships/classificationlabels", content_type: "application/vnd.ms-office.classificationlabels+xml", files: 16, word: 0, power_point: 14, excel: 2, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/multiplelayoutfooter.pptx" },
    Target { rel: "http://schemas.microsoft.com/office/2022/10/relationships/richValueRel", content_type: "application/vnd.ms-excel.richvaluerel+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/document", content_type: "application/vnd.ms-visio.drawing.macroEnabled.main+xml", files: 3, word: 0, power_point: 0, excel: 0, visio: 3, source: "vsdx-repos/apache-poi/test-data/diagram/SimpleMacro.vsdm" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/document", content_type: "application/vnd.ms-visio.drawing.main+xml", files: 48, word: 0, power_point: 0, excel: 0, visio: 48, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/master", content_type: "application/vnd.ms-visio.master+xml", files: 40, word: 0, power_point: 0, excel: 0, visio: 40, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/masters", content_type: "application/vnd.ms-visio.masters+xml", files: 40, word: 0, power_point: 0, excel: 0, visio: 40, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/page", content_type: "application/vnd.ms-visio.page+xml", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/pages", content_type: "application/vnd.ms-visio.pages+xml", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/validation", content_type: "application/vnd.ms-visio.validation+xml", files: 2, word: 0, power_point: 0, excel: 0, visio: 2, source: "vsdx-repos/libvisio/src/test/data/tdf154379-QuickStyleFillMatrix.vsdx" },
    Target { rel: "http://schemas.microsoft.com/visio/2010/relationships/windows", content_type: "application/vnd.ms-visio.windows+xml", files: 53, word: 0, power_point: 0, excel: 0, visio: 53, source: "vsdx-repos/apache-poi/test-data/diagram/60489.vsdx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio", content_type: "audio/mpeg", files: 4, word: 0, power_point: 4, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedAudio.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio", content_type: "audio/wav", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, source: "pptx-repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/assets/TestDataStorage/v2FxTestFiles/presentation/SoundTest.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio", content_type: "audio/x-wav", files: 3, word: 0, power_point: 3, excel: 0, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf114848.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/calcChain", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml", files: 310, word: 0, power_point: 0, excel: 310, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart", content_type: "application/vnd.openxmlformats-officedocument.drawingml.chart+xml", files: 227, word: 14, power_point: 139, excel: 74, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartUserShapes", content_type: "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml", files: 7, word: 0, power_point: 6, excel: 1, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chartsheet", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml", files: 23, word: 0, power_point: 0, excel: 23, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/47813.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors", content_type: "application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml", files: 48, word: 0, power_point: 48, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments", content_type: "application/vnd.openxmlformats-officedocument.presentationml.comments+xml", files: 5, word: 0, power_point: 5, excel: 0, visio: 0, source: "pptx-repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testComment.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml", files: 53, word: 0, power_point: 0, excel: 53, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/45544.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml", files: 21, word: 21, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/connections", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.connections+xml", files: 36, word: 0, power_point: 0, excel: 36, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55923.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control", content_type: "application/vnd.ms-office.activeX+xml", files: 26, word: 5, power_point: 14, excel: 7, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/keyframes.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/ctrlProp", content_type: "application/vnd.ms-excel.controlproperties+xml", files: 23, word: 0, power_point: 0, excel: 23, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/62629_target.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties", content_type: "application/vnd.openxmlformats-officedocument.custom-properties+xml", files: 468, word: 138, power_point: 179, excel: 98, visio: 53, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customProperty", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.customProperty", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/60512.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml", content_type: "application/inkml+xml", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml", content_type: "application/xml", files: 383, word: 318, power_point: 37, excel: 28, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps", content_type: "application/vnd.openxmlformats-officedocument.customXmlProperties+xml", files: 383, word: 319, power_point: 36, excel: 28, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/60810.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramColors", content_type: "application/vnd.openxmlformats-officedocument.drawingml.diagramColors+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData", content_type: "application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramLayout", content_type: "application/vnd.openxmlformats-officedocument.drawingml.diagramLayout+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramQuickStyle", content_type: "application/vnd.openxmlformats-officedocument.drawingml.diagramStyle+xml", files: 140, word: 8, power_point: 125, excel: 7, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/dialogsheet", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.dialogsheet+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/TryToLoad/DialogSheet.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing", content_type: "application/vnd.openxmlformats-officedocument.drawing+xml", files: 210, word: 0, power_point: 0, excel: 210, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml", files: 456, word: 456, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties", content_type: "application/vnd.openxmlformats-officedocument.extended-properties+xml", files: 3505, word: 1218, power_point: 1061, excel: 1173, visio: 53, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/externalLink", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.externalLink+xml", files: 32, word: 0, power_point: 0, excel: 32, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/46535.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/font", content_type: "application/x-fontdata", files: 9, word: 0, power_point: 9, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/placeholder-layout-color.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml", files: 1213, word: 1213, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml", files: 273, word: 273, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml", files: 456, word: 456, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/glossaryDocument", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document.glossary+xml", files: 56, word: 56, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/Cool15788_symbolContentControl.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/handoutMaster", content_type: "application/vnd.openxmlformats-officedocument.presentationml.handoutMaster+xml", files: 124, word: 0, power_point: 124, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/openxml4j/at.pzp.www_uploads_media_PP_Scheinecker-jdk6error.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml", files: 261, word: 261, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/gif", files: 32, word: 16, power_point: 16, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/jpeg", files: 279, word: 61, power_point: 179, excel: 39, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/jpg", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/python-pptx/features/steps/test_files/test-image-jpg-mime.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/png", files: 392, word: 109, power_point: 248, excel: 35, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/svg+xml", files: 17, word: 2, power_point: 14, excel: 1, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf169496_hidden_graphic.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/tiff", files: 6, word: 4, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/ArtisticEffectSample.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/x-emf", files: 95, word: 33, power_point: 41, excel: 20, visio: 1, source: "pptx-repos/apache-poi/test-data/slideshow/KEY02.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image", content_type: "image/x-wmf", files: 49, word: 15, power_point: 32, excel: 2, visio: 0, source: "pptx-repos/apache-poi/test-data/openxml4j/at.pzp.www_uploads_media_PP_Scheinecker-jdk6error.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/metadata/core-properties", content_type: "application/vnd.openxmlformats-package.core-properties+xml", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/libreoffice-core/oox/qa/unit/data/tdf165180_standardConnectorsISO29500.potx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster", content_type: "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml", files: 352, word: 0, power_point: 352, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide", content_type: "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml", files: 267, word: 0, power_point: 267, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress013.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml", files: 353, word: 353, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.ms-excel.sheet.macroEnabled.main+xml", files: 45, word: 0, power_point: 0, excel: 45, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.ms-excel.template.macroEnabled.main+xml", files: 4, word: 0, power_point: 0, excel: 4, visio: 0, source: "xlsx-repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testEXCEL_macro_enabled_template.xltm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml", files: 1116, word: 0, power_point: 1116, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml", files: 44, word: 0, power_point: 44, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug59273.potx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml", files: 1081, word: 0, power_point: 0, excel: 1081, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/123233_charts.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml", files: 45, word: 0, power_point: 0, excel: 45, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/test.xltx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml", files: 1217, word: 1217, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject", content_type: "application/msword", files: 7, word: 1, power_point: 4, excel: 2, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug62513.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject", content_type: "application/vnd.ms-excel", files: 6, word: 2, power_point: 3, excel: 1, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject", content_type: "application/vnd.openxmlformats-officedocument.oleObject", files: 56, word: 14, power_point: 35, excel: 7, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/alterman_security.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", content_type: "application/vnd.ms-excel.sheet.macroEnabled.12", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/fdo76098.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", content_type: "application/vnd.openxmlformats-officedocument.presentationml.presentation", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/ExcelWithAttachments.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", content_type: "application/vnd.openxmlformats-officedocument.presentationml.slide", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/fdo79968.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", files: 147, word: 16, power_point: 130, excel: 1, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document", files: 10, word: 3, power_point: 6, excel: 1, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/bug62513.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheDefinition", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheDefinition+xml", files: 139, word: 0, power_point: 0, excel: 139, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotCacheRecords", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotCacheRecords+xml", files: 129, word: 0, power_point: 0, excel: 129, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.pivotTable+xml", files: 135, word: 0, power_point: 0, excel: 135, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/54436.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/powerPivotData", content_type: "application/vnd.openxmlformats-officedocument.model+data", files: 3, word: 0, power_point: 0, excel: 3, visio: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/Other/Cubes/CubeFromRange-Input.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/presProps", content_type: "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings", content_type: "application/vnd.openxmlformats-officedocument.presentationml.printerSettings", files: 77, word: 0, power_point: 77, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/2411-Performance_Up.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/printerSettings", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.printerSettings", files: 380, word: 0, power_point: 0, excel: 380, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/1_NoIden.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/queryTable", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.queryTable+xml", files: 9, word: 0, power_point: 0, excel: 9, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/StructuredRefs-lots-with-lookups.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionHeaders", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.revisionHeaders+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/revisionLog", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.revisionLog+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml", files: 1212, word: 1212, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml", files: 873, word: 0, power_point: 0, excel: 873, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml", files: 11, word: 0, power_point: 0, excel: 11, visio: 0, source: "xlsx-repos/calamine/tests/picture_richdata.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide", content_type: "application/vnd.openxmlformats-officedocument.presentationml.slide+xml", files: 1147, word: 0, power_point: 1147, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout", content_type: "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster", content_type: "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml", files: 1173, word: 0, power_point: 0, excel: 1173, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml", files: 1215, word: 1215, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml", files: 132, word: 0, power_point: 0, excel: 132, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/50867_with_table.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableSingleCells", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.tableSingleCells+xml", files: 15, word: 0, power_point: 0, excel: 15, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55850.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles", content_type: "application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags", content_type: "application/vnd.openxmlformats-officedocument.presentationml.tags+xml", files: 30, word: 0, power_point: 30, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme", content_type: "application/vnd.openxmlformats-officedocument.theme+xml", files: 3563, word: 1212, power_point: 1162, excel: 1160, visio: 29, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride", content_type: "application/vnd.openxmlformats-officedocument.themeOverride+xml", files: 16, word: 0, power_point: 14, excel: 2, visio: 0, source: "pptx-repos/apache-poi/test-data/integration/stress021.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/usernames", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.userNames+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/workbookProtection_workbook_revision_protected.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video", content_type: "video/mp4", files: 9, word: 0, power_point: 9, excel: 0, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/EmbeddedVideo.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video", content_type: "video/unknown", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/open-xml-powertools/TestFiles/PP006-Videos.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video", content_type: "video/x-msvideo", files: 2, word: 0, power_point: 2, excel: 0, visio: 0, source: "pptx-repos/libreoffice-core/sd/qa/unit/data/pptx/tdf106867.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/viewProps", content_type: "application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml", files: 1162, word: 0, power_point: 1162, excel: 0, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing", content_type: "application/vnd.openxmlformats-officedocument.vmlDrawing", files: 143, word: 0, power_point: 49, excel: 94, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/aascu.org_workarea_downloadasset.aspx_id=5864.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/volatileDependencies", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.volatileDependencies+xml", files: 7, word: 0, power_point: 0, excel: 7, visio: 0, source: "xlsx-repos/closedxml/ClosedXML.Tests/Resource/Other/Cubes/CubeFromRange-Input.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/webSettings", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.webSettings+xml", files: 1189, word: 1189, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/090716_Studentische_Arbeit_VWS.docx" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet", content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml", files: 1175, word: 0, power_point: 0, excel: 1175, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/0-www-crossref-org.lib.rivier.edu_education-files_suffix-generator.xlsm" },
    Target { rel: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/xmlMaps", content_type: "application/xml", files: 17, word: 0, power_point: 0, excel: 17, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/55850.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/officedocument/2006/relationships/metadata/core-properties", content_type: "application/vnd.openxmlformats-package.core-properties+xml", files: 15, word: 12, power_point: 1, excel: 2, visio: 0, source: "pptx-repos/python-pptx/tests/test_files/test_slides.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin", content_type: "application/vnd.openxmlformats-package.digital-signature-origin", files: 5, word: 0, power_point: 4, excel: 1, visio: 0, source: "pptx-repos/apache-poi/test-data/xmldsign/PPT2016withComment.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature", content_type: "application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml", files: 5, word: 0, power_point: 4, excel: 1, visio: 0, source: "pptx-repos/apache-poi/test-data/xmldsign/PPT2016withComment.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/meatadata/core-properties", content_type: "application/vnd.openxmlformats-package.core-properties+xml", files: 2, word: 0, power_point: 0, excel: 2, visio: 0, source: "xlsx-repos/apache-poi/test-data/spreadsheet/bug66675.xlsx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", content_type: "application/vnd.openxmlformats-package.core-properties+xml", files: 3600, word: 1218, power_point: 1159, excel: 1170, visio: 53, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/extended-properties", content_type: "application/vnd.openxmlformats-officedocument.extended-properties+xml", files: 101, word: 0, power_point: 101, excel: 0, visio: 0, source: "pptx-repos/pandoc/test/pptx-reader/lists-writer.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail", content_type: "image/jpeg", files: 984, word: 4, power_point: 955, excel: 25, visio: 0, source: "pptx-repos/apache-poi/poi-examples/src/main/java/org/apache/poi/examples/xslf/bar-chart-template.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail", content_type: "image/x-emf", files: 80, word: 31, power_point: 0, excel: 0, visio: 49, source: "docx-lo/ooxmlexport/AnchorId.docx" },
    Target { rel: "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail", content_type: "image/x-wmf", files: 50, word: 4, power_point: 2, excel: 44, visio: 0, source: "pptx-repos/apache-poi/test-data/slideshow/sample_pptx_grouping_issues.pptx" },
    Target { rel: "http://schemas.openxmlformats.org/wordprocessingml/2006/fontTable", content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml", files: 2, word: 2, power_point: 0, excel: 0, visio: 0, source: "docx-lo/ooxmlexport/tdf90789-2.docx" },
];

/// mainFormats gives the format of each main part content type.
pub(crate) static MAIN_FORMATS: &'static [MainFormat] = &[
    MainFormat { content_type: "application/vnd.ms-visio.drawing.macroEnabled.main+xml", format: "vsdx" },
    MainFormat { content_type: "application/vnd.ms-visio.drawing.main+xml", format: "vsdx" },
    MainFormat { content_type: "application/vnd.ms-excel.sheet.macroEnabled.main+xml", format: "xlsx" },
    MainFormat { content_type: "application/vnd.ms-excel.template.macroEnabled.main+xml", format: "xlsx" },
    MainFormat { content_type: "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml", format: "pptx" },
    MainFormat { content_type: "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml", format: "pptx" },
    MainFormat { content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml", format: "xlsx" },
    MainFormat { content_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml", format: "xlsx" },
    MainFormat { content_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml", format: "docx" },
];

/// minFiles is the evidence threshold the table was extracted with.
pub(crate) const MIN_FILES: i64 = 2;
