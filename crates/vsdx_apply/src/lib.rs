//! Package apply runs a vsdx plan on a drawing: the transaction through
//! the edit layer, each op in order, the integrity gate on what the plan
//! changed, the recalculation policy of decision (c), and the edit
//! result with changed objects read back through internal/vsdx/read.
#![forbid(unsafe_code)]
// A Node hashes and compares by address.
#![allow(clippy::mutable_key_type)]

mod apply;
mod changed;
mod copies;
#[cfg(test)]
mod damaged_test;
mod deleted;

pub use apply::*;
pub(crate) use changed::*;
pub(crate) use copies::*;
pub(crate) use deleted::*;
pub use plan::hazards_help;

#[cfg(test)]
mod find_test;
#[cfg(test)]
mod hazards_test;
#[cfg(test)]
mod index_test;
#[cfg(test)]
mod input_forms_test;
#[cfg(test)]
mod laws_duplicate_test;
#[cfg(test)]
mod laws_follow_test;
#[cfg(test)]
mod laws_group_test;
#[cfg(test)]
mod laws_layer_order_test;
#[cfg(test)]
mod laws_layers_test;
#[cfg(test)]
mod laws_object_test;
#[cfg(test)]
mod laws_page_test;
#[cfg(test)]
mod laws_refusals_test;
#[cfg(test)]
mod laws_test;
#[cfg(test)]
mod laws_text_test;
#[cfg(test)]
mod numbers_test;
#[cfg(test)]
mod page_delete_add_test;
#[cfg(test)]
mod page_edit_delete_test;
#[cfg(test)]
mod pages_test;
#[cfg(test)]
mod refs_test;
#[cfg(test)]
mod repeated_ids_test;
#[cfg(test)]
mod scaling_test;
#[cfg(test)]
mod short_forms_test;
#[cfg(test)]
mod testdrawing;
