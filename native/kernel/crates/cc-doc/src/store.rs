//! The transactional store: one document, a revision that counts its changes, snapshots a caller can name and
//! return to, and a journal that lets them outlive the process (CONTRACT.md, "Transactions" and "Journal").
//! `new`, `doc`, `revision` and `transact` work today (a whole-document copy per transaction); the rest of the
//! bodies, copy-on-write snapshots and the journal are the core lane's. Signatures are the contract.

use crate::error::{KernelError, KernelResult};
use crate::json::Value;
use crate::model::Document;
use crate::ops::Collection;

/// The branch every store starts on.
pub const MAIN_BRANCH: &str = "main";

/// One change of a delta: a whole record as it now is, or its removal.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
	/// The record `id` of `collection` is now `record`; `None`: it was removed.
	Record { collection: Collection, id: String, record: Option<Value> },
	/// The order of a collection's ids after the change (sent when a record was added, removed or moved).
	Order { collection: Collection, ids: Vec<String> },
	/// Stage fields other than `characters` that changed (a removed field is null); includes `kernel`.
	Stage { fields: Value },
	/// Shot document fields other than `shots` that changed (`frameCount`).
	ShotDocument { fields: Value },
	/// Top-level project fields other than `scenes` that changed.
	Project { fields: Value },
}

/// What changed between two revisions, for a follower that holds the document at `from`.
#[derive(Clone, Debug, PartialEq)]
pub struct Delta {
	pub from: u64,
	pub to: u64,
	/// The changes, in an order a follower can apply one by one. Empty when `document` is set.
	pub changes: Vec<Change>,
	/// The whole document, when the store can no longer tell the changes since `from` (a revision before its
	/// history, another branch, another scene made active): the follower replaces what it holds.
	pub document: Option<Value>,
}

/// A named or unnamed snapshot a caller made with `checkpoint`.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckpointInfo {
	/// The name given, or `cp-<n>` from the store's own counter.
	pub name: String,
	pub revision: u64,
	pub branch: String,
}

/// What `tx list` answers.
#[derive(Clone, Debug, PartialEq)]
pub struct TxList {
	pub branch: String,
	pub branches: Vec<String>,
	/// Oldest first.
	pub checkpoints: Vec<CheckpointInfo>,
	/// How many transactions `undo` can take back on this branch, and `redo` can bring again.
	pub undo_depth: u32,
	pub redo_depth: u32,
}

/// Where journal lines go. Native: a file (cc_doc::journal::FileJournal). In the page: the host's storage.
pub trait JournalSink {
	/// Append one line (no newline inside). An error leaves the store unchanged and fails the transaction.
	fn append(&mut self, line: &str) -> KernelResult<()>;
}

/// One document and its history.
pub struct Store {
	doc: Document,
	revision: u64,
	branch: String,
	journal: Option<Box<dyn JournalSink>>,
}

impl Store {
	/// A store that holds `doc` at revision 1 on branch "main", with no history and no journal.
	pub fn new(doc: Document) -> Store {
		Store { doc, revision: 1, branch: MAIN_BRANCH.to_string(), journal: None }
	}

	/// The same, writing every transaction to `journal` before it counts as done.
	pub fn with_journal(doc: Document, journal: Box<dyn JournalSink>) -> Store {
		Store { doc, revision: 1, branch: MAIN_BRANCH.to_string(), journal: Some(journal) }
	}

	/// Rebuild a store from journal lines (as `JournalSink::append` received them, oldest first): the document,
	/// revision, branches, checkpoints and undo history as they were after the last whole line. A cut last line
	/// (a crash while writing) is dropped. Core lane.
	pub fn replay(_lines: &[String], _journal: Option<Box<dyn JournalSink>>) -> KernelResult<Store> {
		Err(KernelError::not_built("cc_doc::store::Store::replay"))
	}

