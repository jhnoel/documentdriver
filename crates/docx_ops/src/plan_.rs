use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Plan is a decoded, validated and normalised docx plan.
#[derive(Default)]
#[derive(godrive::Plan)]
pub struct Plan {
    /// Base is the hash of the document the plan was written against.
    #[tag(json = "base")]
    pub base: SourceHash,
    /// Author is the name revisions and comments are recorded under.
    #[tag(json = "author")]
    pub author: String,
    /// ChangeMode is track or direct.
    #[tag(json = "change_mode")]
    pub change_mode: ChangeMode,
    /// Styles declares new styles before the operations.
    #[tag(json = "styles,omitzero", plan = "optional")]
    pub styles: Vec<StyleDefinition>,
    /// Ops are the operations, in order.
    #[tag(json = "ops")]
    pub ops: Vec<Op>,
}

/// Op is one operation of a plan.
#[derive(Default)]
#[derive(godrive::Plan)]
pub struct Op {
    /// Name is the op tag; Spec is its fields.
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Spec")]
    pub spec: Option<Box<dyn Spec>>,
}

impl Encoder for Op {
    fn encode_json(&self) -> Rc<Value> {
        todo!() // PORT: call the method of the same name
    }
}

impl Op {
    /// Def returns the operation's table entry.
    pub fn def(&self) -> OpDef {
        todo!()
    }

    /// DecodePlan implements cli.PlanDecoder: the op member names the
    /// operation, the others are its fields.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// encodeJSON returns the operation with its op name as an object.
    pub(crate) fn encode_json(&self) -> Rc<Value> {
        todo!()
    }
}

/// Diagnostic is why a plan built from Go values was rejected.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct Diagnostic {
    /// Code is empty_plan, invalid_author, refused_in_mode, invalid_plan or
    /// invalid_operation.
    #[tag(json = "code")]
    pub code: String,
    /// Message says what is wrong.
    #[tag(json = "message")]
    pub message: String,
    /// Path names the offending value ("ops[2].format.width"), if any.
    #[tag(json = "path,omitempty")]
    pub path: String,
}

impl gostd::ErrorValue for Diagnostic {
    fn message(&self) -> String {
        todo!()
    }
}

/// validate checks a plan built from Go values: empty plan, empty author,
/// styles, then each operation's rules; it normalises the operations it
/// accepts.
pub(crate) fn validate(p: &Plan) -> Option<Diagnostic> {
    todo!()
}
