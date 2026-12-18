//! The store against a naive model that keeps a whole copy of the document for every state: thousands of random
//! sequences of edits, failed edits, checkpoints, rollbacks, undo, redo, branches and switches give the same
//! document, revision, branch, checkpoints and undo depth after every step; every delta applied to the document of
//! its `from` revision gives the current document; and replaying the journal lines gives the same store.

use cc_doc::json::Value;
use cc_doc::model::{Document, Form};
use cc_doc::snapshot;
use cc_doc::store::{CheckpointInfo, MemoryJournal, Store, TxList, UNDO_LIMIT};
use cc_doc::{ErrorCode, KernelError};

struct Rng(u64);
impl Rng {
	fn next(&mut self) -> u64 {
		self.0 ^= self.0 << 13;
		self.0 ^= self.0 >> 7;
		self.0 ^= self.0 << 17;
		self.0
	}
	fn below(&mut self, n: u64) -> u64 {
		self.next() % n
	}
	fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
		items[self.below(items.len() as u64) as usize]
	}
}

/// The naive model: whole copies everywhere.
struct Model {
	doc: Document,
	revision: u64,
	branch: String,
	lines: Vec<(String, Vec<(Document, String)>, usize)>,
	checkpoints: Vec<(CheckpointInfo, Document)>,
	cp_counter: u64,
	docs_at: Vec<(u64, Document)>,
}

impl Model {
	fn new(doc: Document) -> Model {
		Model { doc: doc.clone(), revision: 1, branch: "main".into(), lines: vec![("main".into(), vec![(doc.clone(), "open".into())], 0)], checkpoints: vec![], cp_counter: 0, docs_at: vec![(1, doc)] }
	}
	fn line(&mut self) -> &mut (String, Vec<(Document, String)>, usize) {
		let b = self.branch.clone();
		self.lines.iter_mut().find(|l| l.0 == b).unwrap()
	}
	fn become_doc(&mut self, doc: Document) {
		if doc != self.doc {
			self.revision += 1;
			self.doc = doc.clone();
			self.docs_at.push((self.revision, doc));
		}
	}
	fn commit(&mut self, label: &str, doc: Document) {
		if doc == self.doc {
			return;
		}
		self.become_doc(doc.clone());
		let line = self.line();
		line.1.truncate(line.2 + 1);
		line.1.push((doc, label.into()));
		line.2 += 1;
		if line.1.len() > UNDO_LIMIT {
			let drop = line.1.len() - UNDO_LIMIT;
			line.1.drain(0..drop);
			line.2 -= drop;
		}
	}
	fn list(&self) -> TxList {
		let line = self.lines.iter().find(|l| l.0 == self.branch).unwrap();
		TxList { branch: self.branch.clone(), branches: self.lines.iter().map(|l| l.0.clone()).collect(), checkpoints: self.checkpoints.iter().map(|c| c.0.clone()).collect(), undo_depth: line.2 as u32, redo_depth: (line.1.len() - 1 - line.2) as u32 }
	}
}

fn scene_list<'a>(doc: &'a mut Document, path: &[&str]) -> &'a mut Vec<Value> {
	let mut at = doc.scene_mut().unwrap();
	for key in path {
		if at.get(key).map(Value::is_null).unwrap_or(true) {
			at.set(key, if *key == "shotDocument" { Value::obj(vec![("version", Value::num(8.0)), ("frameCount", Value::num(360.0)), ("waypoints", Value::Arr(vec![])), ("shots", Value::Arr(vec![]))]) } else { Value::Arr(vec![]) });
		}
		at = at.get_mut(key).unwrap();
	}
	at.as_arr_mut().unwrap()
}

