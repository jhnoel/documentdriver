use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// slideSchemeColors are the scheme colour names a slide colour may take:
/// a:ST_SchemeColorVal from the generated schema tables, without phClr.
pub(crate) fn slide_scheme_colors() -> Vec<String> {
    todo!()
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
// PORT: the Go variable Claims (registry.go:50); use a LazyLock or thread_local if building it per call costs.
pub fn claims() -> Vec<Rc<Claim>> {
    todo!()
}
