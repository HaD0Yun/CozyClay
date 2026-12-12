//! The transactional store: one document, a revision that counts its changes, snapshots a caller can name and
//! return to, branches, undo and redo, and a journal that lets all of it outlive the process (CONTRACT.md 12).
//!
//! Every committed state is a copy-on-write snapshot (`snapshot::Snap`): a snapshot shares every record that did
//! not change with the one before it. A branch is a line of such states with a place on it (undo walks back,
//! redo forward, a new change cuts what was ahead). Checkpoints name a state. The journal holds one line per
//! operation; `replay` runs the lines again and gives the same store.

use std::collections::VecDeque;

use crate::error::{ErrorCode, KernelError, KernelResult};
use crate::json::{self, Value};
use crate::model::Document;
use crate::ops::Collection;
use crate::snapshot::{self, Snap};

/// The branch every store starts on.
pub const MAIN_BRANCH: &str = "main";
/// How many states a branch keeps for undo; older ones are dropped (a checkpoint keeps its own).
pub const UNDO_LIMIT: usize = 256;
/// How many revisions `delta` can tell as changes; an older one is answered with the whole document.
pub const DELTA_LIMIT: usize = 256;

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

impl Delta {
	/// `{ "from", "to", "changes": [...] }` or `{ "from", "to", "document": {...} }` (CONTRACT.md 7.2).
	pub fn to_value(&self) -> Value {
		match &self.document {
			Some(doc) => Value::obj(vec![("from", Value::num(self.from as f64)), ("to", Value::num(self.to as f64)), ("document", doc.clone())]),
			None => Value::obj(vec![("from", Value::num(self.from as f64)), ("to", Value::num(self.to as f64)), ("changes", Value::Arr(self.changes.iter().map(snapshot::change_to_value).collect()))]),
		}
	}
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

/// Journal lines kept in memory (a page that keeps its lines itself, and the tests).
#[derive(Clone, Debug, Default)]
pub struct MemoryJournal {
	pub lines: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl JournalSink for MemoryJournal {
	fn append(&mut self, line: &str) -> KernelResult<()> {
		self.lines.borrow_mut().push(line.to_string());
		Ok(())
	}
}

#[derive(Clone, Debug)]
struct Entry {
	snap: Snap,
	label: String,
}

#[derive(Clone, Debug)]
struct Line {
	name: String,
	entries: Vec<Entry>,
	/// The place on `entries` the branch's document is at.
	at: usize,
}

#[derive(Clone, Debug)]
struct Checkpoint {
	info: CheckpointInfo,
	snap: Snap,
}

/// One document and its history.
pub struct Store {
	doc: Document,
	snap: Snap,
	revision: u64,
	branch: String,
	lines: Vec<Line>,
	checkpoints: Vec<Checkpoint>,
	cp_counter: u64,
	log: VecDeque<(u64, Snap)>,
	told: Vec<String>,
	journal: Option<Box<dyn JournalSink>>,
	journal_started: bool,
	n: u64,
}

fn not_found(message: impl Into<String>) -> KernelError {
	KernelError::new(ErrorCode::NotFound, message)
}
fn io(message: impl Into<String>) -> KernelError {
	KernelError::new(ErrorCode::Io, message)
}
fn num(n: u64) -> Value {
	Value::num(n as f64)
}
/// A journal's header line: `{"journal":"cozykernel","version":1}`.
fn is_header(line: &Value) -> bool {
	line.get("journal").is_some() && line.get("kind").is_none()
}

impl Store {
	/// A store that holds `doc` at revision 1 on branch "main", with no history and no journal.
	pub fn new(doc: Document) -> Store {
		let snap = Snap::of(&doc, None);
		let mut log = VecDeque::new();
		log.push_back((1, snap.clone()));
		Store {
			doc,
			snap: snap.clone(),
			revision: 1,
			branch: MAIN_BRANCH.to_string(),
			lines: vec![Line { name: MAIN_BRANCH.to_string(), entries: vec![Entry { snap, label: "open".into() }], at: 0 }],
			checkpoints: Vec::new(),
			cp_counter: 0,
			log,
			told: Vec::new(),
			journal: None,
			journal_started: false,
			n: 0,
		}
	}

	/// The same, writing every transaction to `journal` before it counts as done. The journal's first lines (the
	/// header and the document as opened) are written by `start_journal` or before the first change.
	pub fn with_journal(doc: Document, journal: Box<dyn JournalSink>) -> Store {
		let mut store = Store::new(doc);
		store.journal = Some(journal);
		store
	}

