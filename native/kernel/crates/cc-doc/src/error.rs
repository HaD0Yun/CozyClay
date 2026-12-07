//! The one error every kernel call answers with (CONTRACT.md, "Error model").

use crate::json::Value;

/// What went wrong, as a stable code a caller can branch on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
	/// The function is part of the contract and its body is not written yet.
	NotBuilt,
	/// The text is not JSON, or not a project document this kernel reads.
	InvalidDocument,
	/// A request field is missing, of the wrong type or out of range.
	InvalidArgument,
	/// A scene script failed; `line` names the line. The document is unchanged.
	Script,
	/// A named record, checkpoint, branch or session does not exist.
	NotFound,
	/// The request names a revision or branch state that is no longer current.
	Conflict,
	/// The kernel carries this record or field but does not interpret it in this round.
	Unsupported,
	/// A file or the journal could not be read or written (native only).
	Io,
}

impl ErrorCode {
	/// The code as it travels in JSON.
	pub fn as_str(self) -> &'static str {
		match self {
			ErrorCode::NotBuilt => "NOT_BUILT",
			ErrorCode::InvalidDocument => "INVALID_DOCUMENT",
			ErrorCode::InvalidArgument => "INVALID_ARGUMENT",
			ErrorCode::Script => "SCRIPT",
			ErrorCode::NotFound => "NOT_FOUND",
			ErrorCode::Conflict => "CONFLICT",
			ErrorCode::Unsupported => "UNSUPPORTED",
			ErrorCode::Io => "IO",
		}
	}
}

/// An error value. No kernel function panics on bad input; it returns one of these.
#[derive(Clone, Debug, PartialEq)]
pub struct KernelError {
	pub code: ErrorCode,
	pub message: String,
	/// 1-based line of the scene script, for `ErrorCode::Script`.
	pub line: Option<u32>,
	/// The request or document path the error is about (`$.params.frame`, `objects[sculpt-k3].x`).
	pub path: Option<String>,
}

impl KernelError {
	pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
		KernelError { code, message: message.into(), line: None, path: None }
	}
	/// The error a contract function returns until its lane writes it. `what` names the function.
	pub fn not_built(what: &str) -> Self {
		KernelError::new(ErrorCode::NotBuilt, format!("{what} is not built yet"))
	}
	pub fn at_line(mut self, line: u32) -> Self {
		self.line = Some(line);
		self
	}
	pub fn at_path(mut self, path: impl Into<String>) -> Self {
		self.path = Some(path.into());
		self
	}
	/// `{ "code", "message", "line"?, "path"? }`.
	pub fn to_value(&self) -> Value {
		let mut fields = vec![
			("code".to_string(), Value::Str(self.code.as_str().to_string())),
			("message".to_string(), Value::Str(self.message.clone())),
		];
		if let Some(line) = self.line {
			fields.push(("line".to_string(), Value::Num(line as f64)));
		}
		if let Some(path) = &self.path {
			fields.push(("path".to_string(), Value::Str(path.clone())));
		}
		Value::Obj(fields)
	}
}

impl core::fmt::Display for KernelError {
	fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
		match self.line {
			Some(line) => write!(f, "{} line {}: {}", self.code.as_str(), line, self.message),
			None => write!(f, "{}: {}", self.code.as_str(), self.message),
		}
	}
}

impl std::error::Error for KernelError {}

pub type KernelResult<T> = Result<T, KernelError>;
