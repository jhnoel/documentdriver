use crate::*;
use gostd::{Result, errorf, image::Rgba};

/// DefaultScale is the default resolution in pixels per point.
pub const DEFAULT_SCALE: f64 = render::DEFAULT_SCALE;

/// DefaultTimeout bounds each external process (soffice, rasteriser).
pub const DEFAULT_TIMEOUT: gostd::time::Duration = render::DEFAULT_TIMEOUT;

gostd::sentinel! {
    /// ErrNoSoffice is returned when LibreOffice cannot be found.
    pub fn err_no_soffice = "render: soffice (LibreOffice) not found; set PPTX_SOFFICE or add it to PATH"
}

/// ErrNoRasteriser is returned when no PDF rasteriser can be found.
pub fn err_no_rasteriser() -> gostd::Error {
    render::err_no_rasteriser()
}

/// impressFilter exports one PDF page per slide, in sldIdLst order, hidden
/// slides included.
pub(crate) const IMPRESS_FILTER: &str =
    r#"pdf:impress_pdf_Export:{"ExportHiddenSlides":{"type":"boolean","value":"true"}}"#;

/// Options, Mark, Overlay and KeyEntry forward to the shared renderer.
pub use render::{KeyEntry, Mark, Options, Overlay};

/// Draw paints the overlays onto img; it forwards to the shared renderer.
pub fn draw(
    img: &mut Rgba,
    slide_w: f64,
    slide_h: f64,
    marks: &[Mark],
    ov: Overlay,
) -> Vec<KeyEntry> {
    render::draw(img, slide_w, slide_h, marks, ov)
}

/// EncodePNG writes img as a PNG; it forwards to the shared renderer.
pub fn encode_png(w: &mut dyn std::io::Write, img: &Rgba) -> Result<()> {
    render::encode_png(w, img)
}

/// Result is one rendered slide.
///
/// (Go: `Result`)
#[derive(Clone)]
pub struct RenderResult {
    /// the slide, Scale pixels per point (rounded up by the rasteriser)
    pub image: Rgba,
    /// where the slide sits in the deck, and its size in points
    pub info: SlideInfo,
    /// requested pixels per point
    pub scale: f64,
}

/// Renderer converts decks with headless LibreOffice and caches the PDF of
/// each deck (by sha256 of its bytes) for the lifetime of the Renderer. It
/// is not safe for concurrent use. Call Close to remove the temporary files.
pub struct Renderer {
    pub renderer: render::Renderer,
}

impl std::ops::Deref for Renderer {
    type Target = render::Renderer;

    /// The shared renderer, whose methods a Renderer has.
    fn deref(&self) -> &render::Renderer {
        &self.renderer
    }
}

/// New returns a Renderer. It reads PPTX_SOFFICE for the soffice path and
/// passes it to the shared package. It fails if LibreOffice or a rasteriser
/// is missing, with ErrNoSoffice or ErrNoRasteriser.
pub fn new() -> Result<Renderer> {
    let path = std::env::var_os("PPTX_SOFFICE").unwrap_or_default();
    match render::new(&gostd::os::text(&path)) {
        Ok(renderer) => Ok(Renderer { renderer }),
        Err(err) if err.is(&render::err_no_soffice()) => Err(err_no_soffice()),
        Err(err) => Err(err),
    }
}

impl Renderer {
    /// Slide renders one slide of the deck at path. slide is a part name such as
    /// "slide3" or "/ppt/slides/slide3.xml". Hidden slides are exported too
    /// (LibreOffice is asked to include them), so the page is always the slide's
    /// position in sldIdLst.
    pub fn slide(&self, deck: &str, slide: &str, opt: Options) -> Result<RenderResult> {
        let scale = if opt.scale <= 0.0 {
            DEFAULT_SCALE
        } else {
            opt.scale
        };
        let timeout = if opt.timeout <= 0 {
            DEFAULT_TIMEOUT
        } else {
            opt.timeout
        };
        let pkg = opc::open(deck)?;
        let made = self.locate_and_draw(&pkg, deck, slide, scale, timeout);
        // The package was only read: closing it cannot lose anything.
        pkg.close().ok();
        made
    }

    /// Slide on the open package of the deck.
    fn locate_and_draw(
        &self,
        pkg: &std::rc::Rc<opc::Package>,
        deck: &str,
        slide: &str,
        scale: f64,
        timeout: gostd::time::Duration,
    ) -> Result<RenderResult> {
        let info = locate(pkg, slide)?;
        let pdf = self.convert(deck, "deck.pptx", IMPRESS_FILTER, timeout)?;
        let n = render::count_pages(&pdf);
        if n > 0 && n != info.count {
            return Err(errorf!(
                "render: LibreOffice exported {n} pages for a {}-slide deck ({} hidden); cannot map {slide} to a page",
                info.count,
                info.hiddens
            ));
        }
        let image = self.rasterise(&pdf, info.index + 1, 72.0 * scale, timeout)?;
        Ok(RenderResult { image, info, scale })
    }
}
