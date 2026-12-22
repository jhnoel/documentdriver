//! Package pptx_create writes a new deck: the built-in template (one
//! master, nine layouts, a notes master, no slides; docs/design.md, pptx
//! create) and, given a plan, that plan applied to it through pptx_apply,
//! as vsdx create does.
#![forbid(unsafe_code)]

mod create;
mod layouts;
mod look;
mod template;
mod theme;

pub use create::*;
pub use layouts::{LAYOUTS, Layout};
pub use look::*;
pub use template::*;

#[cfg(test)]
mod create_test;
#[cfg(test)]
mod scaling_test;
#[cfg(test)]
mod template_test;
