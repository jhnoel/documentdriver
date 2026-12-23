//! Documents with defects through the real program, in the four formats
//! alike (contract sections 2 and 10): files that do not open, content types
//! streams and core properties that cannot be read, and damaged zip members.

mod core_props;
#[allow(dead_code)]
#[path = "../../../pptx_apply/src/deck_test.rs"]
mod deck_test;
mod files;
mod members;
mod open;
#[cfg(unix)]
mod pipe;
mod pptx;
#[allow(dead_code)]
#[path = "../../../opc/src/testdeck_test.rs"]
mod testdeck_test;
mod vsdx;
mod xlsx;
