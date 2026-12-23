//! Package docs holds the documents that ship inside the program: the
//! docx plan JSON Schema, which tools/schemagen generates from the
//! operation table (its staleness test keeps the committed file current)
//! and `documentdriver docx help schema` prints as committed; and the example
//! of each operation, which `help <op>` shows.
#![forbid(unsafe_code)]

mod examples;
mod schema;

pub use examples::*;
pub use schema::*;

#[cfg(test)]
mod tests {
    /// The schema is the committed file, and valid JSON.
    #[test]
    fn schema_is_json() {
        let v = gostd::json::parse(crate::DOCX_PLAN_SCHEMA.as_bytes()).unwrap();
        assert_eq!(
            v.get("$schema").and_then(|s| s.as_str()),
            Some("http://json-schema.org/draft-07/schema#")
        );
    }
}