/// One random edit of a document (the same edit for store and model).
fn edit(doc: &mut Document, rng: &mut Rng, counter: &mut u64) {
	*counter += 1;
	let k = *counter;
	match rng.below(11) {
		0 | 1 => scene_list(doc, &["objects"]).push(Value::obj(vec![("id", Value::str(format!("o{k}"))), ("name", Value::str("box")), ("x", Value::num(k as f64))])),
		2 | 3 => {
			let list = scene_list(doc, &["objects"]);
			if !list.is_empty() {
				let i = rng.below(list.len() as u64) as usize;
				list[i].set("x", Value::num(rng.below(100) as f64 / 10.0));
			}
		}
		4 => {
			let list = scene_list(doc, &["objects"]);
			if !list.is_empty() {
				let i = rng.below(list.len() as u64) as usize;
				list.remove(i);
			}
		}
		5 => {
			let list = scene_list(doc, &["objects"]);
			if list.len() > 1 {
				let r = list.remove(0);
				list.push(r);
			}
		}
		6 => scene_list(doc, &["stage", "characters"]).push(Value::obj(vec![("id", Value::str(format!("c{k}"))), ("model", Value::str("proxy-figure"))])),
		7 => scene_list(doc, &["shotDocument", "shots"]).push(Value::obj(vec![("id", Value::str(format!("s{k}"))), ("startFrame", Value::num(k as f64))])),
		8 => doc.scene_mut().unwrap().get_mut("stage").unwrap().set("shotAspect", Value::str(rng.pick(&["16:9", "2.39:1", "1:1"]))),
		9 => doc.root.set("name", Value::str(format!("project {}", rng.below(4)))),
		_ => {
			let block = Value::obj(vec![("version", Value::num(1.0)), ("counters", Value::obj(vec![("sculpt", Value::num(k as f64))])), ("names", Value::Arr(vec![Value::obj(vec![("name", Value::str(format!("n{}", rng.below(3)))), ("id", Value::str("x"))])])), ("vars", Value::Arr(vec![])), ("macros", Value::Arr(vec![]))]);
			doc.scene_mut().unwrap().get_mut("stage").unwrap().set("kernel", block);
		}
	}
}

fn same_outcome<T: PartialEq + std::fmt::Debug>(a: Result<T, KernelError>, b: Result<T, ErrorCode>, what: &str) {
	match (a, b) {
		(Ok(x), Ok(y)) => assert_eq!(x, y, "{what}"),
		(Err(e), Err(code)) => assert_eq!(e.code, code, "{what}: {}", e.message),
		(a, b) => panic!("{what}: store {a:?} model {b:?}"),
	}
}

fn check(store: &Store, model: &Model, step: &str) {
	assert_eq!(store.doc(), &model.doc, "{step}: document");
	assert_eq!(store.revision(), model.revision, "{step}: revision");
	assert_eq!(store.branch(), model.branch, "{step}: branch");
	assert_eq!(store.list().unwrap(), model.list(), "{step}: tx list");
}

