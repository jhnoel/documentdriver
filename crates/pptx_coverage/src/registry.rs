use crate::*;
use std::sync::LazyLock;

/// slideSchemeColors are the scheme colour names a slide colour may take:
/// a:ST_SchemeColorVal from the generated schema tables, without phClr.
pub(crate) fn slide_scheme_colors() -> Vec<String> {
    pptx_ops_edit::enum_("a:ST_SchemeColorVal")
        .into_iter()
        .filter(|v| v != "phClr")
        .collect()
}

/// Builds the patterns of a claim, each a sum of fragments.
macro_rules! paths {
    ($($first:tt $(+ $more:tt)*),* $(,)?) => { vec![$([$first $(, $more)*].concat()),*] };
}

/// Path fragments used by the registry.
pub(crate) const COLORS: &str = "{a:srgbClr,a:schemeClr,a:sysClr,a:prstClr,a:hslClr,a:scrgbClr}";

/// spPrOwners are the objects with p:spPr.
pub(crate) const SP_PR_OWNERS: &str = "{p:sp,p:cxnSp,p:pic}";

/// nvProps are the objects' non-visual property elements.
pub(crate) const NV_PROPS: &str = "{p:sp/p:nvSpPr,p:cxnSp/p:nvCxnSpPr,p:grpSp/p:nvGrpSpPr,p:pic/p:nvPicPr,p:graphicFrame/p:nvGraphicFramePr}";

/// colorBodies are the factored colour types.
pub(crate) const COLOR_BODIES: &str = "{(a:CT_SRgbColor),(a:CT_SchemeColor),(a:CT_SystemColor),(a:CT_PresetColor),(a:CT_HslColor),(a:CT_ScRgbColor)}";

/// levels are a list style's level elements.
pub(crate) const LEVELS: &str = "(a:CT_TextListStyle)/{a:defPPr,a:lvl1pPr,a:lvl2pPr,a:lvl3pPr,a:lvl4pPr,a:lvl5pPr,a:lvl6pPr,a:lvl7pPr,a:lvl8pPr,a:lvl9pPr}";

/// slots are a colour scheme's slots.
pub(crate) const SLOTS: &str = "{a:dk1,a:lt1,a:dk2,a:lt2,a:accent1,a:accent2,a:accent3,a:accent4,a:accent5,a:accent6,a:hlink,a:folHlink}";

/// runProps are the character properties the HTML of a run shows.
pub(crate) const RUN_PROPS: &str = "p:sp/p:txBody/a:p/{a:r,a:fld}/a:rPr";

/// paraProps are a paragraph's properties.
pub(crate) const PARA_PROPS: &str = "p:sp/p:txBody/a:p/a:pPr";

/// bodyAttrs are the a:bodyPr attributes the body codec reads and
/// writes (derive.BodyAttrs).
pub(crate) const BODY_ATTRS: &str = "p:sp/p:txBody/a:bodyPr/@{lIns,tIns,rIns,bIns,anchor,wrap,vert,rot,numCol,spcCol,rtlCol,anchorCtr,upright,vertOverflow,horzOverflow,compatLnSpc,spcFirstLastPara,fromWordArt,forceAA}";

/// autofit is a:bodyPr's autofit choice.
pub(crate) const AUTOFIT: &str = "p:sp/p:txBody/a:bodyPr/{a:noAutofit,a:normAutofit,a:spAutoFit}";

/// textParaPaths are the paragraph properties the HTML of a paragraph
/// shows beyond alignment, level and bullet choice.
pub(crate) const TEXT_PARA_PATHS: &str = "p:sp/p:txBody/a:p/a:pPr/{@marL,@marR,@indent,@defTabSz,@rtl,a:lnSpc,a:spcBef,a:spcAft,a:buClrTx,a:buClr,a:buSzTx,a:buSzPct,a:buSzPts,a:buFontTx,a:buFont,a:tabLst}";

