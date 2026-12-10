//! src/motion3/schema ported one to one: the spec's field tables, their JSON Schema types, the describe examples and
//! notes, and the type-line writer. A model reads all of these through motion.describe (rule 7: the same bytes).
pub mod brief;
pub mod fields;
pub mod spec_examples;
pub mod topics;
pub mod types;

#[cfg(test)]
mod tests;