fn run_sequence(seed: u64, steps: usize) -> (usize, usize, usize) {
	let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
	let journal = MemoryJournal::default();
	let lines = journal.lines.clone();
	let mut store = Store::with_journal(Document::new_project(Form::Box), Box::new(journal));
	store.start_journal().unwrap();
	let mut model = Model::new(Document::new_project(Form::Box));
	let (mut counter, mut deltas, mut whole) = (0u64, 0usize, 0usize);
	let names = ["a", "b", "c"];
	for step in 0..steps {
		let label = format!("seed {seed} step {step}");
		match rng.below(14) {
			0..=4 => {
				let sub = rng.next() | 1;
				let start = counter;
				let mut next = model.doc.clone();
				let mut c1 = start;
				edit(&mut next, &mut Rng(sub), &mut c1);
				let mut c2 = start;
				store.transact("patch", |doc| { edit(doc, &mut Rng(sub), &mut c2); Ok(()) }).unwrap();
				counter = c1;
				model.commit("patch", next);
			}
			5 => {
				// an edit that fails after changing the document: nothing lands
				let result: Result<(), KernelError> = store.transact("eval", |doc| { doc.root.set("name", Value::str("never")); Err(KernelError::new(ErrorCode::Script, "no")) });
				assert!(result.is_err());
			}
			6 => {
				let name = if rng.below(2) == 0 { None } else { Some(rng.pick(&names)) };
				let got = store.checkpoint(name);
				let n = match name {
					Some(n) => n.to_string(),
					None => {
						model.cp_counter += 1;
						format!("cp-{}", model.cp_counter)
					}
				};
				let info = CheckpointInfo { name: n.clone(), revision: model.revision, branch: model.branch.clone() };
				let b = model.branch.clone();
				model.checkpoints.retain(|c| !(c.0.name == n && c.0.branch == b));
				model.checkpoints.push((info.clone(), model.doc.clone()));
				same_outcome(got, Ok(info), &label);
			}
			7 => {
				let name = if rng.below(2) == 0 { None } else { Some(rng.pick(&names)) };
				let got = store.rollback(name);
				let b = model.branch.clone();
				let found = match name {
					Some(n) => model.checkpoints.iter().rev().find(|c| c.0.name == n && c.0.branch == b).or_else(|| model.checkpoints.iter().rev().find(|c| c.0.name == n)),
					None => model.checkpoints.iter().rev().find(|c| c.0.branch == b),
				}
				.map(|c| c.1.clone());
				let want = match found {
					Some(doc) => {
						model.commit("rollback", doc);
						Ok(model.revision)
					}
					None => Err(ErrorCode::NotFound),
				};
				same_outcome(got, want, &label);
			}
			8 | 9 => {
				let undo = rng.below(2) == 0;
				let got = if undo { store.undo() } else { store.redo() };
				let line = model.line();
				let target = if undo { line.2.checked_sub(1) } else { Some(line.2 + 1).filter(|t| *t < line.1.len()) };
				let want = match target {
					Some(t) => {
						line.2 = t;
						let doc = line.1[t].0.clone();
						model.become_doc(doc);
						Ok(model.revision)
					}
					None => Err(ErrorCode::NotFound),
				};
				same_outcome(got, want, &label);
			}
			10 => {
				let name = rng.pick(&["x", "y", "main"]);
				let got = store.branch_from_here(name);
				let want = if model.lines.iter().any(|l| l.0 == name) {
					Err(ErrorCode::InvalidArgument)
				} else {
					let line = model.lines.iter().find(|l| l.0 == model.branch).unwrap();
					let copy = (name.to_string(), line.1[..=line.2].to_vec(), line.2);
					model.lines.push(copy);
					model.branch = name.to_string();
					Ok(())
				};
				same_outcome(got, want, &label);
			}
			11 => {
				let name = rng.pick(&["x", "y", "main", "nope"]);
				let got = store.switch(name);
				let want = match model.lines.iter().find(|l| l.0 == name) {
					Some(line) => {
						let doc = line.1[line.2].0.clone();
						model.branch = name.to_string();
						model.become_doc(doc);
						Ok(model.revision)
					}
					None => Err(ErrorCode::NotFound),
				};
				same_outcome(got, want, &label);
			}
			_ => {
				// a delta from a revision this sequence saw, applied to that revision's document
				let (from, doc) = model.docs_at[rng.below(model.docs_at.len() as u64) as usize].clone();
				let delta = store.delta(from).unwrap();
				if delta.document.is_some() {
					whole += 1;
				}
				let got = match &delta.document {
					Some(doc) => Document::from_value(doc.clone()).unwrap(),
					None => {
						let mut d = doc.clone();
						snapshot::apply(&mut d, &delta.changes);
						d
					}
				};
				assert_eq!(got, model.doc, "{label}: delta from {from}");
				assert_eq!((delta.from, delta.to), (from, model.revision));
				deltas += 1;
			}
		}
		check(&store, &model, &label);
	}
	// the journal gives the same store back
	let replayed = Store::replay(&lines.borrow(), None).unwrap_or_else(|e| panic!("seed {seed}: replay: {e}"));
	check(&replayed, &model, &format!("seed {seed} replay"));
	let n = lines.borrow().len();
	(n, deltas, whole)
}

#[test]
fn thousands_of_random_sequences_match_the_naive_model_and_replay() {
	let (mut lines, mut deltas, mut steps, mut wholes) = (0, 0, 0, 0);
	for seed in 1..=2000u64 {
		let n = 10 + (seed % 50) as usize;
		let (l, d, w) = run_sequence(seed, n);
		lines += l;
		deltas += d;
		wholes += w;
		steps += n;
	}
	println!("store model: 2000 sequences, {steps} steps, {deltas} deltas checked ({wholes} as the whole document), {lines} journal lines replayed");
}

#[test]
fn long_sequences_pass_the_undo_limit_and_still_match() {
	for seed in [7u64, 8, 9] {
		run_sequence(seed, 900);
	}
}

#[test]
fn a_cut_last_line_is_dropped_and_another_broken_line_is_an_error() {
	let journal = MemoryJournal::default();
	let lines = journal.lines.clone();
	let mut store = Store::with_journal(Document::new_project(Form::Box), Box::new(journal));
	store.transact("patch", |doc| { doc.root.set("name", Value::str("one")); Ok(()) }).unwrap();
	store.transact("patch", |doc| { doc.root.set("name", Value::str("two")); Ok(()) }).unwrap();
	let mut cut = lines.borrow().clone();
	let last = cut.pop().unwrap();
	cut.push(last[..last.len() / 2].to_string());
	let back = Store::replay(&cut, None).unwrap();
	assert_eq!((back.revision(), back.doc().root.get("name")), (2, Some(&Value::str("one"))));
	let mut broken = lines.borrow().clone();
	broken[2] = "{".into();
	assert_eq!(Store::replay(&broken, None).err().map(|e| e.code), Some(ErrorCode::Io));
}
