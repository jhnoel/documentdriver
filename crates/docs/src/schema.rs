use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DocxPlanSchema is docx-plan.schema.json, the docx plan JSON Schema
/// (draft-07).
// PORT: the Go variable DocxPlanSchema (schema.go:13); use a LazyLock or thread_local if building it per call costs.
pub fn docx_plan_schema() -> String {
    todo!()
}
