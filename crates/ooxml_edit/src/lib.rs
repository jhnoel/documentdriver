//! Package edit is the format-neutral edit core of the shared engine:
//! the only code besides internal/ooxml/tree and internal/opc that
//! changes a document's XML. A format's edit layer (internal/pptx/ops/edit
//! today) builds on it: it resolves the format's addresses to elements and
//! hands out the core's Handles, and the core does every mutation.
//!
//! What the core holds, each parameterised by the caller's vocabulary
//! rather than by one format's namespaces:
//!
//!   - qualified names and paths (NS, Name, Path, Vocab): a namespace
//!     family (transitional and strict URIs), the prefix new elements take,
//!     and the schema table it is checked against;
//!   - the Workspace, which keys a plan's write set (plan.WriteSet) by part,
//!     hands out Handles that declare their elements as targets, declares
//!     containers and parts, and verifies the working copy at commit with
//!     the format's plan.Units;
//!   - Handle, a write handle on one addressed thing, possibly several
//!     branch elements (every mc:AlternateContent branch of one object):
//!     attribute edits, Ensure and the placed inserts, each applied to
//!     every branch or to none;
//!   - the schema-placed inserts, driven by the generated child order of
//!     internal/ooxml/schema: Ensure (single children, choices replaced),
//!     AppendEach (the end of a repeated slot), ReplaceChildren (a list's
//!     content), ReplaceRun (the run of one repeated child, such as the
//!     paragraphs of a text body), and unit placement (Insert, Move and
//!     Delete at a Position from SlotEnd, Before, After or JustAfter);
//!   - value checks before writing (SetChecked, through schema.CheckAttr)
//!     and the property codec machinery (Codec, Set) that keeps the
//!     round-trip rule.
//!
//! Inserting elements happens only in place.go and unit.go: every insert
//! there reads the schema's child order or is placed next to an existing
//! sibling (enforced by internal/archtest).
#![forbid(unsafe_code)]

/// wrapf!(e, "fmt", args) is an error reading "e: fmt" that wraps e (Go's
/// `fmt.Errorf("%w: fmt", e, args)`).
macro_rules! wrapf {
    ($e:expr, $($arg:tt)+) => {{
        let e = $e;
        gostd::errors::wrapping(format!("{e}: {}", format_args!($($arg)+)), vec![e])
    }};
}

mod codec;
mod created;
mod handle;
mod name;
mod originals;
mod place;
mod region;
mod repair;
mod roots;
mod structure;
mod unit;
mod unlisted;
mod workspace;

#[cfg(test)]
mod created_test;
#[cfg(test)]
mod edit_test;
#[cfg(test)]
mod made_test;
#[cfg(test)]
mod original_test;
#[cfg(test)]
mod originals_test;
#[cfg(test)]
mod placeat_test;
#[cfg(test)]
mod region_test;
#[cfg(test)]
mod repair_test;
#[cfg(test)]
mod roots_test;
#[cfg(test)]
mod structure_test;
#[cfg(test)]
mod unlisted_test;
#[cfg(test)]
mod verbs_test;

pub use codec::*;
pub use created::Cursor;
pub(crate) use created::*;
pub use handle::*;
pub use name::*;
pub use originals::*;
pub use place::*;
pub use region::*;
pub use repair::*;
pub(crate) use roots::*;
pub use structure::*;
pub use unit::*;
pub use workspace::*;
