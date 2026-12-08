//! The solid kernel the solid steps run on (lane shapes-cut): booleans of closed triangle meshes carrying vertex
//! properties, in pure Rust so it builds for wasm32-unknown-unknown. The choice, measured on the recorded cut
//! recipes, is in PORT-shapes.md ("The solid kernel").
//!
//! The files of this folder other than this one are a subset of an Apache-2.0 licensed Rust port of the solid
//! library the JS runs, version 0.19.6, taken in as source: the full licence text is `LICENSE` beside them and each
//! file keeps its own copyright header. Modified for this crate: only the modules the boolean path needs are kept,
//! the parallel feature, the second (robust) boolean engine, the 2D cross-sections and the tests are removed,
//! module paths are rewritten under `crate::solid`, and the places where that port departs from the library's
//! version the JS runs are brought back to the library's behaviour (each marked "Parity:").

#![allow(dead_code, unused_imports, unused_variables, unused_mut, unused_assignments)]
#![allow(clippy::all)]

pub mod boolean3;
pub mod boolean_result;
pub mod boolean_stage_progress;
pub mod cancel;
pub mod collider;
pub mod disjoint_sets;
pub mod edge_op;
pub mod face_op;
pub mod impl_mesh;
pub mod linalg;
pub mod manifold;
pub mod math;
pub mod par;
pub mod polygon;
pub mod progress;
pub mod sort;
pub mod timing;
pub mod types;
