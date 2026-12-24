use crate::*;
use cli::Encoded;

/// ParagraphTargets retains the input shape for canonical JSON and diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ParagraphTargets {
    #[tag(go = "Items")]
    pub items: Vec<ParagraphAddress>,
    #[tag(go = "List")]
    pub list: bool,
    /// Origins maps expanded aliases back to their original array indices.
    #[tag(go = "Origins")]
    pub origins: Vec<i64>,
}

/// OneParagraph addresses a single paragraph using the scalar syntax.
pub fn one_paragraph(at: impl Into<ParagraphAddress>) -> ParagraphTargets {
    ParagraphTargets {
        items: vec![at.into()],
        ..Default::default()
    }
}

impl ParagraphTargets {
    /// field is the plan field of the i-th address: at, or at[N] of a list.
    pub(crate) fn field(&self, i: usize) -> String {
        match self.list {
            true => cli::index("at", self.origins.get(i).copied().unwrap_or(i as i64)),
            false => "at".into(),
        }
    }

    /// DecodePlan reads one paragraph address or a nonempty list.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        if v.kind == cli::Kind::Array {
            self.list = true;
            if v.items.is_empty() {
                bad(d, v, path, "at requires at least one paragraph");
                return;
            }
            d.value(v, path, &mut self.items);
            return;
        }
        let mut id = ParagraphAddress::default();
        id.decode_plan(v, path, d);
        *self = one_paragraph(id);
    }

    /// encodeJSON preserves the distinction between one address and a list of one.
    pub fn encode_plan(&self) -> Encoded {
        match self.items.as_slice() {
            [one] if !self.list => Encoded::String(one.0.clone()),
            items => cli::PlanValue::encode_value(&items.to_vec()),
        }
    }
}
