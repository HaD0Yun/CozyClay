//! A journal outlives a process killed while it writes: a child process commits as fast as it can into a file
//! journal and is killed (SIGKILL) at a varying moment; the journal opened again always replays, gives a state the
//! child committed (step k: name "step k" and k objects), and a cut tail is cut off so later lines stay readable.
//! A kill does not cut a line on this system (one write call per line); half a line is also written by hand after
//! every other kill, as a split write or a full disk would leave it.

use std::process::{Command, Stdio};
use std::time::Duration;

use cc_doc::journal::{FileJournal, JOURNAL_FILE};
use cc_doc::json::Value;
use cc_doc::model::{Document, Form};
use cc_doc::store::Store;

fn big_object(k: usize) -> Value {
	// a record of a few kilobytes, so a write takes long enough to be cut now and then
	Value::obj(vec![("id", Value::str(format!("o{k}"))), ("name", Value::str("x".repeat(3000))), ("x", Value::num(k as f64))])
}

#[test]
#[ignore = "run by journal_survives_a_kill_mid_write as a child process"]
fn journal_writer_child() {
	let dir = std::env::var("COZY_JOURNAL_DIR").unwrap();
	let (journal, lines) = FileJournal::open(&dir).unwrap();
	let mut store = Store::continue_journal(Document::new_project(Form::Box), Box::new(journal), &lines).unwrap();
	let first = store.doc().objects().len() + 1;
	for k in first..200000usize {
		store
			.transact("patch", |doc| {
				doc.root.set("name", Value::str(format!("step {k}")));
				doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap().push(big_object(k));
				Ok(())
			})
			.unwrap();
	}
}

fn check(dir: &str) -> (usize, bool) {
	let path = format!("{dir}/{JOURNAL_FILE}");
	let raw = std::fs::read(&path).unwrap_or_default();
	let had_cut = !raw.is_empty() && *raw.last().unwrap() != b'\n';
	let (_journal, lines) = FileJournal::open(dir).unwrap();
	let after = std::fs::read(&path).unwrap_or_default();
	assert!(after.is_empty() || *after.last().unwrap() == b'\n', "the file ends on a whole line after open");
	if lines.len() < 2 {
		return (0, had_cut);
	}
	let store = Store::replay(&lines, None).unwrap_or_else(|e| panic!("{dir}: {e}"));
	let objects = store.doc().objects().len();
	let name = store.doc().root.get("name").and_then(Value::as_str).unwrap_or("").to_string();
	if objects > 0 {
		assert_eq!(name, format!("step {objects}"), "a committed state");
	}
	assert_eq!(store.revision() as usize, objects + 1);
	(objects, had_cut)
}

#[test]
fn journal_survives_a_kill_mid_write() {
	let exe = std::env::current_exe().unwrap();
	let root = std::env::temp_dir().join(format!("cozy-journal-kill-{}", std::process::id()));
	let (mut cuts, mut runs, mut total) = (0, 0, 0);
	for round in 0..12u64 {
		let dir = root.join(format!("r{round}"));
		let dir = dir.to_str().unwrap().to_string();
		// two kills on the same journal: the second process continues from the first one's lines
		let mut before = 0;
		for again in 0..2u64 {
			let mut child = Command::new(&exe).args(["--exact", "journal_writer_child", "--ignored", "--nocapture"]).env("COZY_JOURNAL_DIR", &dir).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
			std::thread::sleep(Duration::from_millis(40 + (round * 37 + again * 53) % 160));
			child.kill().unwrap();
			child.wait().unwrap();
			if round % 2 == 1 {
				// what a kill during a write that the system split, or a full disk, leaves: half a line
				use std::io::Write;
				let mut f = std::fs::OpenOptions::new().append(true).open(format!("{dir}/{JOURNAL_FILE}")).unwrap();
				f.write_all(br#"{"n":999999,"kind":"commit","label":"patch","revision":5,"branch":"ma"#).unwrap();
			}
			let (objects, cut) = check(&dir);
			assert!(objects >= before, "a later run continued from the earlier lines");
			before = objects;
			runs += 1;
			total += objects;
			if cut {
				cuts += 1;
			}
		}
	}
	let _ = std::fs::remove_dir_all(&root);
	println!("journal kill: {runs} kills, {cuts} left a cut last line, {total} commits replayed in all");
	assert!(runs == 24);
}

/// A process killed between the journal's header and its first document (or while it wrote that document, the
/// longest line of a journal) leaves a header alone. The next process starts the journal's document itself, and
/// the one after it replays past the two headers.
#[test]
fn a_journal_killed_before_its_first_document_opens_again() {
	use std::io::Write;
	let dir = std::env::temp_dir().join(format!("cozy-journal-header-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	let dir = dir.to_str().unwrap().to_string();
	let mut f = std::fs::File::create(format!("{dir}/{JOURNAL_FILE}")).unwrap();
	f.write_all(b"{\"journal\":\"cozykernel\",\"version\":1}\n{\"n\":1,\"kind\":\"open\",\"revision\":1,\"branch\":\"main\",\"document\":{\"app\":\"cozy").unwrap();
	drop(f);
	let (journal, lines) = FileJournal::open(&dir).unwrap();
	assert_eq!(lines.len(), 1, "the cut document line is cut off; the header stays");
	let mut store = Store::continue_journal(Document::new_project(Form::Box), Box::new(journal), &lines).unwrap();
	store.transact("patch", |doc| { doc.root.set("name", Value::str("after the kill")); Ok(()) }).unwrap();
	store.checkpoint(Some("kept")).unwrap();
	drop(store);
	let (journal, lines) = FileJournal::open(&dir).unwrap();
	let again = Store::continue_journal(Document::new_project(Form::Box), Box::new(journal), &lines).unwrap();
	assert_eq!((again.revision(), again.doc().root.get("name")), (2, Some(&Value::str("after the kill"))));
	assert_eq!(again.list().unwrap().checkpoints.len(), 1);
	let _ = std::fs::remove_dir_all(&dir);
}
