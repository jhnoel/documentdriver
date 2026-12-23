use crate::layouts::{EMU, ID, NUMBER_FIELD, Page, Ph, SOFT, accent, sp, tree, xfrm};
use crate::theme::theme_xml;
use crate::*;
use gostd::Result;
use ooxml_ctypes as ct;

/// DECL opens every part.
pub(crate) const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// template returns the bytes of a deck of the look given that has no
/// slides: one master with the layouts of LAYOUTS, a notes master, and
/// the core properties' times from now. Members are in a fixed order with
/// the fixed zip time, so equal inputs give equal bytes.
pub fn template(look: &Look, now: gostd::time::Time) -> Result<Vec<u8>> {
    let stamp = now.utc().format(gostd::time::RFC3339);
    let members: Vec<opc::ZipMember> = members(look, &stamp)
        .into_iter()
        .map(|(name, body)| opc::ZipMember { name, body })
        .collect();
    opc::build_zip(&members)
}

/// members returns the names and contents of the template's members.
pub(crate) fn members(look: &Look, stamp: &str) -> Vec<(String, String)> {
    // The parts, each with its content type and its relationships.
    let mut parts: Vec<(String, &str, String, Vec<Rel>)> = vec![
        (
            "docProps/app.xml".into(),
            ct::CT_EXTENDED_PROPERTIES,
            format!(
                r#"{DECL}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>documentdriver</Application></Properties>{}"#,
                "\n"
            ),
            Vec::new(),
        ),
        (
            "docProps/core.xml".into(),
            ct::CT_PACKAGE_CORE_PROPERTIES,
            core_xml(stamp),
            Vec::new(),
        ),
        (
            "ppt/presentation.xml".into(),
            ct::CT_PRESENTATIONML_PRESENTATION_MAIN,
            presentation_xml(look.size),
            vec![
                (ct::REL_SLIDE_MASTER, "slideMasters/slideMaster1.xml".into()),
                (ct::REL_NOTES_MASTER, "notesMasters/notesMaster1.xml".into()),
                (ct::REL_PRES_PROPS, "presProps.xml".into()),
                (ct::REL_VIEW_PROPS, "viewProps.xml".into()),
                (ct::REL_THEME, "theme/theme1.xml".into()),
                (ct::REL_TABLE_STYLES, "tableStyles.xml".into()),
            ],
        ),
        (
            "ppt/presProps.xml".into(),
            ct::CT_PRESENTATIONML_PRES_PROPS,
            format!("{DECL}<p:presentationPr {}/>\n", namespaces()),
            Vec::new(),
        ),
        (
            "ppt/viewProps.xml".into(),
            ct::CT_PRESENTATIONML_VIEW_PROPS,
            format!("{DECL}<p:viewPr {}/>\n", namespaces()),
            Vec::new(),
        ),
        (
            "ppt/tableStyles.xml".into(),
            ct::CT_PRESENTATIONML_TABLE_STYLES,
            format!(
                "{DECL}<a:tblStyleLst xmlns:a=\"{}\" def=\"{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}\"/>\n",
                pptx_derive::DML[0]
            ),
            Vec::new(),
        ),
        (
            "ppt/theme/theme1.xml".into(),
            ct::CT_THEME,
            theme_xml("Plain", look),
            Vec::new(),
        ),
        (
            "ppt/theme/theme2.xml".into(),
            ct::CT_THEME,
            theme_xml("Notes", look),
            Vec::new(),
        ),
    ];
    let mut to_layouts: Vec<Rel> = Vec::new();
    for (i, layout) in (1..).zip(&LAYOUTS) {
        to_layouts.push((
            ct::REL_SLIDE_LAYOUT,
            format!("../slideLayouts/slideLayout{i}.xml"),
        ));
        parts.push((
            format!("ppt/slideLayouts/slideLayout{i}.xml"),
            ct::CT_PRESENTATIONML_SLIDE_LAYOUT,
            layout.xml(look.size),
            vec![(
                ct::REL_SLIDE_MASTER,
                "../slideMasters/slideMaster1.xml".into(),
            )],
        ));
    }
    to_layouts.push((ct::REL_THEME, "../theme/theme1.xml".into()));
    parts.push((
        "ppt/slideMasters/slideMaster1.xml".into(),
        ct::CT_PRESENTATIONML_SLIDE_MASTER,
        master_xml(look.size),
        to_layouts,
    ));
    parts.push((
        "ppt/notesMasters/notesMaster1.xml".into(),
        ct::CT_PRESENTATIONML_NOTES_MASTER,
        notes_master_xml(look.size),
        vec![(ct::REL_THEME, "../theme/theme2.xml".into())],
    ));

    let overrides: String = parts
        .iter()
        .map(|(name, type_, ..)| format!(r#"<Override PartName="/{name}" ContentType="{type_}"/>"#))
        .collect();
    let mut out = vec![
        (
            "[Content_Types].xml".to_string(),
            format!(
                "{DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"{}\"/><Default Extension=\"xml\" ContentType=\"{}\"/>{overrides}</Types>\n",
                ct::CT_PACKAGE_RELATIONSHIPS,
                ct::CT_APPLICATION_XML
            ),
        ),
        (
            "_rels/.rels".to_string(),
            rels_xml(&[
                (ct::REL_OFFICE_DOCUMENT, "ppt/presentation.xml".into()),
                (ct::REL_METADATA_CORE_PROPERTIES, "docProps/core.xml".into()),
                (ct::REL_EXTENDED_PROPERTIES, "docProps/app.xml".into()),
            ]),
        ),
    ];
    for (name, _, body, rels) in parts {
        if !rels.is_empty()
            && let Some((dir, file)) = name.rsplit_once('/')
        {
            out.push((format!("{dir}/_rels/{file}.rels"), rels_xml(&rels)));
        }
        out.push((name, body));
    }
    out
}

/// Rel is a relationship: its type and its target. Its id is rIdN, N its
/// place in the part's list from 1.
type Rel = (&'static str, String);

/// rels_xml returns a relationships part.
fn rels_xml(rels: &[Rel]) -> String {
    let list: String = (1..)
        .zip(rels)
        .map(|(i, (type_, target))| {
            format!(r#"<Relationship Id="rId{i}" Type="{type_}" Target="{target}"/>"#)
        })
        .collect();
    format!(
        "{DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{list}</Relationships>\n"
    )
}

/// namespaces declares the three namespaces of a PresentationML part.
pub(crate) fn namespaces() -> String {
    format!(
        r#"xmlns:a="{}" xmlns:r="{}" xmlns:p="{}""#,
        pptx_derive::DML[0],
        pptx_derive::REL[0],
        pptx_derive::PML[0]
    )
}

/// core_xml returns the core properties, created and modified at stamp.
fn core_xml(stamp: &str) -> String {
    format!(
        concat!(
            "{}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\"",
            " xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\"",
            " xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">",
            "<dcterms:created xsi:type=\"dcterms:W3CDTF\">{}</dcterms:created>",
            "<dcterms:modified xsi:type=\"dcterms:W3CDTF\">{}</dcterms:modified></cp:coreProperties>\n"
        ),
        DECL, stamp, stamp
    )
}

/// FIRST_ID is the smallest id a master or a layout may have; the two
/// share one numbering.
const FIRST_ID: i64 = 2147483648;

/// presentation_xml returns the presentation part, without a slide list.
fn presentation_xml(size: Size) -> String {
    let type_ = match size {
        Size::Wide => "",
        Size::Standard => r#" type="screen4x3""#,
    };
    let text: String = (0..9)
        .map(|i| {
            level(
                i,
                &format!(
                    r#" marL="{}" algn="l" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1""#,
                    i * 36 * EMU
                ),
                "",
                18,
                "",
                r#"<a:schemeClr val="tx1"/>"#,
            )
        })
        .collect();
    format!(
        concat!(
            "{}<p:presentation {} saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"{}\" r:id=\"rId1\"/></p:sldMasterIdLst>",
            "<p:notesMasterIdLst><p:notesMasterId r:id=\"rId2\"/></p:notesMasterIdLst>",
            "<p:sldSz cx=\"{}\" cy=\"{}\"{}/><p:notesSz cx=\"{}\" cy=\"{}\"/>",
            "<p:defaultTextStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr>{}</p:defaultTextStyle></p:presentation>\n"
        ),
        DECL,
        namespaces(),
        FIRST_ID,
        size.width() * EMU,
        540 * EMU,
        type_,
        540 * EMU,
        720 * EMU,
        text
    )
}

/// level returns the paragraph properties of list level i from 0: the
/// attributes, the spacing and bullet elements, and text of a size in
/// points, more attributes and a colour, in the theme's body font.
fn level(i: i64, attrs: &str, inner: &str, size: i64, run: &str, color: &str) -> String {
    let n = i + 1;
    format!(
        r#"<a:lvl{n}pPr{attrs}>{inner}<a:defRPr sz="{size}00"{run} kern="1200"><a:solidFill>{color}</a:solidFill><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{n}pPr>"#
    )
}

/// master_xml returns the slide master: white, with a short bar in accent1
/// hanging from the top edge above the title.
fn master_xml(size: Size) -> String {
    let p = Page::new(size);
    let [date, footer, number] = p.footer_boxes();
    let small = |align: &str| {
        format!(
            r#"<a:lvl1pPr algn="{align}"><a:defRPr sz="1100"><a:solidFill>{SOFT}</a:solidFill></a:defRPr></a:lvl1pPr>"#
        )
    };
    let middle =
        r#"<a:bodyPr vert="horz" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0" anchor="ctr"/>"#;
    let shapes = [
        accent([p.m, 0, 72, 8], ""),
        sp(
            &Ph::new("title", 0, "Title Placeholder", p.title()).body(
                r#"<a:bodyPr vert="horz" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0" anchor="b"><a:normAutofit/></a:bodyPr>"#,
            ),
            "",
        ),
        sp(
            &Ph::new("body", 1, "Text Placeholder", p.body()).body(
                r#"<a:bodyPr vert="horz" lIns="0" tIns="0" rIns="0" bIns="0" rtlCol="0"><a:normAutofit/></a:bodyPr>"#,
            ),
            &all_levels(),
        ),
        sp(
            &Ph::new("dt", 2, "Date Placeholder", date).size("half").body(middle).list(small("l")),
            "",
        ),
        sp(
            &Ph::new("ftr", 3, "Footer Placeholder", footer)
                .size("quarter")
                .body(middle)
                .list(small("ctr")),
            "",
        ),
        sp(
            &Ph::new("sldNum", 4, "Slide Number Placeholder", number)
                .size("quarter")
                .body(middle)
                .list(small("r")),
            NUMBER_FIELD,
        ),
    ];
    let ids: String = (1..=LAYOUTS.len() as i64)
        .map(|i| format!(r#"<p:sldLayoutId id="{}" r:id="rId{i}"/>"#, FIRST_ID + i))
        .collect();
    format!(
        concat!(
            "{}<p:sldMaster {}><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>{}</p:cSld>{}",
            "<p:sldLayoutIdLst>{}</p:sldLayoutIdLst><p:txStyles>",
            "<p:titleStyle><a:lvl1pPr algn=\"l\" defTabSz=\"914400\" rtl=\"0\" eaLnBrk=\"1\" latinLnBrk=\"0\" hangingPunct=\"1\"><a:lnSpc><a:spcPct val=\"90000\"/></a:lnSpc><a:spcBef><a:spcPct val=\"0\"/></a:spcBef><a:buNone/>",
            "<a:defRPr sz=\"3000\" b=\"1\" kern=\"1200\"><a:solidFill><a:schemeClr val=\"tx2\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/><a:ea typeface=\"+mj-ea\"/><a:cs typeface=\"+mj-cs\"/></a:defRPr></a:lvl1pPr></p:titleStyle>",
            "<p:bodyStyle>{}</p:bodyStyle><p:otherStyle><a:defPPr><a:defRPr lang=\"en-US\"/></a:defPPr>{}</p:otherStyle></p:txStyles></p:sldMaster>\n"
        ),
        DECL,
        namespaces(),
        tree(&shapes),
        COLOR_MAP,
        ids,
        body_style(),
        (0..9)
            .map(|i| level(
                i,
                &format!(r#" marL="{}" algn="l""#, i * 36 * EMU),
                "",
                18,
                "",
                r#"<a:schemeClr val="tx1"/>"#
            ))
            .collect::<String>()
    )
}

/// COLOR_MAP maps the slide's colours to the theme's: light background.
const COLOR_MAP: &str = r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;

/// body_style returns the nine levels of the master's text: a bullet in
/// accent1, sizes from 24 pt down to 16, each level indented 22 pt more.
/// PowerPoint offers five levels; the rest look like the fifth.
fn body_style() -> String {
    const STEP: i64 = 22;
    (0..9)
        .map(|i| {
            let (size, before) = [(24, 12), (20, 6), (18, 5), (16, 4)][(i as usize).min(3)];
            let bullet = if i % 2 == 0 { "•" } else { "–" };
            level(
                i,
                &format!(
                    r#" marL="{}" indent="-{}" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1""#,
                    (i + 1) * STEP * EMU,
                    STEP * EMU
                ),
                &format!(
                    r#"<a:lnSpc><a:spcPct val="100000"/></a:lnSpc><a:spcBef><a:spcPts val="{before}00"/></a:spcBef><a:buClr><a:schemeClr val="accent1"/></a:buClr><a:buFont typeface="Arial" panose="020B0604020202020204"/><a:buChar char="{bullet}"/>"#
                ),
                size,
                "",
                r#"<a:schemeClr val="tx1"/>"#,
            )
        })
        .collect()
}

/// all_levels is the prompt of the master's text: one paragraph a level.
fn all_levels() -> String {
    // The prompt of a content placeholder is the same five paragraphs.
    let shape = sp(&Ph::new("", 0, "", None), "");
    let from = shape.find("<a:p>").unwrap_or_default();
    let to = shape.find("</p:txBody>").unwrap_or(shape.len());
    shape[from..to].to_string()
}

/// notes_master_xml returns the notes master: the slide's picture above
/// the notes, on a portrait page of 540 x 720 pt.
fn notes_master_xml(size: Size) -> String {
    // The picture keeps the slide's proportions inside 420 x 250 pt.
    let (w, h) = match size {
        Size::Wide => (420, 236),
        Size::Standard => (328, 246),
    };
    let picture = format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{ID}" name="Slide Image Placeholder {ID}"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg" idx="2"/></p:nvPr></p:nvSpPr><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln w="9525"><a:solidFill><a:schemeClr val="tx2"/></a:solidFill></a:ln></p:spPr></p:sp>"#,
        xfrm([(540 - w) / 2, 60, w, h])
    );
    let small =
        |align: &str| format!(r#"<a:lvl1pPr algn="{align}"><a:defRPr sz="1000"/></a:lvl1pPr>"#);
    let shapes = [
        sp(
            &Ph::new("hdr", 0, "Header Placeholder", [54, 24, 200, 20])
                .size("quarter")
                .list(small("l")),
            EMPTY,
        ),
        sp(
            &Ph::new("dt", 1, "Date Placeholder", [286, 24, 200, 20]).list(small("r")),
            "",
        ),
        picture,
        sp(
            &Ph::new("body", 3, "Notes Placeholder", [54, 324, 432, 336])
                .size("quarter")
                .body(r#"<a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/>"#),
            &all_levels(),
        ),
        sp(
            &Ph::new("ftr", 4, "Footer Placeholder", [54, 676, 200, 20])
                .size("quarter")
                .list(small("l")),
            "",
        ),
        sp(
            &Ph::new("sldNum", 5, "Slide Number Placeholder", [286, 676, 200, 20])
                .size("quarter")
                .list(small("r")),
            NUMBER_FIELD,
        ),
    ];
    let style: String = (0..9)
        .map(|i| {
            level(
                i,
                &format!(r#" marL="{}" algn="l""#, i * 18 * EMU),
                r#"<a:spcBef><a:spcPts val="400"/></a:spcBef>"#,
                12,
                "",
                r#"<a:schemeClr val="tx1"/>"#,
            )
        })
        .collect();
    format!(
        "{DECL}<p:notesMaster {}><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>{}</p:cSld>{COLOR_MAP}<p:notesStyle>{style}</p:notesStyle></p:notesMaster>\n",
        namespaces(),
        tree(&shapes)
    )
}

/// EMPTY is one empty paragraph.
const EMPTY: &str = r#"<a:p><a:endParaRPr lang="en-US"/></a:p>"#;
