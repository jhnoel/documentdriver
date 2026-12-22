use crate::*;


impl Document {
    /// Color resolves a stored colour V: "#RRGGBB" through vsd.Color; a
    /// decimal index through the document's Colors, then vsd.BuiltinColor for
    /// 0 to 23. ok is false for "Themed", an index neither holds, and
    /// anything else; the caller omits the colour with the reason. Chunk D4.
    pub fn color(&self, v: &str) -> Option<String> {
        if let Some(h) = vsdx_vsd::color(v) {
            return Some(h);
        }
        let ix = gostd::strconv::atoi(v).ok()?;
        if let Some(rgb) = self.colors.borrow().get(&ix) {
            return vsdx_vsd::color(rgb);
        }
        vsdx_vsd::builtin_color(ix)
    }
}
