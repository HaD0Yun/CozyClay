//! The agent's JSON-lines protocol. Both the standalone CLI and the desktop window
//! serve it over pipes, with a separate session and renderer per child process.
use std::io::{BufRead, Write};

use cc_doc::Value;
use cc_kernel::Kernel;

/// A session name that can be a folder name: letters, digits, dot, dash, underscore, not only dots.
fn folder_name(name: &str) -> bool {
	!name.is_empty() && name.len() <= 128 && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && name.chars().any(|c| c != '.')
}

/// With a root, a `new` or `open` without a journal gets `<root>/<session>`.
fn with_root(line: &str, root: Option<&str>) -> Result<String, String> {
	let Some(root) = root else { return Ok(line.to_string()) };
	let Ok(mut request) = cc_doc::json::parse(line) else { return Ok(line.to_string()) };
	let method = request.get("method").and_then(Value::as_str).unwrap_or("");
	if method != "new" && method != "open" {
		return Ok(line.to_string());
	}
	let session = request.get("session").and_then(Value::as_str).or_else(|| request.path(&["params", "session"]).and_then(Value::as_str)).unwrap_or("").to_string();
	let has_journal = request.path(&["params", "journal"]).is_some_and(|v| !v.is_null());
	if has_journal {
		return Ok(line.to_string());
	}
	if !folder_name(&session) {
		let id = request.get("id").cloned().unwrap_or(Value::Null);
		let error = Value::obj(vec![("code", Value::str("INVALID_ARGUMENT")), ("message", Value::str("with --root a session name is a folder name: letters, digits, dot, dash, underscore")), ("path", Value::str("$.session"))]);
		return Err(Value::obj(vec![("id", id), ("ok", Value::Bool(false)), ("error", error)]).to_json());
	}
	let dir = std::path::Path::new(root).join(&session).to_string_lossy().into_owned();
	if !matches!(request.get("params"), Some(Value::Obj(_))) {
		request.set("params", Value::obj(Vec::<(String, Value)>::new()));
	}
	if let Some(params) = request.get_mut("params") {
		params.set("journal", Value::str(dir));
	}
	Ok(request.to_json())
}

/// Run `serve [--root dir]` until the client closes stdin.
pub fn serve(args: &[String]) -> i32 {
	let root = match args {
		[] => None,
		[flag, path] if flag == "--root" => Some(path.as_str()),
		_ => {
			eprintln!("usage: serve [--root <dir>]");
			return 2;
		}
	};
	#[cfg(feature = "studio")]
	crate::pictures::install();
	let mut kernel = Kernel::new();
	let stdin = std::io::stdin();
	let mut stdout = std::io::stdout();
	for line in stdin.lock().lines() {
		let Ok(line) = line else { break };
		if line.trim().is_empty() {
			continue;
		}
		let response = match with_root(&line, root) {
			Ok(line) => kernel.handle(&line),
			Err(refusal) => refusal,
		};
		if writeln!(stdout, "{response}").and_then(|_| stdout.flush()).is_err() {
			break;
		}
	}
	0
}

#[cfg(test)]
mod tests {
	use super::{folder_name, with_root};

	#[test]
	fn a_root_gives_new_and_open_a_journal() {
		let line = r#"{"id":1,"method":"new","session":"run-1"}"#;
		let out = with_root(line, Some("/tmp/k")).unwrap();
		assert!(out.contains(r#""journal":"/tmp/k/run-1""#), "{out}");
		let given = r#"{"method":"open","session":"a","params":{"journal":"/x","text":"{}"}}"#;
		assert_eq!(with_root(given, Some("/tmp/k")).unwrap(), given);
		let eval = r#"{"method":"eval","session":"a","params":{"script":"x = 1"}}"#;
		assert_eq!(with_root(eval, Some("/tmp/k")).unwrap(), eval);
		assert_eq!(with_root(line, None).unwrap(), line);
		let refused = with_root(r#"{"id":7,"method":"new","session":"../up"}"#, Some("/tmp/k")).unwrap_err();
		assert!(refused.contains(r#""id":7"#) && refused.contains("INVALID_ARGUMENT"), "{refused}");
		assert!(!folder_name("..") && !folder_name("") && !folder_name("a/b") && folder_name("ep.024_a-1"));
	}
}
