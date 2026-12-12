//! The trace harness on itself (no port needed): every sample of every traced function decodes, and its recorded
//! result compares the same with itself and differs from itself with one number moved past the tolerance.
//!   CC_POSE_TRACES=<traces dir> cargo test -j 2 -p cc-pose --test harness -- --nocapture
use cc_doc::json::{self, Value};
use cc_pose::trace::{decode, same, Bins, TVal};
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
	for e in std::fs::read_dir(dir).unwrap().flatten() {
		let p = e.path();
		if p.is_dir() {
			files(&p, out);
		} else if p.extension().is_some_and(|x| x == "json") && p.file_name().unwrap() != "index.json" {
			out.push(p);
		}
	}
}

/// The value with its first number moved by 1e-3 relative (past the 1e-5 rule), or None when it holds no number.
fn nudge(v: &TVal) -> Option<TVal> {
	match v {
		TVal::Num(n) if n.is_finite() => Some(TVal::Num(n + 1e-3 * n.abs().max(1.0))),
		TVal::V3(a) => Some(TVal::V3([a[0] + 1e-3 * a[0].abs().max(1.0), a[1], a[2]])),
		TVal::Quat(a) => Some(TVal::Quat([a[0] + 1e-3, a[1], a[2], a[3]])),
		TVal::Arr(items) => items.iter().enumerate().find_map(|(i, x)| nudge(x).map(|y| { let mut c = items.clone(); c[i] = y; TVal::Arr(c) })),
		TVal::Obj(f) => f.iter().enumerate().find_map(|(i, (k, x))| nudge(x).map(|y| { let mut c = f.clone(); c[i] = (k.clone(), y); TVal::Obj(c) })),
		_ => None,
	}
}

#[test]
fn harness_on_itself() {
	let Some(dir) = std::env::var_os("CC_POSE_TRACES").map(PathBuf::from) else {
		eprintln!("CC_POSE_TRACES is not set");
		return;
	};
	let mut list = Vec::new();
	files(&dir, &mut list);
	list.sort();
	let (mut samples, mut nudged, mut caught) = (0, 0, 0);
	for f in &list {
		let doc = json::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
		let bins = Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
		for s in doc.get("samples").and_then(Value::as_arr).unwrap_or(&[]) {
			samples += 1;
			for key in ["args", "ret", "after"] {
				let a = decode(s.get(key).unwrap_or(&Value::Null), &bins);
				let b = decode(s.get(key).unwrap_or(&Value::Null), &bins);
				assert!(same(&a, &b).is_none(), "{}: {key} differs from itself", f.display());
				if key == "ret" {
					if let Some(n) = nudge(&a) {
						nudged += 1;
						if same(&a, &n).is_some() {
							caught += 1;
						}
					}
				}
			}
		}
	}
	println!("harness: {} functions, {samples} samples decode and equal themselves; {caught} of {nudged} nudged results differ", list.len());
	assert_eq!(caught, nudged);
}
