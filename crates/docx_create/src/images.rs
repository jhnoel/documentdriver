use ooxml_ctypes::REL_IMAGE;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// media allocates the pictures of one created document: one media part
/// per distinct image (word/media/imageN.<ext>), one relationship per part
/// that shows it, and drawing ids counted from 1 across the document.
pub(crate) struct Media {
    pub(crate) ws: Rc<docx_edit::Workspace>,
    /// parts are the media parts by the SHA-256 of their bytes, with the
    /// image's size.
    pub(crate) parts: RefCell<HashMap<[u8; 32], MediaPart>>,
    /// rels are the relationship ids by source part and media part.
    pub(crate) rels: RefCell<HashMap<[String; 2], String>>,
    /// next is the last drawing id given, last the last media part
    /// number taken.
    pub(crate) next: Cell<i64>,
    pub(crate) last: Cell<i64>,
}

/// MediaPart is one image's media part and the image's size.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct MediaPart {
    pub(crate) name: String,
    pub(crate) width: i64,
    pub(crate) height: i64,
}

/// newMedia returns an empty media collector bound to the workspace.
pub(crate) fn new_media(ws: &Rc<docx_edit::Workspace>) -> Rc<Media> {
    Rc::new(Media {
        ws: ws.clone(),
        parts: Default::default(),
        rels: Default::default(),
        next: Cell::new(0),
        last: Cell::new(0),
    })
}

impl Media {
    /// in is build.Options.Image for pictures in source, a part of the
    /// package.
    pub(crate) fn in_(
        self: &Rc<Self>,
        source: &str,
    ) -> Rc<dyn Fn(&str) -> std::result::Result<docx_build::Picture, gostd::Error>> {
        let (m, source) = (self.clone(), source.to_string());
        Rc::new(move |src| {
            let key = gostd::hash::sha256(src.as_bytes());
            let known = m.parts.borrow().get(&key).cloned();
            let mp = match known {
                Some(mp) => mp,
                None => {
                    let img = docx_build::decode_image(src)?;
                    let name = m.part_name(&img.ext);
                    let rid = m.ws.add_part_from(
                        &source,
                        REL_IMAGE,
                        &img.content_type,
                        &name,
                        &img.data,
                    )?;
                    let mp = MediaPart {
                        name: name.clone(),
                        width: img.width,
                        height: img.height,
                    };
                    m.parts.borrow_mut().insert(key, mp.clone());
                    m.rels.borrow_mut().insert([source.clone(), name], rid);
                    mp
                }
            };
            let rk = [source.clone(), mp.name.clone()];
            let known = m.rels.borrow().get(&rk).cloned();
            let rid = match known {
                Some(rid) => rid,
                None => {
                    let rid = m.ws.relate_from(&source, REL_IMAGE, &mp.name)?;
                    m.rels.borrow_mut().insert(rk, rid.clone());
                    rid
                }
            };
            m.next.set(m.next.get() + 1);
            Ok(docx_build::Picture {
                rid,
                id: m.next.get(),
                width: mp.width,
                height: mp.height,
            })
        })
    }

    /// partName is the next free word/media/imageN.ext, counting on from the
    /// last one taken, so naming a part costs the same however many came
    /// before (ws.PartName counts from 1).
    pub(crate) fn part_name(&self, ext: &str) -> String {
        loop {
            self.last.set(self.last.get() + 1);
            let name = format!("/word/media/image{}.{ext}", self.last.get());
            if !self.ws.package().has(&name) {
                return name;
            }
        }
    }
}
