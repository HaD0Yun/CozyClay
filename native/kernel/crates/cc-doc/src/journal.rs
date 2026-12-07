//! The journal on disk (CONTRACT.md, "Journal format"): one directory per session, an append-only file of JSON
//! lines. Native only; a page hands the store its own `JournalSink`. Core lane.

use crate::error::{KernelError, KernelResult};
use crate::store::JournalSink;

/// The file inside a journal directory that holds the lines.
pub const JOURNAL_FILE: &str = "journal.jsonl";
/// The first line of every journal: `{"journal":"cozykernel","version":1}`.
pub const JOURNAL_VERSION: u32 = 1;

/// A journal file a store appends to.
pub struct FileJournal {
	#[allow(dead_code)]
	path: String,
}

impl FileJournal {
	/// Open the journal in directory `dir` (made when missing) and return it with the whole lines it already
	/// holds, oldest first, for `Store::replay`. Every append is flushed to the file before it returns.
	pub fn open(_dir: &str) -> KernelResult<(FileJournal, Vec<String>)> {
		Err(KernelError::not_built("cc_doc::journal::FileJournal::open"))
	}
}

impl JournalSink for FileJournal {
	fn append(&mut self, _line: &str) -> KernelResult<()> {
		Err(KernelError::not_built("cc_doc::journal::FileJournal::append"))
	}
}
