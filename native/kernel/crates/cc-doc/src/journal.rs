//! The journal on disk (CONTRACT.md, "Journal format"): one directory per session, an append-only file of JSON
//! lines. Native only; a page hands the store its own `JournalSink`.
//!
//! A line is written with one write call and flushed before the call answers. A crash can leave the last line cut:
//! `open` gives back only whole lines and cuts the file back to its last whole line, so the next line starts on a
//! line of its own and the journal stays readable.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;

use crate::error::{ErrorCode, KernelError, KernelResult};
use crate::store::JournalSink;

/// The file inside a journal directory that holds the lines.
pub const JOURNAL_FILE: &str = "journal.jsonl";
/// The first line of every journal: `{"journal":"cozykernel","version":1}`.
pub const JOURNAL_VERSION: u32 = 1;

/// A journal file a store appends to.
pub struct FileJournal {
	path: String,
	file: File,
}

fn io(what: &str, path: &str, e: std::io::Error) -> KernelError {
	KernelError::new(ErrorCode::Io, format!("cannot {what} {path}: {e}"))
}

impl FileJournal {
	/// Open the journal in directory `dir` (made when missing) and return it with the whole lines it already
	/// holds, oldest first, for `Store::replay`. Every append is flushed to the file before it returns.
	pub fn open(dir: &str) -> KernelResult<(FileJournal, Vec<String>)> {
		fs::create_dir_all(dir).map_err(|e| io("make the journal directory", dir, e))?;
		let path: PathBuf = [dir, JOURNAL_FILE].iter().collect();
		let shown = path.display().to_string();
		let mut bytes = Vec::new();
		if path.exists() {
			File::open(&path).and_then(|mut f| f.read_to_end(&mut bytes)).map_err(|e| io("read", &shown, e))?;
		}
		// only whole lines count; a cut tail (a crash while writing) is cut off the file too
		let whole = bytes.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
		if whole != bytes.len() {
			let file = OpenOptions::new().write(true).open(&path).map_err(|e| io("open", &shown, e))?;
			file.set_len(whole as u64).map_err(|e| io("cut the broken last line of", &shown, e))?;
			file.sync_all().map_err(|e| io("sync", &shown, e))?;
		}
		let text = String::from_utf8_lossy(&bytes[..whole]).to_string();
		let lines: Vec<String> = text.split('\n').filter(|l| !l.is_empty()).map(str::to_string).collect();
		let file = OpenOptions::new().create(true).append(true).open(&path).map_err(|e| io("open", &shown, e))?;
		Ok((FileJournal { path: shown, file }, lines))
	}

	pub fn path(&self) -> &str {
		&self.path
	}
}

impl JournalSink for FileJournal {
	fn append(&mut self, line: &str) -> KernelResult<()> {
		if line.contains('\n') {
			return Err(KernelError::new(ErrorCode::Io, "a journal line holds no newline"));
		}
		let mut bytes = Vec::with_capacity(line.len() + 1);
		bytes.extend_from_slice(line.as_bytes());
		bytes.push(b'\n');
		self.file.write_all(&bytes).map_err(|e| io("write", &self.path, e))?;
		self.file.flush().map_err(|e| io("flush", &self.path, e))
	}
}
