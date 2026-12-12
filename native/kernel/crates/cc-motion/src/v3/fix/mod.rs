//! src/motion3/fix ported one to one: a Rust file per JS module (self.js is `self_`, the rest keep their names with `_`
//! for `-`). `take` is the take they work on (compile.js `out`); `ext` is what they read from the rest of the engine:
//! the `Host` the compile port implements, and the small pure pieces and constants of the modules they import.
//!
//! Per-case repairs (rules 1 and 2 of the project): each fix here is ported as it is, with its thresholds; none is new.
pub mod ballistic;
pub mod clear;
pub mod ease;
pub mod ext;
pub mod flight_gate;
pub mod ground;
pub mod index;
pub mod other_hand;
pub mod person;
pub mod push;
pub mod qa_of;
pub mod reach;
pub mod reach_body;
pub mod retime;
pub mod self_;
pub mod self_guard;
pub mod self_hits;
pub mod self_moves;
pub mod self_repair;
pub mod slide;
pub mod spin;
pub mod take;
pub mod turn;

pub use index::{apply_fixes, fix_options, FixOptions, Opts, FIX_KEYS};
