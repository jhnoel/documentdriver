use gostd::{Result, errorf};
use vsdx_vsd::{ELEM_PAGES, NS_MAIN2012, NS_REL};

/// Template returns the blank drawing's bytes, authored in code like
/// xlsx's template, member for member equal to the golden members in
/// testdata/vsdx/create/blank (designer-authored), with the content and
/// relationship types from ctypes (S0) and the core properties' times
/// from now (created and modified). Members are deflated with the fixed
/// zip time, in a fixed order, so equal inputs give equal bytes.
/// Chunk CT1.
pub fn template(now: gostd::time::Time) -> Result<Vec<u8>> {
    let stamp = now.utc().format(gostd::time::RFC3339);
    let page = vsdx_emit::Page {
        id: 0,
        name: "Page-1".into(),
        width: 8.5,
        height: 11.0,
        orientation: 0,
        rel_id: "rId1".into(),
    };
    let page =
        vsdx_emit::page_xml(&page).map_err(|err| errorf!(wrap err; "create: blank page: {err}"))?;
    let member = |name: &str, body: String| opc::ZipMember {
        name: name.to_string(),
        body,
    };
    opc::build_zip(&[
        member("[Content_Types].xml", CONTENT_TYPES_XML.to_string()),
        member("_rels/.rels", PACKAGE_RELS_XML.to_string()),
        member("docProps/app.xml", APP_XML.to_string()),
        member("docProps/core.xml", core_xml(&stamp)),
        member(
            "visio/_rels/document.xml.rels",
            DOCUMENT_RELS_XML.to_string(),
        ),
        member("visio/document.xml", DOCUMENT_XML.to_string()),
        member(
            "visio/pages/_rels/pages.xml.rels",
            PAGES_RELS_XML.to_string(),
        ),
        member(
            "visio/pages/page1.xml",
            String::from_utf8_lossy(&vsdx_emit::page_contents_xml()).into_owned(),
        ),
        member("visio/pages/pages.xml", pages_xml(&page)),
        member("visio/windows.xml", WINDOWS_XML.to_string()),
    ])
}

/// coreXML returns the core properties member with created and
/// modified stamped from stamp (already formatted UTC RFC3339).
pub(crate) fn core_xml(stamp: &str) -> String {
    format!(
        concat!(
            "{}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"",
            " xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\"",
            " xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">",
            "<dcterms:created xsi:type=\"dcterms:W3CDTF\">{}</dcterms:created>",
            "<dcterms:modified xsi:type=\"dcterms:W3CDTF\">{}</dcterms:modified></cp:coreProperties>\n"
        ),
        OPC_DECL, stamp, stamp
    )
}

/// pagesXML returns the pages member: the Pages wrapper around the
/// blank Page element from emit.
pub(crate) fn pages_xml(page: &[u8]) -> String {
    format!(
        "{VISIO_DECL}<{ELEM_PAGES} xmlns='{NS_MAIN2012}' xmlns:r='{NS_REL}' xml:space='preserve'>{}</{ELEM_PAGES}>\n",
        String::from_utf8_lossy(page)
    )
}

pub(crate) const OPC_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

pub(crate) const VISIO_DECL: &str = "<?xml version='1.0' encoding='utf-8' ?>\n";

pub(crate) const CONTENT_TYPES_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/visio/document.xml\" ContentType=\"application/vnd.ms-visio.drawing.main+xml\"/><Override PartName=\"/visio/pages/pages.xml\" ContentType=\"application/vnd.ms-visio.pages+xml\"/><Override PartName=\"/visio/pages/page1.xml\" ContentType=\"application/vnd.ms-visio.page+xml\"/><Override PartName=\"/visio/windows.xml\" ContentType=\"application/vnd.ms-visio.windows+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/><Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/></Types>\n";

pub(crate) const PACKAGE_RELS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.microsoft.com/visio/2010/relationships/document\" Target=\"visio/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/><Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/></Relationships>\n";

pub(crate) const APP_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\" xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\"><Application>documentdriver</Application></Properties>\n";

pub(crate) const DOCUMENT_RELS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.microsoft.com/visio/2010/relationships/pages\" Target=\"pages/pages.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.microsoft.com/visio/2010/relationships/windows\" Target=\"windows.xml\"/></Relationships>\n";

pub(crate) const PAGES_RELS_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.microsoft.com/visio/2010/relationships/page\" Target=\"page1.xml\"/></Relationships>\n";

