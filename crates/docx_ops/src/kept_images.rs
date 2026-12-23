use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// keptImages checks the src of the images an html sends back in a part
/// (ruling B41 and the lead's ruling on other srcs): read shows an image
/// as <img src="assets/iN.<ext>">, a name it gives the image within the
/// document (model.Assets), and an <img data-ref> keeps that image only
/// with that src. The name is resolved in the document only, never
/// opened as a file, and no other src (a data: or http: URL, a package
/// path, none) stands for it.
#[derive(Clone)]
pub(crate) struct KeptImages {
    pub(crate) env: Rc<Env>,
    pub(crate) part: String,
    /// of gives the src read shows for a placeholder's key
    /// (view.ImageSources), made at the first image checked.
    pub(crate) of: Option<Rc<dyn Fn(Node) -> Option<String>>>,
}

impl Env {
    /// keptImagesIn returns the image check of the html sent back in part.
    pub(crate) fn kept_images_in(self: &Rc<Self>, part: &str) -> KeptImages {
        KeptImages {
            env: self.clone(),
            part: part.to_string(),
            of: None,
        }
    }
}

impl KeptImages {
    /// check refuses atom a, a placeholder sent back for ph, when it is
    /// written as an <img> (or <image>) whose src is not the one read shows
    /// for ph's image, or ph is no image read shows as an <img>:
    /// invalid_operation at html, naming the src sent and read's. A
    /// placeholder written another way (a span) is not an image sent back
    /// and is not checked here.
    pub(crate) fn check(
        &mut self,
        a: &docx_html::Atom,
        ph: &docx_model::Placeholder,
    ) -> gostd::Result<()> {
        const RULE: &str = "an image is sent back with the src read gave it, a name the tool resolves in the document, never as a file or URL; to remove the image, leave it out of html and list its address in delete";
        let Some(object) = a
            .atom_object
            .as_ref()
            .filter(|o| a.kind == docx_html::AtomKind::AtomOpaque && o.image)
        else {
            return Ok(());
        };
        let of = self.of.get_or_insert_with(|| {
            docx_view::image_sources(
                &self.env.read_model(),
                self.part.strip_prefix('/').unwrap_or(&self.part),
            )
        });
        let (src, ref_) = (&object.src, &object.ref_);
        let msg = match ph.key.and_then(|key| of(key)) {
            Some(want) if *src == want => return Ok(()),
            Some(want) if src.is_empty() => format!(
                r#"<img data-ref="{ref_}"> has no src, and read shows that image as src="{want}": {RULE}"#
            ),
            Some(want) => format!(
                r#"<img src="{src}"> is not the image at {ref_}, which read shows as src="{want}": {RULE}"#
            ),
            None => format!(
                r#"<img src="{src}"> names no image at {ref_}, which read shows as no image: {RULE}"#
            ),
        };
        Err(reject("invalid_operation", "html", msg))
    }
}
