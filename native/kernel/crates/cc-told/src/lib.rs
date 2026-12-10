//! The motion tool answer text ported one to one: checks, told modules, the pi and studio tool answers. See PORT-FULL.md
//! and PORT-told.md.
//!
//! One Rust file per JS module, in folders named as the JS's: `pi` (src/lowvis/pi: the writer's motion tool and its told
//! rows, lane told-compile), `lowvis` (src/lowvis/jumps.js, told-compile), `studio` (src/lowvis/studio: the writer's
//! scene, the install, contacts and gaps, lane told-answer), `agent` (bin/agent: the fit, the facts, the answer and the
//! kernel arm's install editor, told-answer) and `records` (the Studio's record functions an install runs, told-answer).
//! The motion engine's own checks and told lines (engine-simple checks.js, air-told.js, legs-told.js, line-told.js) are
//! cc-motion's (`cc_motion::m::{checks, air_told, legs_told, line_told}`): this crate calls them.
pub mod agent;
pub mod lowvis;
pub mod pi;
pub mod records;
pub mod studio;
pub mod types;
pub mod font;
