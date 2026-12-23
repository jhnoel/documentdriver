//! The kinds of object the fields of a format hold, each defined once in a
//! module; the type words themselves are the program's.
use crate::*;
use cli::FieldDoc;
pub use cli::{Word, form_fields, held, separator, trim_paths, word};

/// The kinds of object one module has defined: a kind several fields hold
/// is defined once.
#[derive(Default)]
pub struct Kinds(std::collections::HashMap<&'static str, String>);

impl Kinds {
    /// Reports whether the kind of f's object is defined already; a second
    /// object of the same name with other fields is an error.
    pub fn known(&mut self, f: &FieldDoc) -> Result<bool> {
        let facts = format!("{:?} {:?}", held(f), f.forms);
        match self.0.get(f.object) {
            Some(old) if *old == facts => Ok(true),
            Some(_) => Err(format!("two kinds of object are named {}", f.object)),
            None => {
                self.0.insert(f.object, facts);
                Ok(false)
            }
        }
    }
}
