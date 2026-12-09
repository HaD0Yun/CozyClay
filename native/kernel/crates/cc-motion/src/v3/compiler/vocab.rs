//! src/motion3/compiler/vocab.js, the part this lane's modules read: the "did you mean" suggestion (bones.rs). The
//! channel tables are the compiler lane's.

/// Levenshtein distance over UTF-16 code units, for "did you mean" suggestions.
fn edit_distance(a: &[u16], b: &[u16]) -> usize {
	let mut d: Vec<Vec<usize>> = (0..=a.len()).map(|i| { let mut row = vec![0; b.len() + 1]; row[0] = i; row }).collect();
	for j in 1..=b.len() {
		d[0][j] = j;
	}
	for i in 1..=a.len() {
		for j in 1..=b.len() {
			d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + if a[i - 1] == b[j - 1] { 0 } else { 1 });
		}
	}
	d[a.len()][b.len()]
}

/// `; did you mean "<best>"?` for the nearest option within max_d edits (default max(3, floor(len / 3))), else "".
pub fn did_you_mean(name: &str, options: &[String], max_d: Option<usize>) -> String {
	let a: Vec<u16> = name.encode_utf16().collect();
	let max_d = max_d.unwrap_or_else(|| 3.max(a.len() / 3));
	let mut best: Option<&String> = None;
	let mut best_d = usize::MAX;
	for o in options {
		let d = edit_distance(&a, &o.encode_utf16().collect::<Vec<_>>());
		if d < best_d {
			best = Some(o);
			best_d = d;
		}
	}
	match best {
		// `best && ...`: an empty option is falsy in the JS
		Some(b) if !b.is_empty() && best_d <= max_d => format!("; did you mean \"{b}\"?"),
		_ => String::new(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn suggests_the_nearest() {
		let names: Vec<String> = ["Hips", "LeftHand", "RightHand"].iter().map(|s| s.to_string()).collect();
		assert_eq!(did_you_mean("LeftHnd", &names, None), "; did you mean \"LeftHand\"?");
		assert_eq!(did_you_mean("zzzzzzzzzzzz", &names, None), "");
	}
}
