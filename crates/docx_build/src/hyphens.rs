use crate::*;
use ooxml_tree::Node;

/// HyphenChars are the characters read shows for Word's hyphen elements:
/// U+00AD for a w:softHyphen (an optional hyphen) and U+2011 for a
/// w:noBreakHyphen, as the selectable text counts them.
pub const HYPHEN_CHARS: &str = "\u{ad}\u{2011}";

/// HyphenElement returns the run content element Word stores for hyphen
/// character r (one of HyphenChars), and whether r is one: Word never
/// keeps these characters inside a w:t.
pub fn hyphen_element(r: char) -> Option<&'static str> {
    match r {
        '\u{ad}' => Some("<w:softHyphen/>"),
        '\u{2011}' => Some("<w:noBreakHyphen/>"),
        _ => None,
    }
}

impl Builder<'_> {
    /// addText places text as the content of run, at its end: a w:t for each
    /// stretch of characters and, for each of HyphenChars, the element Word
    /// stores for it (HyphenElement).
    pub(crate) fn add_text(&self, run: Node, text: &str) -> std::result::Result<(), gostd::Error> {
        let mut start = 0;
        for (i, r) in text.char_indices() {
            let Some(hyphen) = hyphen_element(r) else {
                continue;
            };
            if i > start {
                self.add(run, &text_element(&text[start..i]))?;
            }
            self.add(run, hyphen)?;
            start = i + r.len_utf8();
        }
        if start < text.len() {
            self.add(run, &text_element(&text[start..]))?;
        }
        Ok(())
    }

    /// add places frag, one element, at the end of run.
    pub(crate) fn add(&self, run: Node, frag: &str) -> std::result::Result<(), gostd::Error> {
        let n = self.elem(run, frag)?;
        self.h.place_at(run, n, None)
    }
}