	/// Write the journal's header and `open` line now (a store with a journal does it before its first change
	/// anyway); nothing for a store without a journal or one that started already.
	pub fn start_journal(&mut self) -> KernelResult<()> {
		if self.journal.is_none() || self.journal_started {
			return Ok(());
		}
		let header = Value::obj(vec![("journal", Value::str("cozykernel")), ("version", Value::num(crate::journal::JOURNAL_VERSION as f64))]).to_json();
		let open = Value::obj(vec![("n", num(self.n + 1)), ("kind", Value::str("open")), ("revision", num(self.revision)), ("branch", Value::str(self.branch.clone())), ("document", self.doc.root.clone())]).to_json();
		let journal = self.journal.as_mut().expect("checked above");
		journal.append(&header)?;
		journal.append(&open)?;
		self.n += 1;
		self.journal_started = true;
		Ok(())
	}

	/// Write one journal line `{ "n", "kind", ...fields }`; nothing without a journal.
	fn write(&mut self, kind: &str, fields: Vec<(&str, Value)>) -> KernelResult<()> {
		if self.journal.is_none() {
			return Ok(());
		}
		self.start_journal()?;
		let mut all = vec![("n", num(self.n + 1)), ("kind", Value::str(kind))];
		all.extend(fields);
		let line = Value::obj(all).to_json();
		self.journal.as_mut().expect("checked above").append(&line)?;
		self.n += 1;
		Ok(())
	}

	/// Rebuild a store from journal lines (as `JournalSink::append` received them, oldest first): the document,
	/// revision, branches, checkpoints, undo history and told facts as they were after the last whole line. A cut
	/// last line (a crash while writing) is dropped; any other line that does not read is an `IO` error.
	pub fn replay(lines: &[String], journal: Option<Box<dyn JournalSink>>) -> KernelResult<Store> {
		let mut values = Vec::new();
		for (i, line) in lines.iter().enumerate() {
			match json::parse(line) {
				Ok(v) => values.push(v),
				Err(_) if i + 1 == lines.len() => break,
				Err(e) => return Err(io(format!("journal line {} does not read: {}", i + 1, e.message))),
			}
		}
		let header = values.first().ok_or_else(|| io("the journal is empty"))?;
		if header.get("journal").and_then(Value::as_str) != Some("cozykernel") || header.get("version").and_then(Value::as_f64) != Some(crate::journal::JOURNAL_VERSION as f64) {
			return Err(io("the journal's first line is not a cozykernel journal version 1 header"));
		}
		let mut store: Option<Store> = None;
		for (i, v) in values.iter().enumerate().skip(1) {
			if is_header(v) {
				continue; // a process killed between the header and the open line left a header; the next wrote its own
			}
			let bad = |what: &str| io(format!("journal line {}: {what}", i + 1));
			let kind = v.get("kind").and_then(Value::as_str).ok_or_else(|| bad("no kind"))?;
			let revision = v.get("revision").and_then(Value::as_f64).map(|r| r as u64);
			let n = v.get("n").and_then(Value::as_f64).map(|r| r as u64).unwrap_or(0);
			if kind == "open" {
				let doc = Document::from_value(v.get("document").cloned().ok_or_else(|| bad("open without a document"))?)?;
				let mut s = Store::new(doc);
				s.revision = revision.unwrap_or(1);
				s.branch = v.get("branch").and_then(Value::as_str).unwrap_or(MAIN_BRANCH).to_string();
				s.lines[0].name = s.branch.clone();
				s.log.clear();
				s.log.push_back((s.revision, s.snap.clone()));
				if let Some(old) = &store {
					s.told = old.told.clone();
				}
				s.n = n;
				store = Some(s);
				continue;
			}
			let s = store.as_mut().ok_or_else(|| bad("a change before the open line"))?;
			match kind {
				"commit" => {
					let label = v.get("label").and_then(Value::as_str).unwrap_or("commit").to_string();
					let next = match v.get("document") {
						Some(d) => Document::from_value(d.clone())?,
						None => {
							let changes = v.get("changes").and_then(Value::as_arr).ok_or_else(|| bad("a commit without changes"))?;
							let changes = changes.iter().map(snapshot::change_from_value).collect::<Option<Vec<_>>>().ok_or_else(|| bad("a change that does not read"))?;
							let mut doc = s.doc.clone();
							snapshot::apply(&mut doc, &changes);
							doc
						}
					};
					s.commit_quiet(&label, next);
					if let Some(told) = v.get("told").and_then(Value::as_arr) {
						s.told = told.iter().filter_map(|t| t.as_str().map(str::to_string)).collect();
					}
				}
				"told" => {
					s.told = v.get("told").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|t| t.as_str().map(str::to_string)).collect();
				}
				"undo" => {
					s.undo_quiet()?;
				}
				"redo" => {
					s.redo_quiet()?;
				}
				"checkpoint" => {
					let name = v.get("name").and_then(Value::as_str).ok_or_else(|| bad("a checkpoint without a name"))?.to_string();
					s.checkpoint_quiet(&name);
					if name.starts_with("cp-") {
						if let Ok(k) = name[3..].parse::<u64>() {
							s.cp_counter = s.cp_counter.max(k);
						}
					}
				}
				"branch" => {
					let name = v.get("name").and_then(Value::as_str).ok_or_else(|| bad("a branch without a name"))?;
					s.branch_quiet(name)?;
				}
				"switch" => {
					let name = v.get("name").and_then(Value::as_str).ok_or_else(|| bad("a switch without a name"))?;
					s.switch_quiet(name)?;
				}
				_ => return Err(bad(&format!("unknown kind {kind}"))),
			}
			if let Some(r) = revision {
				if r != s.revision {
					return Err(bad(&format!("the journal says revision {r}, the replay is at {}", s.revision)));
				}
			}
			s.n = n.max(s.n);
		}
		let mut s = store.ok_or_else(|| io("the journal has no open line"))?;
		s.journal = journal;
		s.journal_started = s.journal.is_some();
		Ok(s)
	}

