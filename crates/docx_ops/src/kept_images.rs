use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
        todo!()
    }
}

impl KeptImages {
    /// check refuses atom a, a placeholder sent back for ph, when it is
    /// written as an <img> (or <image>) whose src is not the one read shows
    /// for ph's image, or ph is no image read shows as an <img>:
    /// invalid_operation at html, naming the src sent and read's. A
    /// placeholder written another way (a span) is not an image sent back
    /// and is not checked here.
    pub(crate) fn check(&mut self, a: &docx_html::Atom, ph: &docx_model::Placeholder) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
