use crate::*;
use std::collections::BTreeMap;
use std::rc::Rc;

/// ReplaceEquation is equation.replace (docxdriver's replace_equation).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ReplaceEquation {
    #[tag(
        json = "at",
        doc = "The equation, as read shows it (0A1B2C3D/equation:1)."
    )]
    pub at: EquationAddress,
    #[tag(json = "latex", doc = "The new equation, in LaTeX.")]
    pub la_te_x: String,
    #[tag(
        json = "display",
        default_ = "null",
        doc = "true: on a line of its own; false: in the line of text. Left out: as it was."
    )]
    pub display: Option<bool>,
}

impl Spec for ReplaceEquation {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opEquationReplace is equation.replace's entry in the operation table.
pub(crate) fn op_equation_replace() -> OpDef {
    OpDef {
        name: "equation.replace".into(),
        new: Some(Rc::new(|| Box::new(ReplaceEquation::default()))),
        rules: replace_equation_rules(),
        normalize: Some(Rc::new(normalize_equation)),
        ..Default::default()
    }
}

impl ReplaceEquation {
    /// Run replaces an equation that stands directly in its paragraph
    /// (equations.rs replace) with the LaTeX converted to Office Math, its
    /// runs carrying the replaced equation's most common run properties
    /// (math.RunProperties), so the replacement keeps its font, size and
    /// colour. display unset keeps the target's form (a display target is
    /// m:oMathPara); LaTeX with display lines is refused on an inline one.
    /// Track mode deletes the old equation and inserts the new one after it;
    /// direct mode accepts both.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (h, p, eq, _, _) = env.equation_target(&self.at, "equation.replace", "replacing")?;
        if p.space() == docx_model::NS_STRICT_W {
            return Err(reject(
                "operation_failed",
                "at",
                "new equations cannot be written into a Strict document",
            ));
        }
        let display = self
            .display
            .unwrap_or_else(|| docx_model::is_local(eq, "oMathPara"));
        if let Err(err) = docx_math::canonical_la_te_x(&self.la_te_x, display) {
            return Err(reject(
                "invalid_operation",
                "latex",
                format!(
                    "{err} (the target is an inline equation; set display to true for a display equation)"
                ),
            ));
        }
        let options = docx_math::Options {
            run_properties: docx_math::run_properties(eq),
        };
        let omml =
            docx_math::la_te_x_to_omml_with(&self.la_te_x, display, &options).map_err(|err| {
                reject(
                    "invalid_operation",
                    "latex",
                    format!("invalid LaTeX equation: {err}"),
                )
            })?;
        let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
        let unparsed = "ops: the converted equation did not parse as one element";
        let nodes = match h.workspace().parse(p, omml.as_bytes(), &ns) {
            Ok(nodes) if nodes.len() == 1 => nodes,
            Ok(_) => return Err(gostd::errors::new(unparsed)),
            Err(err) => return Err(gostd::errorf!(wrap err; "{unparsed}\n{err}")),
        };
        h.place_at(p, nodes[0], docx_model::next_element(eq))?;
        env.reviser().delete(&h, &[eq])?;
        env.reviser().insert(&h, &nodes)?;
        Ok(())
    }
}