	/// The store a journal continues: the one its lines replay to, or a new store on `doc` when the journal holds
	/// no opened document yet (no line at all, or only the header a process killed while it opened left behind).
	pub fn continue_journal(doc: Document, journal: Box<dyn JournalSink>, lines: &[String]) -> KernelResult<Store> {
		if lines.iter().all(|line| json::parse(line).map(|v| is_header(&v)).unwrap_or(false)) {
			let mut store = Store::with_journal(doc, journal);
			store.start_journal()?;
			return Ok(store);
		}
		Store::replay(lines, Some(journal))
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
	/// The fact identities the last observation told or counted as standing (journaled with the commits).
	pub fn told(&self) -> &[String] {
		&self.told
	}

	fn line(&self) -> &Line {
		self.lines.iter().find(|l| l.name == self.branch).expect("the current branch has a line")
	}
	fn line_mut(&mut self) -> &mut Line {
		let branch = self.branch.clone();
		self.lines.iter_mut().find(|l| l.name == branch).expect("the current branch has a line")
	}

	/// Make `next` the document as a new change (no journal line).
	fn commit_quiet(&mut self, label: &str, next: Document) {
		let snap = Snap::of(&next, Some(&self.snap));
		self.set_state(next, snap.clone());
		let line = self.line_mut();
		line.entries.truncate(line.at + 1);
		line.entries.push(Entry { snap, label: label.to_string() });
		line.at += 1;
		if line.entries.len() > UNDO_LIMIT {
			let drop = line.entries.len() - UNDO_LIMIT;
			line.entries.drain(0..drop);
			line.at -= drop;
		}
	}

	/// The document becomes `doc`: the revision goes up by one and the delta log learns it.
	fn set_state(&mut self, doc: Document, snap: Snap) {
		self.revision += 1;
		self.doc = doc;
		self.snap = snap.clone();
		self.log.push_back((self.revision, snap));
		while self.log.len() > DELTA_LIMIT {
			self.log.pop_front();
		}
	}

	/// The commit line's body: the changes forward and back, or the whole document when they cannot be told.
	fn commit_fields(&self, snap: &Snap) -> Vec<(&'static str, Value)> {
		match (snapshot::exact_diff(&self.snap, snap), snapshot::exact_diff(snap, &self.snap)) {
			(Some(forward), Some(back)) => vec![("changes", Value::Arr(forward.iter().map(snapshot::change_to_value).collect())), ("undo", Value::Arr(back.iter().map(snapshot::change_to_value).collect()))],
			_ => vec![("document", snap.document().root)],
		}
	}

	/// Commit `next` (when it differs) with a journal line; `told` rides on the line.
	fn commit(&mut self, label: &str, next: Document, told: Option<Vec<String>>, extra: Vec<(&'static str, Value)>) -> KernelResult<bool> {
		if next == self.doc {
			if let Some(told) = told {
				if told != self.told {
					self.write("told", vec![("revision", num(self.revision)), ("branch", Value::str(self.branch.clone())), ("told", Value::Arr(told.iter().map(|t| Value::str(t.clone())).collect()))])?;
					self.told = told;
				}
			}
			return Ok(false);
		}
		if self.journal.is_some() {
			let snap = Snap::of(&next, Some(&self.snap));
			let mut fields = vec![("label", Value::str(label)), ("revision", num(self.revision + 1)), ("branch", Value::str(self.branch.clone()))];
			fields.extend(extra);
			fields.extend(self.commit_fields(&snap));
			if let Some(told) = &told {
				fields.push(("told", Value::Arr(told.iter().map(|t| Value::str(t.clone())).collect())));
			}
			self.write("commit", fields)?;
		}
		self.commit_quiet(label, next);
		if let Some(told) = told {
			self.told = told;
		}
		Ok(true)
	}

	/// Run `edit` as one transaction: on `Ok` its changes are committed (the revision goes up by one when the
	/// document changed; an unchanged document keeps its revision), on `Err` the document is exactly as before.
	/// `label` names the transaction in the journal and in `tx list` ("eval", "patch", "open").
	pub fn transact<T>(&mut self, label: &str, edit: impl FnOnce(&mut Document) -> KernelResult<T>) -> KernelResult<T> {
		let mut next = self.doc.clone();
		let out = edit(&mut next)?;
		self.commit(label, next, None, vec![])?;
		Ok(out)
	}

	/// `transact`, where the edit also answers the fact identities its observation told: they are journaled with
	/// the commit (or on a line of their own when the document did not change).
	pub fn transact_told<T>(&mut self, label: &str, edit: impl FnOnce(&mut Document, &[String]) -> KernelResult<(T, Vec<String>)>) -> KernelResult<T> {
		let mut next = self.doc.clone();
		let (out, told) = edit(&mut next, &self.told)?;
		self.commit(label, next, Some(told), vec![])?;
		Ok(out)
	}

	fn checkpoint_quiet(&mut self, name: &str) -> CheckpointInfo {
		let info = CheckpointInfo { name: name.to_string(), revision: self.revision, branch: self.branch.clone() };
		let branch = self.branch.clone();
		self.checkpoints.retain(|c| !(c.info.name == name && c.info.branch == branch));
		self.checkpoints.push(Checkpoint { info: info.clone(), snap: self.snap.clone() });
		info
	}

	/// Remember the document as it is now under `name` (or under `cp-<n>`). A name used before on this branch
	/// moves to the new snapshot.
	pub fn checkpoint(&mut self, name: Option<&str>) -> KernelResult<CheckpointInfo> {
		let name = match name {
			Some(n) if !n.trim().is_empty() => n.to_string(),
			Some(_) => return Err(KernelError::new(ErrorCode::InvalidArgument, "a checkpoint's name is not empty").at_path("$.params.name")),
			None => format!("cp-{}", self.cp_counter + 1),
		};
		self.write("checkpoint", vec![("name", Value::str(name.clone())), ("revision", num(self.revision)), ("branch", Value::str(self.branch.clone()))])?;
		if name.starts_with("cp-") && name[3..].parse::<u64>().is_ok() {
			self.cp_counter = self.cp_counter.max(name[3..].parse::<u64>().unwrap_or(0));
		}
		Ok(self.checkpoint_quiet(&name))
	}

	/// The checkpoint `name` names (this branch's first), or the newest of this branch.
	fn find_checkpoint(&self, name: Option<&str>) -> KernelResult<Checkpoint> {
		let found = match name {
			Some(n) => self.checkpoints.iter().rev().find(|c| c.info.name == n && c.info.branch == self.branch).or_else(|| self.checkpoints.iter().rev().find(|c| c.info.name == n)),
			None => self.checkpoints.iter().rev().find(|c| c.info.branch == self.branch),
		};
		found.cloned().ok_or_else(|| match name {
			Some(n) => not_found(format!("no checkpoint {n}")),
			None => not_found(format!("no checkpoint on branch {}", self.branch)),
		})
	}

	/// Put the document back to the checkpoint `name` (or the newest one). Checkpoints made after it stay
	/// listed; the rollback itself can be undone. Answers the new revision.
	pub fn rollback(&mut self, name: Option<&str>) -> KernelResult<u64> {
		self.rollback_to(name).map(|_| self.revision)
	}

	/// `rollback`, answering the checkpoint it went back to.
	pub fn rollback_to(&mut self, name: Option<&str>) -> KernelResult<CheckpointInfo> {
		let cp = self.find_checkpoint(name)?;
		self.commit("rollback", cp.snap.document(), None, vec![("to", Value::str(cp.info.name.clone()))])?;
		Ok(cp.info)
	}

	/// The label of the transaction `undo` would take back.
	pub fn undo_label(&self) -> Option<&str> {
		let line = self.line();
		(line.at > 0).then(|| line.entries[line.at].label.as_str())
	}
	/// The label of the transaction `redo` would bring back.
	pub fn redo_label(&self) -> Option<&str> {
		let line = self.line();
		line.entries.get(line.at + 1).map(|e| e.label.as_str())
	}

	fn move_to(&mut self, at: usize) {
		let snap = {
			let line = self.line_mut();
			line.at = at;
			line.entries[at].snap.clone()
		};
		if !snap.same(&self.snap) {
			self.set_state(snap.document(), snap);
		}
	}

	fn undo_quiet(&mut self) -> KernelResult<u64> {
		let at = self.line().at;
		if at == 0 {
			return Err(not_found("nothing to undo"));
		}
		self.move_to(at - 1);
		Ok(self.revision)
	}
	fn redo_quiet(&mut self) -> KernelResult<u64> {
		let line = self.line();
		if line.at + 1 >= line.entries.len() {
			return Err(not_found("nothing to redo"));
		}
		let at = line.at + 1;
		self.move_to(at);
		Ok(self.revision)
	}

	/// The revision a move to place `at` of this branch gives.
	fn revision_after(&self, at: usize) -> u64 {
		if self.line().entries[at].snap.same(&self.snap) {
			self.revision
		} else {
			self.revision + 1
		}
	}

	/// Take back the last transaction of this branch. Answers the new revision.
	pub fn undo(&mut self) -> KernelResult<u64> {
		let at = self.line().at;
		if at == 0 {
			return Err(not_found("nothing to undo"));
		}
		self.write("undo", vec![("revision", num(self.revision_after(at - 1))), ("branch", Value::str(self.branch.clone()))])?;
		self.undo_quiet()
	}
	/// Bring back the transaction the last undo took back. Answers the new revision.
	pub fn redo(&mut self) -> KernelResult<u64> {
		let line = self.line();
		if line.at + 1 >= line.entries.len() {
			return Err(not_found("nothing to redo"));
		}
		let at = line.at + 1;
		self.write("redo", vec![("revision", num(self.revision_after(at))), ("branch", Value::str(self.branch.clone()))])?;
		self.redo_quiet()
	}

	fn branch_quiet(&mut self, name: &str) -> KernelResult<()> {
		if name.trim().is_empty() {
			return Err(KernelError::new(ErrorCode::InvalidArgument, "a branch's name is not empty").at_path("$.params.name"));
		}
		if self.lines.iter().any(|l| l.name == name) {
			return Err(KernelError::new(ErrorCode::InvalidArgument, format!("a branch {name} exists: switch to it, or name the new one otherwise")).at_path("$.params.name"));
		}
		let line = self.line();
		let entries = line.entries[..=line.at].to_vec();
		let at = line.at;
		self.lines.push(Line { name: name.to_string(), entries, at });
		self.branch = name.to_string();
		Ok(())
	}

	/// Start a branch `name` from the document as it is now and move to it. The new branch's undo history is the
	/// current one up to here.
	pub fn branch_from_here(&mut self, name: &str) -> KernelResult<()> {
		if name.trim().is_empty() || self.lines.iter().any(|l| l.name == name) {
			return self.branch_quiet(name);
		}
		self.write("branch", vec![("name", Value::str(name)), ("revision", num(self.revision)), ("branch", Value::str(name))])?;
		self.branch_quiet(name)
	}

	fn switch_quiet(&mut self, name: &str) -> KernelResult<u64> {
		let line = self.lines.iter().find(|l| l.name == name).ok_or_else(|| not_found(format!("no branch {name}")))?;
		let snap = line.entries[line.at].snap.clone();
		self.branch = name.to_string();
		if !snap.same(&self.snap) {
			self.set_state(snap.document(), snap);
		}
		Ok(self.revision)
	}

	/// Move to the branch `name`: the document becomes that branch's. Answers the new revision.
	pub fn switch(&mut self, name: &str) -> KernelResult<u64> {
		let line = self.lines.iter().find(|l| l.name == name).ok_or_else(|| not_found(format!("no branch {name}")))?;
		let revision = if line.entries[line.at].snap.same(&self.snap) { self.revision } else { self.revision + 1 };
		self.write("switch", vec![("name", Value::str(name)), ("revision", num(revision)), ("branch", Value::str(name))])?;
		self.switch_quiet(name)
	}

	/// Branches, checkpoints and undo depth.
	pub fn list(&self) -> KernelResult<TxList> {
		let line = self.line();
		Ok(TxList {
			branch: self.branch.clone(),
			branches: self.lines.iter().map(|l| l.name.clone()).collect(),
			checkpoints: self.checkpoints.iter().map(|c| c.info.clone()).collect(),
			undo_depth: line.at as u32,
			redo_depth: (line.entries.len() - 1 - line.at) as u32,
		})
	}

	/// What changed since revision `since` (`since` equal to the current revision: no changes).
	pub fn delta(&self, since: u64) -> KernelResult<Delta> {
		if since > self.revision {
			return Err(KernelError::new(ErrorCode::InvalidArgument, format!("revision {since} is after the current revision {}", self.revision)).at_path("$.params.since"));
		}
		if since == self.revision {
			return Ok(Delta { from: since, to: self.revision, changes: vec![], document: None });
		}
		let changes = self.log.iter().find(|(r, _)| *r == since).and_then(|(_, snap)| snapshot::exact_diff(snap, &self.snap));
		Ok(match changes {
			Some(changes) => Delta { from: since, to: self.revision, changes, document: None },
			None => Delta { from: since, to: self.revision, changes: vec![], document: Some(self.doc.root.clone()) },
		})
	}

	/// Start the journal again from the document as it is now: a new `open` line; the history before it (undo,
	/// redo, other branches, checkpoints) is gone from the store and from what a replay rebuilds.
	pub fn compact(&mut self) -> KernelResult<()> {
		if self.journal.is_some() {
			self.start_journal()?;
			self.write("open", vec![("revision", num(self.revision)), ("branch", Value::str(self.branch.clone())), ("document", self.doc.root.clone())])?;
		}
		self.lines = vec![Line { name: self.branch.clone(), entries: vec![Entry { snap: self.snap.clone(), label: "open".into() }], at: 0 }];
		self.checkpoints.clear();
		self.log.clear();
		self.log.push_back((self.revision, self.snap.clone()));
		Ok(())
	}

	/// The current snapshot (shared records), for measuring what a snapshot costs.
	pub fn snapshot(&self) -> &Snap {
		&self.snap
	}
}

#[cfg(test)]
mod tests {
	use super::*;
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

	#[test]
	fn undo_rollback_and_branches_move_the_document_and_never_lower_the_revision() {
		let mut store = Store::new(Document::new_project(Form::Box));
		let set = |store: &mut Store, name: &str| store.transact("patch", |doc| { doc.root.set("name", Value::str(name)); Ok(()) }).unwrap();
		set(&mut store, "a");
		store.checkpoint(Some("A")).unwrap();
		set(&mut store, "b");
		assert_eq!(store.undo_label(), Some("patch"));
		assert_eq!(store.undo().unwrap(), 4);
		assert_eq!(store.doc().root.get("name"), Some(&Value::str("a")));
		assert_eq!(store.redo().unwrap(), 5);
		assert_eq!(store.rollback(None).unwrap(), 6);
		assert_eq!(store.doc().root.get("name"), Some(&Value::str("a")));
		store.branch_from_here("alt").unwrap();
		set(&mut store, "c");
		assert_eq!(store.switch("main").unwrap(), 8);
		assert_eq!(store.doc().root.get("name"), Some(&Value::str("a")));
		let list = store.list().unwrap();
		assert_eq!((list.branches.clone(), list.checkpoints.len(), list.undo_depth), (vec!["main".to_string(), "alt".to_string()], 1, 3));
	}

}
