//! src/motion3/rigs ported: the rig table (index, posted), the adapter of an imported skeleton (adapt, adapt_pose,
//! adapt_measure, adapt_body, templates), the readers of a loaded skeleton (read_skeleton) and the player of a take on
//! the source's own bones (retarget). The rig files (x-bot-tpose.json and the others) stay data the crates read.
pub mod adapt;
pub mod adapt_body;
pub mod adapt_measure;
pub mod adapt_pose;
pub mod index;
pub mod posted;
pub mod read_skeleton;
pub mod retarget;
pub mod templates;