pub(crate) const DOCUMENT_XML: &str = "<?xml version='1.0' encoding='utf-8' ?>\n<VisioDocument xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve'><DocumentSettings TopPage='0' DefaultTextStyle='3' DefaultLineStyle='3' DefaultFillStyle='3' DefaultGuideStyle='4'><GlueSettings>9</GlueSettings><SnapSettings>65847</SnapSettings><SnapExtensions>34</SnapExtensions><SnapAngles/><DynamicGridEnabled>1</DynamicGridEnabled><ProtectStyles>0</ProtectStyles><ProtectShapes>0</ProtectShapes><ProtectMasters>0</ProtectMasters><ProtectBkgnds>0</ProtectBkgnds></DocumentSettings><FaceNames><FaceName NameU='Calibri'/></FaceNames><StyleSheets><StyleSheet ID='0' NameU='No Style' IsCustomNameU='1' Name='No Style' IsCustomName='1'><Cell N='EnableLineProps' V='1'/><Cell N='EnableFillProps' V='1'/><Cell N='EnableTextProps' V='1'/><Cell N='LineWeight' V='0.01041666666666667'/><Cell N='LineColor' V='0'/><Cell N='LinePattern' V='1'/><Cell N='Rounding' V='0'/><Cell N='FillForegnd' V='1'/><Cell N='FillBkgnd' V='0'/><Cell N='FillPattern' V='1'/><Cell N='LeftMargin' V='0'/><Cell N='RightMargin' V='0'/><Cell N='TopMargin' V='0'/><Cell N='BottomMargin' V='0'/><Cell N='VerticalAlign' V='1'/><Cell N='TextBkgnd' V='0'/><Cell N='TextBkgndTrans' V='0'/><Cell N='LangID' V='en-US'/><Cell N='PrintPageOrientation' V='1'/><Section N='Character'><Row IX='0'><Cell N='Font' V='Calibri'/><Cell N='Color' V='0'/><Cell N='Style' V='0'/><Cell N='Case' V='0'/><Cell N='Pos' V='0'/><Cell N='FontScale' V='1'/><Cell N='Size' V='0.1666666666666667'/><Cell N='Strikethru' V='0'/></Row></Section><Section N='Paragraph'><Row IX='0'><Cell N='IndFirst' V='0'/><Cell N='IndLeft' V='0'/><Cell N='IndRight' V='0'/><Cell N='SpLine' V='-1.2'/><Cell N='SpBefore' V='0'/><Cell N='SpAfter' V='0'/><Cell N='HorzAlign' V='1'/><Cell N='Bullet' V='0'/><Cell N='BulletStr' V=''/></Row></Section></StyleSheet><StyleSheet ID='1' NameU='Text Only' IsCustomNameU='1' Name='Text Only' IsCustomName='1' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='LinePattern' V='0'/><Cell N='FillPattern' V='0'/><Cell N='LeftMargin' V='0'/><Cell N='RightMargin' V='0'/><Cell N='TopMargin' V='0'/><Cell N='BottomMargin' V='0'/></StyleSheet><StyleSheet ID='2' NameU='None' IsCustomNameU='1' Name='None' IsCustomName='1' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='LinePattern' V='0'/><Cell N='FillPattern' V='0'/></StyleSheet><StyleSheet ID='3' NameU='Normal' IsCustomNameU='1' Name='Normal' IsCustomName='1' LineStyle='6' FillStyle='6' TextStyle='6'><Cell N='LeftMargin' V='0.05555555555555555' U='PT'/><Cell N='RightMargin' V='0.05555555555555555' U='PT'/><Cell N='TopMargin' V='0.05555555555555555' U='PT'/><Cell N='BottomMargin' V='0.05555555555555555' U='PT'/></StyleSheet><StyleSheet ID='4' NameU='Guide' IsCustomNameU='1' Name='Guide' IsCustomName='1' LineStyle='3' FillStyle='3' TextStyle='3'><Cell N='LineWeight' V='0' U='PT'/><Cell N='LineColor' V='#7f7f7f'/><Cell N='LinePattern' V='23'/><Cell N='FillPattern' V='0'/></StyleSheet><StyleSheet ID='6' NameU='Theme' IsCustomNameU='1' Name='Theme' IsCustomName='1' LineStyle='0' FillStyle='0' TextStyle='0'/></StyleSheets><DocumentSheet NameU='TheDoc' IsCustomNameU='1' Name='TheDoc' IsCustomName='1' LineStyle='0' FillStyle='0' TextStyle='0'><Cell N='OutputFormat' V='0'/><Cell N='LockPreview' V='0'/><Cell N='DocLangID' V='en-US'/></DocumentSheet></VisioDocument>\n";

pub(crate) const WINDOWS_XML: &str = "<?xml version='1.0' encoding='utf-8' ?>\n<Windows ClientWidth='1280' ClientHeight='800' xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve'><Window ID='0' WindowType='Drawing' WindowState='1073741824' WindowLeft='0' WindowTop='0' WindowWidth='1280' WindowHeight='800' ContainerType='Page' Page='0' ViewScale='-1' ViewCenterX='4.25' ViewCenterY='5.5'><ShowRulers>1</ShowRulers><ShowGrid>1</ShowGrid><ShowPageBreaks>0</ShowPageBreaks><ShowGuides>1</ShowGuides><ShowConnectionPoints>1</ShowConnectionPoints><GlueSettings>9</GlueSettings><SnapSettings>65847</SnapSettings><SnapExtensions>34</SnapExtensions><SnapAngles/><DynamicGridEnabled>1</DynamicGridEnabled><TabSplitterPos>0.5</TabSplitterPos></Window></Windows>\n";

#[cfg(test)]
mod tests {
    use super::*;

    /// The members are the golden ones of the blank drawing.
    #[test]
    fn golden_members() {
        let golden = |name: &str| {
            let path = format!(
                "{}/../../testdata/vsdx/create/blank/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
        };
        for (name, body) in [
            ("[Content_Types].xml", CONTENT_TYPES_XML),
            ("_rels/.rels", PACKAGE_RELS_XML),
            ("docProps/app.xml", APP_XML),
            ("visio/_rels/document.xml.rels", DOCUMENT_RELS_XML),
            ("visio/document.xml", DOCUMENT_XML),
            ("visio/pages/_rels/pages.xml.rels", PAGES_RELS_XML),
            ("visio/windows.xml", WINDOWS_XML),
        ] {
            assert_eq!(body, golden(name), "{name}");
        }
        assert_eq!(
            core_xml("2000-01-01T00:00:00Z"),
            golden("docProps/core.xml")
        );
        let page = vsdx_emit::Page {
            id: 0,
            name: "Page-1".into(),
            width: 8.5,
            height: 11.0,
            orientation: 0,
            rel_id: "rId1".into(),
        };
        assert_eq!(
            pages_xml(&vsdx_emit::page_xml(&page).unwrap()),
            golden("visio/pages/pages.xml")
        );
    }
}
