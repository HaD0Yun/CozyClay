//! src/motion3/skills ported: the skill library (named motions the agent calls with spec.use) and its expander. What a
//! skill reads from the rest of src/motion3 comes through `host::Host`.
pub mod basic;
pub mod book;
pub mod car;
pub mod catch;
pub mod flip;
pub mod frames_auto;
pub mod host;
pub mod impact;
pub mod index;
pub mod info;
pub mod reach_human;
pub mod smoke;
pub mod smoke_kit;
pub mod stance;
pub mod throw;
pub mod walk_fit;
#[cfg(test)]
mod tests;
