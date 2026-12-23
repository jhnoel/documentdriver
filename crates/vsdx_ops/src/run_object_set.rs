use crate::*;
use std::rc::Rc;

impl ObjectSetSpec {
    /// Run applies object.set: it calls setTransform (which scales a
    /// resized group's children and moves the connector ends glued to the
    /// shape), setStyle, setTextBlock, setPicture,
    /// setEnds, setHyperlinks and setLayerMembers
    /// for the fields the spec gives, in that order, and merges their
    /// changed and stale reports into one. Changed holds each changed
    /// address once, in the order the fields first changed it, and stale
    /// joins the non-empty stale details with "; ". The first field that
    /// refuses stops the run with its error, so a refused field's own
    /// refusal is the one reported; the transaction rolls back any field
    /// already written. A spec whose fields all already show their wanted
    /// values changes nothing.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        units: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let mut changed: Vec<String> = Vec::new();
        let mut stale_parts: Vec<String> = Vec::new();
        let mut merge = |(addrs, stale): (Vec<String>, String)| {
            for addr in addrs {
                if !changed.contains(&addr) {
                    changed.push(addr);
                }
            }
            if !stale.is_empty() {
                stale_parts.push(stale);
            }
        };
        merge(set_transform(ws, self, aliases, units)?);
        merge(set_style(ws, self, aliases, units)?);
        merge(set_text_block(ws, self, aliases, units)?);
        merge(set_picture(ws, self, aliases)?);
        merge(set_ends(ws, self, aliases, units)?);
        if let Some(links) = &self.hyperlinks {
            merge((set_hyperlinks(ws, &self.at, links, aliases)?, String::new()));
        }
        if let Some(layers) = &self.layers {
            merge((
                set_layer_members(ws, &self.at, layers, aliases)?,
                String::new(),
            ));
        }
        Ok((String::new(), changed, Vec::new(), stale_parts.join("; ")))
    }
}
