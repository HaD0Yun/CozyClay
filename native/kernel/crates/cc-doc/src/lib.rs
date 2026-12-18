//! cc-doc: the project document the kernel owns. See native/kernel/CONTRACT.md.
//!
//! - `json`: loss-free JSON (field order kept, numbers written as JavaScript writes them).
//! - `math`: the one arithmetic every crate uses, identical natively and in WASM.
//! - `model`: the document and typed views of the records the kernel interprets.
//! - `ops`: generic edits of records by id (the `patch` request).
//! - `probe`: what the scene language asks the measurement for while it writes.
//! - `snapshot`: copy-on-write snapshots of a document and the changes between two.
//! - `store`: revisions, transactions, checkpoints, undo, branches, deltas.
//! - `journal`: the store's history on disk.
//! - `error`: the one error type.

pub mod error;
pub mod journal;
pub mod json;
pub mod math;
pub mod model;
pub mod ops;
pub mod probe;
pub mod route;
pub mod shot_document;
pub mod snapshot;
pub mod store;

pub use error::{ErrorCode, KernelError, KernelResult};
pub use json::Value;
pub use model::Document;
pub use store::Store;