/// Claims is the registry: what each reader and codec honours, checked
/// against behaviour by this package's tests (see Claim). Order matters
/// within a dimension: the first matching claim decides.
pub static CLAIMS: LazyLock<Vec<Claim>> = LazyLock::new(|| {
    vec![
        // --- Read: the read model (internal/pptx/model) and the derive calls it
        // shares with the codecs. ---
        Claim {
            by: "model.object (cNvPr, derive.ReadPh)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                NV_PROPS,
                NV_PROPS + "/p:cNvPr",
                NV_PROPS + "/p:cNvPr/@{id,name,hidden,descr,title}",
                "p:sp/p:nvSpPr/p:cNvSpPr",
                "p:sp/p:nvSpPr/p:cNvSpPr/@txBox",
                NV_PROPS + "/p:nvPr",
                NV_PROPS + "/p:nvPr/p:ph",
                NV_PROPS + "/p:nvPr/p:ph/@{type,idx}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "derive.ReadTransform (transform codec's read half)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                SP_PR_OWNERS + "/p:spPr",
                SP_PR_OWNERS + "/p:spPr/a:xfrm/**",
                "p:grpSp/p:grpSpPr",
                "p:grpSp/p:grpSpPr/a:xfrm/**",
                "p:graphicFrame/p:xfrm/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "derive.ReadGeom (geometry codec's read half)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![SP_PR_OWNERS + "/p:spPr/a:prstGeom/**",],
            ..Claim::default()
        },
        Claim {
            by: "model.geometry, derive.CustomPaths and ShowCustom",
            dim: READ,
            status: OMITTED_WITH_REASON,
            paths: paths![SP_PR_OWNERS + "/p:spPr/a:custGeom/a:pathLst/a:path/a:arcTo",],
            note: "arcTo omits the path (geom.path): the SVG subset has no counterpart (design: Paths)",
            ..Claim::default()
        },
        Claim {
            by: "model.geometry, derive.CustomPaths and ShowCustom",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                SP_PR_OWNERS + "/p:spPr/a:custGeom",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/a:pathLst",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/a:pathLst/a:path",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/a:pathLst/a:path/@{w,h,fill,stroke}",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/{a:avLst,a:gdLst}",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/{a:avLst,a:gdLst}/a:gd",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/{a:avLst,a:gdLst}/a:gd/@{name,fmla}",
                SP_PR_OWNERS
                    + "/p:spPr/a:custGeom/a:pathLst/a:path/{a:moveTo,a:lnTo,a:cubicBezTo,a:quadBezTo,a:close}/**",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/a:ahLst/**",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/a:cxnLst/**",
                SP_PR_OWNERS + "/p:spPr/a:custGeom/a:rect/**",
            ],
            note: "path shows the paths (an array with fill and stroke modes when there are several or they differ from the defaults); --detail full shows custom (av, gd, ah as written; cxn and rect with literal coordinates scaled like the path)",
            ..Claim::default()
        },
        Claim {
            by: "derive.ColorCtx.ReadFill (fill codec's read half)",
            dim: READ,
            status: OMITTED_WITH_REASON,
            paths: paths![
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/a:grpFill",
                "p:cxnSp/p:spPr/a:grpFill",
            ],
            note: "a:grpFill without a derived enclosing group fill (a connector's fill is read from its own spPr only)",
            ..Claim::default()
        },
        Claim {
            by: "derive.ColorCtx.ReadFill (fill codec's read half)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/{a:noFill,a:solidFill,a:gradFill,a:blipFill,a:pattFill}",
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/a:solidFill/" + COLORS,
                "p:cxnSp/p:spPr/{a:noFill,a:solidFill,a:gradFill,a:blipFill,a:pattFill}",
                "p:cxnSp/p:spPr/a:solidFill/" + COLORS,
            ],
            note: "a connector's own fill only: connector paths are never filled, so a style's fill reference shows nothing",
            ..Claim::default()
        },
        Claim {
            by: "derive.ColorCtx.ReadFill (raw fills)",
            dim: READ,
            status: PRESERVED_RAW,
            paths: paths![
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr,p:cxnSp/p:spPr}/a:blipFill/**",
                "(a:CT_GradientFillProperties)/**",
                "(a:CT_PatternFillProperties)/**",
            ],
            note: "gradient, pattern and picture fills are shown by type, with their XML in --detail full",
            ..Claim::default()
        },
        Claim {
            by: "derive.ColorCtx.ReadLine (line codec's read half)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                SP_PR_OWNERS + "/p:spPr/a:ln",
                SP_PR_OWNERS + "/p:spPr/a:ln/@{w,cap}",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:noFill,a:solidFill,a:gradFill,a:pattFill}",
                SP_PR_OWNERS + "/p:spPr/a:ln/a:solidFill/" + COLORS,
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:prstDash,a:prstDash/@val,a:custDash}",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:headEnd,a:tailEnd}",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:headEnd,a:tailEnd}/@{type,w,len}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "style references (derive.ObjectStyle, StyleEntry)",
            dim: READ,
            status: OMITTED_WITH_REASON,
            paths: paths![
                "p:sp/p:style/{a:fillRef,a:lnRef}/a:sysClr",
                "{p:cxnSp,p:pic}/p:style/a:lnRef/a:sysClr",
            ],
            note: "a system colour without lastClr as a style's placeholder colour: the hex is omitted",
            ..Claim::default()
        },
        Claim {
            by: "style references (derive.ObjectStyle, StyleEntry)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:sp/p:style",
                "p:sp/p:style/{a:fillRef,a:lnRef,a:fontRef}",
                "p:sp/p:style/{a:fillRef,a:lnRef,a:fontRef}/@idx",
                "p:sp/p:style/{a:fillRef,a:lnRef,a:fontRef}/" + COLORS,
                "{p:cxnSp,p:pic}/p:style",
                "{p:cxnSp,p:pic}/p:style/a:lnRef",
                "{p:cxnSp,p:pic}/p:style/a:lnRef/@idx",
                "{p:cxnSp,p:pic}/p:style/a:lnRef/" + COLORS,
            ],
            ..Claim::default()
        },
        Claim {
            by: "model.connector (glue)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:cxnSp/p:nvCxnSpPr/p:cNvCxnSpPr",
                "p:cxnSp/p:nvCxnSpPr/p:cNvCxnSpPr/{a:stCxn,a:endCxn}",
                "p:cxnSp/p:nvCxnSpPr/p:cNvCxnSpPr/{a:stCxn,a:endCxn}/@{id,idx}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "model.picture",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:pic/p:blipFill",
                "p:pic/p:blipFill/a:blip",
                "(a:CT_Blip)/@r:embed",
            ],
            ..Claim::default()
        },
        Claim {
            by: "model.picture (derive.ReadPicFill, ReadPicLocks, SVGBlip: crop, fit, fillRect, locks, svg)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:pic/p:blipFill/a:srcRect",
                "p:pic/p:blipFill/a:srcRect/@{l,t,r,b}",
                "p:pic/p:blipFill/{a:stretch,a:tile}",
                "p:pic/p:blipFill/a:stretch/a:fillRect",
                "p:pic/p:blipFill/a:stretch/a:fillRect/@{l,t,r,b}",
                "p:pic/p:nvPicPr/p:cNvPicPr",
                "p:pic/p:nvPicPr/p:cNvPicPr/a:picLocks",
                "p:pic/p:nvPicPr/p:cNvPicPr/a:picLocks/@*",
                "(a:CT_Blip)/a:extLst",
                "(a:CT_Blip)/a:extLst/a:ext",
                "(a:CT_Blip)/a:extLst/a:ext/@uri",
            ],
            note: "the SVG extension ({96DAC541-...}, asvg:svgBlip) is shown as svg; other blip extensions are carried unshown. A tiled fill shows as fit tile, its parameters are not shown",
            ..Claim::default()
        },
        Claim {
            by: "model.text (HTML)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:sp/p:txBody",
                "p:sp/p:txBody/a:p",
                "p:sp/p:txBody/a:p/a:pPr",
                "p:sp/p:txBody/a:p/a:pPr/@{algn,lvl}",
                "p:sp/p:txBody/a:p/a:pPr/{a:buNone,a:buChar,a:buChar/@char,a:buAutoNum,a:buAutoNum/@type,a:buBlip}",
                "p:sp/p:txBody/a:p/{a:r,a:fld,a:br}",
                "p:sp/p:txBody/a:p/{a:r,a:fld}/a:t",
                RUN_PROPS,
                RUN_PROPS + "/@{b,i,u,sz}",
                RUN_PROPS + "/{a:noFill,a:solidFill,a:gradFill,a:blipFill,a:pattFill,a:grpFill}",
                RUN_PROPS + "/a:solidFill/" + COLORS,
                RUN_PROPS + "/a:latin",
                RUN_PROPS + "/a:latin/@typeface",
            ],
            ..Claim::default()
        },
        Claim {
            by: "model.text (HTML: paragraph spacing, margins, indents, tabs, bullet font, size and colour; run strike, baseline, caps, spacing, highlight, language, hyperlinks)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                TEXT_PARA_PATHS,
                PARA_PROPS + "/{a:lnSpc,a:spcBef,a:spcAft}/{a:spcPct,a:spcPts}",
                PARA_PROPS + "/{a:lnSpc,a:spcBef,a:spcAft}/{a:spcPct,a:spcPts}/@val",
                PARA_PROPS + "/a:buClr/" + COLORS,
                PARA_PROPS + "/{a:buSzPct,a:buSzPts}/@val",
                PARA_PROPS + "/a:buFont/@typeface",
                PARA_PROPS + "/a:buAutoNum/@startAt",
                PARA_PROPS + "/a:tabLst/a:tab",
                PARA_PROPS + "/a:tabLst/a:tab/@pos",
                RUN_PROPS + "/@{strike,baseline,cap,spc}",
                RUN_PROPS + "/@lang",
                RUN_PROPS + "/a:highlight",
                RUN_PROPS + "/a:highlight/" + COLORS,
                RUN_PROPS + "/a:hlinkClick",
                RUN_PROPS + "/a:hlinkClick/@{r:id,action,tooltip}",
            ],
            note: "a tab stop shows only with its position; links show their target as href; one of another kind than a plan may write (an action, a file, a part) as href=\"#\" with data-href",
            ..Claim::default()
        },
        Claim {
            by: "model.text (body properties)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:sp/p:txBody/a:bodyPr",
                BODY_ATTRS,
                AUTOFIT,
                "p:sp/p:txBody/a:bodyPr/a:normAutofit/@{fontScale,lnSpcReduction}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "model.levelProps (inherited text defaults)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:sp/p:txBody/a:lstStyle",
                "p:sldMaster/p:txStyles",
                "p:sldMaster/p:txStyles/{p:titleStyle,p:bodyStyle,p:otherStyle}",
                "p:presentation/p:defaultTextStyle",
                LEVELS,
                LEVELS + "/@algn",
                LEVELS
                    + "/{a:buNone,a:buChar,a:buChar/@char,a:buAutoNum,a:buAutoNum/@type,a:buBlip}",
                LEVELS + "/a:defRPr",
                LEVELS + "/a:defRPr/@{b,i,u,sz}",
                LEVELS + "/a:defRPr/a:solidFill",
                LEVELS + "/a:defRPr/a:solidFill/" + COLORS,
                LEVELS + "/a:defRPr/a:latin",
                LEVELS + "/a:defRPr/a:latin/@typeface",
            ],
            ..Claim::default()
        },
        Claim {
            by: "derive.ParseColor and Scheme.Resolve",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![COLOR_BODIES + "/**",],
            note: "every modifier is shown and applied (LibreOffice's arithmetic) for the displayed hex",
            ..Claim::default()
        },
        Claim {
            by: "derive.SlideColorCtx (colour maps)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:sld/p:clrMapOvr",
                "p:sld/p:clrMapOvr/a:overrideClrMapping",
                "p:sld/p:clrMapOvr/a:overrideClrMapping/@*",
                "p:sldLayout/p:clrMapOvr",
                "p:sldLayout/p:clrMapOvr/a:overrideClrMapping",
                "p:sldLayout/p:clrMapOvr/a:overrideClrMapping/@*",
                "p:sldMaster/p:clrMap",
                "p:sldMaster/p:clrMap/@*",
            ],
            ..Claim::default()
        },
        Claim {
            by: "theme (derive.ParseScheme, model.loadContext fonts, style matrix)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "a:theme/a:themeElements/a:clrScheme",
                "a:theme/a:themeElements/a:clrScheme/" + SLOTS,
                "a:theme/a:themeElements/a:clrScheme/" + SLOTS + "/" + COLORS,
                "a:theme/a:themeElements/a:fontScheme",
                "a:theme/a:themeElements/a:fontScheme/{a:majorFont,a:minorFont}",
                "a:theme/a:themeElements/a:fontScheme/{a:majorFont,a:minorFont}/{a:latin,a:ea,a:cs}",
                "a:theme/a:themeElements/a:fontScheme/{a:majorFont,a:minorFont}/{a:latin,a:ea,a:cs}/@typeface",
                "a:theme/a:themeElements/a:fmtScheme",
                "a:theme/a:themeElements/a:fmtScheme/{a:fillStyleLst,a:lnStyleLst}",
                "a:theme/a:themeElements/a:fmtScheme/a:fillStyleLst/{a:noFill,a:solidFill,a:gradFill,a:blipFill,a:pattFill,a:grpFill}",
                "a:theme/a:themeElements/a:fmtScheme/a:fillStyleLst/a:solidFill/" + COLORS,
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln",
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln/@{w,cap}",
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln/{a:noFill,a:solidFill,a:gradFill,a:pattFill}",
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln/a:solidFill/" + COLORS,
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln/{a:prstDash,a:prstDash/@val,a:custDash}",
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln/{a:headEnd,a:tailEnd}",
                "a:theme/a:themeElements/a:fmtScheme/a:lnStyleLst/a:ln/{a:headEnd,a:tailEnd}/@{type,w,len}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "theme (raw fills of the style matrix)",
            dim: READ,
            status: PRESERVED_RAW,
            paths: paths!["a:theme/a:themeElements/a:fmtScheme/a:fillStyleLst/a:blipFill/**",],
            ..Claim::default()
        },
        Claim {
            by: "model.Deck (slide size), model.ReadSlide (shape tree)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:presentation/p:sldSz",
                "p:presentation/p:sldSz/@{cx,cy}",
                "p:sld/p:cSld",
                "p:sld/p:cSld/p:spTree",
            ],
            ..Claim::default()
        },
        Claim {
            by: "model.object (graphic frame type)",
            dim: READ,
            status: READ_MODELLED,
            paths: paths![
                "p:graphicFrame/a:graphic",
                "p:graphicFrame/a:graphic/a:graphicData",
            ],
            ..Claim::default()
        },
        Claim {
            by: "view (raw XML of other objects)",
            dim: READ,
            status: PRESERVED_RAW,
            paths: paths!["p:graphicFrame/**", "p:contentPart/**",],
            note: "graphic frames and content parts are shown with their exact XML in --detail full",
            ..Claim::default()
        },
        // Design non-goals (docs/design.md, Non-goals and Hard cases).
        Claim {
            by: "design: effects and 3D are preserved, raw XML only",
            dim: READ,
            status: NON_GOAL,
            paths: paths![
                "**/{a:effectLst,a:effectDag,a:scene3d,a:sp3d,a:effectRef}",
                "**/a:effectRef/**",
                "(a:CT_EffectList)/**",
                "(a:CT_EffectContainer)/**",
                "(a:CT_Scene3D)/**",
                "(a:CT_Shape3D)/**",
                "a:theme/a:themeElements/a:fmtScheme/a:effectStyleLst/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "design: animations and transitions",
            dim: READ,
            status: NON_GOAL,
            paths: paths!["p:sld/{p:transition,p:timing}",],
            ..Claim::default()
        },
        // Facets: per-value capabilities of enumerated attributes.
        Claim {
            by: "derive.PresetSites (the connection-site table)",
            facet: "sites",
            has: Some(pptx_derive::has_site_table),
            paths: paths!["{p:sp,p:pic}/p:spPr/a:prstGeom/@prst",],
            note: "connection sites are derived for these presets",
            ..Claim::default()
        },
        Claim {
            by: "derive.ConnectorGeom (tabulated connector paths)",
            facet: "endpoints",
            has: Some(pptx_derive::is_connector_preset),
            paths: paths!["{p:sp,p:cxnSp}/p:spPr/a:prstGeom/@prst",],
            note: "from/to endpoints are derived for these presets",
            ..Claim::default()
        },
        Claim {
            by: "plan compile (internal/pptx/ops/validate.go, text grammar) against edit's generated schema tables",
            facet: "validated",
            paths: paths![
                "p:sp/p:txBody/a:p/a:pPr/@algn",
                "p:sp/p:txBody/a:p/a:pPr/a:buAutoNum/@type",
                "p:sp/p:txBody/a:p/a:r/a:rPr/@u",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:prstGeom/@prst",
                SP_PR_OWNERS + "/p:spPr/a:ln/@cap",
                SP_PR_OWNERS + "/p:spPr/a:ln/a:prstDash/@val",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:headEnd,a:tailEnd}/@{type,w,len}",
                "{(a:CT_SchemeColor),(a:CT_SystemColor),(a:CT_PresetColor)}/@val",
                "p:sp/p:txBody/a:bodyPr/@{anchor,wrap,vert,vertOverflow,horzOverflow}",
                "p:sp/p:txBody/a:p/a:r/a:rPr/@{strike,cap}",
                "p:sp/p:txBody/a:p/a:pPr/a:tabLst/a:tab/@algn",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path/@fill",
            ],
            note: "a value outside the schema type fails the plan at compile, naming the field, the value and valid ones; the codecs check again before writing",
            ..Claim::default()
        },
        // --- Write: the property codecs (internal/pptx/ops/prop) and the text
        // builder (internal/pptx/ops/text) behind object.set, object.add and
        // text.set. Each path is set by a plan and must read back; written
        // back as shown, it must change nothing. ---
        Claim {
            by: "prop.Transform (box, rot, flipH, flipV); prop.Endpoints for connectors",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:xfrm",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:xfrm/{a:off,a:ext}",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:xfrm/{a:off/@x,a:off/@y,a:ext/@cx,a:ext/@cy,@rot,@flipH,@flipV}",
                "p:grpSp/p:grpSpPr/a:xfrm/{a:off/@x,a:off/@y,a:ext/@cx,a:ext/@cy,@rot,@flipH,@flipV}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Geometry (geom, adj)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:prstGeom",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:prstGeom/@prst",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:prstGeom/a:avLst",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:prstGeom/a:avLst/a:gd",
                "{p:sp,p:pic,p:cxnSp}/p:spPr/a:prstGeom/a:avLst/a:gd/@{name,fmla}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Path (path on object.set and object.add; a new custGeom gets empty avLst, gdLst, ahLst, cxnLst and the rect l t r b)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp,p:pic}/p:spPr/a:custGeom",
                "{p:sp,p:pic}/p:spPr/a:custGeom/{a:avLst,a:gdLst,a:ahLst,a:pathLst}",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path/@{w,h,stroke}",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path/{a:moveTo,a:lnTo,a:cubicBezTo,a:quadBezTo,a:close}",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path/{a:moveTo,a:lnTo,a:cubicBezTo,a:quadBezTo}/a:pt",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path/{a:moveTo,a:lnTo,a:cubicBezTo,a:quadBezTo}/a:pt/@{x,y}",
            ],
            note: "connectors are drawn by their preset: a path is refused",
            ..Claim::default()
        },
        Claim {
            by: "prop.Path (fill modes)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths!["{p:sp,p:pic}/p:spPr/a:custGeom/a:pathLst/a:path/@fill",],
            values: Some(vec![
                "none".to_string(),
                "lighten".to_string(),
                "lightenLess".to_string(),
                "darken".to_string(),
                "darkenLess".to_string(),
            ]),
            note: "norm, the default, is written as no attribute",
            ..Claim::default()
        },
        Claim {
            by: "prop.Custom (custom: cxn sites and the text rectangle)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:cxnLst/**",
                "{p:sp,p:pic}/p:spPr/a:custGeom/a:rect/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Fill, prop.Line, prop.Transform carry arcs; a path write replaces them (design: arcs are outside the path subset)",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["p:sp/p:spPr/a:custGeom/a:pathLst/a:path/a:arcTo/**",],
            ..Claim::default()
        },
        Claim {
            by: "design: arcs are excluded from the path subset (DrawingML arcTo has other semantics)",
            dim: WRITE,
            status: NON_GOAL,
            paths: paths![SP_PR_OWNERS + "/p:spPr/a:custGeom/a:pathLst/a:path/a:arcTo/**",],
            ..Claim::default()
        },
        Claim {
            by: "prop.Path and prop.Custom carry (formula guides and handles are read-only; extrusionOk is kept)",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["{p:sp,p:pic}/p:spPr/a:custGeom/**",],
            ..Claim::default()
        },
        Claim {
            by: "prop.Name",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp/p:nvSpPr,p:cxnSp/p:nvCxnSpPr,p:grpSp/p:nvGrpSpPr,p:pic/p:nvPicPr}/p:cNvPr/@name",
            ],
            note: "graphic frames are read-only (design: Objects)",
            ..Claim::default()
        },
        Claim {
            by: "prop.CNvPrText, prop.Hidden, prop.TxBox (descr, title, hidden, txBox)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp/p:nvSpPr,p:cxnSp/p:nvCxnSpPr,p:grpSp/p:nvGrpSpPr,p:pic/p:nvPicPr}/p:cNvPr/@{descr,title,hidden}",
                "p:sp/p:nvSpPr/p:cNvSpPr/@txBox",
            ],
            note: "graphic frames are read-only (design: Objects); txBox is a shape's",
            ..Claim::default()
        },
        Claim {
            by: "prop.Fill (scheme colour names)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths!["(a:CT_SchemeColor)/@val",],
            values: Some(slide_scheme_colors()),
            note: "phClr, the placeholder colour of theme style matrices, is refused on slides",
            ..Claim::default()
        },
        Claim {
            by: "prop.Fill",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/{a:noFill,a:solidFill}",
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/a:solidFill/" + COLORS,
                "{(a:CT_SRgbColor),(a:CT_SystemColor),(a:CT_PresetColor)}/@val",
                "(a:CT_SystemColor)/@lastClr",
                "(a:CT_HslColor)/@{hue,sat,lum}",
                "(a:CT_ScRgbColor)/@{r,g,b}",
                COLOR_BODIES + "/*",
                COLOR_BODIES + "/*/@val",
            ],
            note: "all six colour types, with modifiers; a system colour's lastClr is the displayed hex given without modifiers, or the one it already has",
            ..Claim::default()
        },
        Claim {
            by: "prop.Fill (connectors: none only)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths!["p:cxnSp/p:spPr/a:noFill",],
            note: "a connector's fill is never drawn (design: connectors have no fill); the a:noFill PowerPoint writes is settable",
            ..Claim::default()
        },
        Claim {
            by: "prop.Line",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                SP_PR_OWNERS + "/p:spPr/a:ln",
                SP_PR_OWNERS + "/p:spPr/a:ln/@{w,cap}",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:noFill,a:solidFill}",
                SP_PR_OWNERS + "/p:spPr/a:ln/a:solidFill/" + COLORS,
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:prstDash,a:prstDash/@val}",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:headEnd,a:tailEnd}",
                SP_PR_OWNERS + "/p:spPr/a:ln/{a:headEnd,a:tailEnd}/@{type,w,len}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Glue (start, end)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "p:cxnSp/p:nvCxnSpPr/p:cNvCxnSpPr/{a:stCxn,a:endCxn}",
                "p:cxnSp/p:nvCxnSpPr/p:cNvCxnSpPr/{a:stCxn,a:endCxn}/@{id,idx}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Image (image on object.set and object.add; media part and relationship by ops)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths!["p:pic/p:blipFill", "p:pic/p:blipFill/a:blip",],
            ..Claim::default()
        },
        Claim {
            by: "prop.PicFill (crop, fit, fillRect on object.set and object.add)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "p:pic/p:blipFill/a:srcRect",
                "p:pic/p:blipFill/a:srcRect/@{l,t,r,b}",
                "p:pic/p:blipFill/a:stretch",
                "p:pic/p:blipFill/a:stretch/a:fillRect",
                "p:pic/p:blipFill/a:stretch/a:fillRect/@{l,t,r,b}",
            ],
            note: "fit can become stretch; a tile is writable back unchanged only",
            ..Claim::default()
        },
        Claim {
            by: "prop.Locks (locks on object.set and object.add)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "p:pic/p:nvPicPr/p:cNvPicPr/a:picLocks",
                "p:pic/p:nvPicPr/p:cNvPicPr/a:picLocks/@{noGrp,noSelect,noRot,noChangeAspect,noMove,noResize,noEditPoints,noAdjustHandles,noChangeArrowheads,noChangeShapeType,noCrop}",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Body (text_block: valign, wrap, insets, autofit, vert, columns and flags on object.set and object.add)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                BODY_ATTRS,
                AUTOFIT,
                "p:sp/p:txBody/a:bodyPr/a:normAutofit/@{fontScale,lnSpcReduction}",
            ],
            note: "a new a:normAutofit holds only the scales a plan gives: PowerPoint applies the stored scale and does not recompute it on open",
            ..Claim::default()
        },
        Claim {
            by: "text.Set (text.set, html on object.set and object.add)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                "p:sp/p:txBody",
                "p:sp/p:txBody/a:bodyPr",
                "p:sp/p:txBody/a:p",
                "p:sp/p:txBody/a:p/a:pPr",
                "p:sp/p:txBody/a:p/a:pPr/@{algn,lvl}",
                "p:sp/p:txBody/a:p/a:pPr/{a:buNone,a:buChar,a:buChar/@char,a:buAutoNum,a:buAutoNum/@type}",
                "p:sp/p:txBody/a:p/{a:r,a:br}",
                "p:sp/p:txBody/a:p/a:r/a:t",
                "p:sp/p:txBody/a:p/a:r/a:rPr",
                "p:sp/p:txBody/a:p/a:r/a:rPr/@{b,i,u,sz}",
                "p:sp/p:txBody/a:p/a:r/a:rPr/{a:noFill,a:solidFill}",
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:solidFill/" + COLORS,
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:latin",
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:latin/@typeface",
            ],
            ..Claim::default()
        },
        Claim {
            by: "text.Set (paragraph spacing, margins, indents, tabs, bullet font, size, colour and start; run strike, baseline, caps, spacing, highlight, language, hyperlinks)",
            dim: WRITE,
            status: ROUND_TRIP_LAW,
            paths: paths![
                TEXT_PARA_PATHS,
                PARA_PROPS + "/{a:lnSpc,a:spcBef,a:spcAft}/{a:spcPct,a:spcPts}",
                PARA_PROPS + "/{a:lnSpc,a:spcBef,a:spcAft}/{a:spcPct,a:spcPts}/@val",
                PARA_PROPS + "/a:buClr/" + COLORS,
                PARA_PROPS + "/{a:buSzPct,a:buSzPts}/@val",
                PARA_PROPS + "/a:buFont/@typeface",
                PARA_PROPS + "/a:buAutoNum/@startAt",
                PARA_PROPS + "/a:tabLst/a:tab",
                PARA_PROPS + "/a:tabLst/a:tab/@{pos,algn}",
                "p:sp/p:txBody/a:p/a:r/a:rPr/@{strike,baseline,cap,spc,lang}",
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:highlight",
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:highlight/" + COLORS,
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:hlinkClick",
                "p:sp/p:txBody/a:p/a:r/a:rPr/a:hlinkClick/@{r:id,tooltip}",
            ],
            note: "a hyperlink's relationship is an external hyperlink of the slide, reused when one has the same target, else added with the next free id; a link's relationship is removed when nothing refers to it any more",
            ..Claim::default()
        },
        // Carried: what a codec that rewrites an element keeps of the rest of
        // it, checked by running the rewrite with the path set.
        Claim {
            by: "text.Set carries (pPr, rPr, fields, breaks, endParaRPr of an edited paragraph)",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["p:sp/p:txBody/a:p/**",],
            ..Claim::default()
        },
        Claim {
            by: "prop.Line carries",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths![SP_PR_OWNERS + "/p:spPr/a:ln/**"],
            ..Claim::default()
        },
        Claim {
            by: "prop.Body carries (the rest of a:bodyPr)",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["p:sp/p:txBody/a:bodyPr/**"],
            ..Claim::default()
        },
        Claim {
            by: "prop.Geometry carries",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["{p:sp,p:pic}/p:spPr/a:prstGeom/**"],
            ..Claim::default()
        },
        Claim {
            by: "prop.Transform carries",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths![
                "{p:sp,p:pic}/p:spPr/a:xfrm/**",
                "p:grpSp/p:grpSpPr/a:xfrm/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "design: identity",
            dim: WRITE,
            status: NON_GOAL,
            paths: paths![NV_PROPS + "/p:cNvPr/@id"],
            note: "ids are never renumbered (design: Identity); new objects and duplicates get new ones",
            ..Claim::default()
        },
        Claim {
            by: "prop.Name carries",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths![
                "{p:sp/p:nvSpPr,p:cxnSp/p:nvCxnSpPr,p:grpSp/p:nvGrpSpPr,p:pic/p:nvPicPr}/p:cNvPr/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Glue carries",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["p:cxnSp/p:nvCxnSpPr/p:cNvCxnSpPr/**"],
            ..Claim::default()
        },
        Claim {
            by: "design: gradient, pattern and picture fills are preserved, raw XML only",
            dim: WRITE,
            status: NON_GOAL,
            paths: paths![
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/{a:gradFill,a:blipFill,a:pattFill}/**",
                "(a:CT_GradientFillProperties)/**",
                "(a:CT_PatternFillProperties)/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "prop.Fill carries (everything in spPr but the fill choice)",
            dim: WRITE,
            status: PRESERVED_RAW,
            paths: paths!["p:sp/p:spPr/**", "p:grpSp/p:grpSpPr/**",],
            except: paths![
                "{p:sp/p:spPr,p:grpSp/p:grpSpPr}/{a:noFill,a:solidFill,a:gradFill,a:blipFill,a:pattFill,a:grpFill}/**"
            ],
            ..Claim::default()
        },
        Claim {
            by: "design: effects and 3D are preserved, raw XML only",
            dim: WRITE,
            status: NON_GOAL,
            paths: paths![
                "**/{a:effectLst,a:effectDag,a:scene3d,a:sp3d,a:effectRef}",
                "**/a:effectRef/**",
                "(a:CT_EffectList)/**",
                "(a:CT_EffectContainer)/**",
                "(a:CT_Scene3D)/**",
                "(a:CT_Shape3D)/**",
                "a:theme/a:themeElements/a:fmtScheme/a:effectStyleLst/**",
            ],
            ..Claim::default()
        },
        Claim {
            by: "design: SmartArt, charts, OLE and other graphic frames are read-only",
            dim: WRITE,
            status: NON_GOAL,
            paths: paths!["p:graphicFrame/**", "p:contentPart/**",],
            ..Claim::default()
        },
        Claim {
            by: "design: animations and transitions",
            dim: WRITE,
            status: NON_GOAL,
            paths: paths!["p:sld/{p:transition,p:timing}",],
            ..Claim::default()
        },
    ]
});