	pub fn doc(&self) -> &Document {
		&self.doc
	}
	/// Counts every committed change of the document; never goes down, also across undo and rollback (they are
	/// changes). A follower compares it to know whether it is current.
	pub fn revision(&self) -> u64 {
		self.revision
	}
	pub fn branch(&self) -> &str {
		&self.branch
	}
	pub fn has_journal(&self) -> bool {
		self.journal.is_some()
	}

	/// Run `edit` as one transaction: on `Ok` its changes are committed (the revision goes up by one when the
	/// document changed; an unchanged document keeps its revision), on `Err` the document is exactly as before.
	/// `label` names the transaction in the journal and in `tx list` ("eval", "patch", "open").
	pub fn transact<T>(&mut self, _label: &str, edit: impl FnOnce(&mut Document) -> KernelResult<T>) -> KernelResult<T> {
		let mut next = self.doc.clone();
		let out = edit(&mut next)?;
		if next != self.doc {
			self.doc = next;
			self.revision += 1;
		}
		Ok(out)
	}

	/// Remember the document as it is now under `name` (or under `cp-<n>`). A name used before on this branch
	/// moves to the new snapshot. Core lane.
	pub fn checkpoint(&mut self, _name: Option<&str>) -> KernelResult<CheckpointInfo> {
		Err(KernelError::not_built("cc_doc::store::Store::checkpoint"))
	}
	/// Put the document back to the checkpoint `name` (or the newest one). Checkpoints made after it stay
	/// listed; the rollback itself can be undone. Answers the new revision. Core lane.
	pub fn rollback(&mut self, _name: Option<&str>) -> KernelResult<u64> {
		Err(KernelError::not_built("cc_doc::store::Store::rollback"))
	}
	/// Take back the last transaction of this branch. Answers the new revision. Core lane.
	pub fn undo(&mut self) -> KernelResult<u64> {
		Err(KernelError::not_built("cc_doc::store::Store::undo"))
	}
	/// Bring back the transaction the last undo took back. Answers the new revision. Core lane.
	pub fn redo(&mut self) -> KernelResult<u64> {
		Err(KernelError::not_built("cc_doc::store::Store::redo"))
	}
	/// Start a branch `name` from the document as it is now and move to it. Core lane.
	pub fn branch_from_here(&mut self, _name: &str) -> KernelResult<()> {
		Err(KernelError::not_built("cc_doc::store::Store::branch_from_here"))
	}
	/// Move to the branch `name`: the document becomes that branch's. Answers the new revision. Core lane.
	pub fn switch(&mut self, _name: &str) -> KernelResult<u64> {
		Err(KernelError::not_built("cc_doc::store::Store::switch"))
	}
	/// Branches, checkpoints and undo depth. Core lane.
	pub fn list(&self) -> KernelResult<TxList> {
		Err(KernelError::not_built("cc_doc::store::Store::list"))
	}
	/// What changed since revision `since` (`since` equal to the current revision: no changes). Core lane.
	pub fn delta(&self, _since: u64) -> KernelResult<Delta> {
		Err(KernelError::not_built("cc_doc::store::Store::delta"))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::error::ErrorCode;
	use crate::model::Form;

	#[test]
	fn a_failed_transaction_leaves_the_document_and_revision() {
		let mut store = Store::new(Document::new_project(Form::Box));
		let before = store.doc().clone();
		let result: KernelResult<()> = store.transact("eval", |doc| {
			doc.root.set("name", Value::str("changed"));
			Err(KernelError::new(ErrorCode::Script, "no").at_line(3))
		});
		assert_eq!(result.unwrap_err().line, Some(3));
		assert_eq!((store.doc(), store.revision()), (&before, 1));
		store.transact("patch", |doc| { doc.root.set("name", Value::str("changed")); Ok(()) }).unwrap();
		assert_eq!(store.revision(), 2);
		store.transact("patch", |_| Ok(())).unwrap();
		assert_eq!(store.revision(), 2, "a transaction that changes nothing keeps the revision");
	}
}
