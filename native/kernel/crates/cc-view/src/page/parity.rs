//! Parity of the page lane's pure modules with their JS originals, run in Node on generated inputs (`parity/ghosts.mjs`:
//! view-ghosts.js, draft-ghost.js, ghost-set.js, physics-overlay.js Tubes and Dots, kernel-doc.js). Compared by the
//! oracle's rule (1e-5 relative; the instance matrices as Float32). Without `node` or the repository's node_modules
//! the test says so and checks nothing.
//!
//!   cargo test -j 2 -p cc-view --lib page::parity -- --nocapture        (PAGE_PARITY_SEED, PAGE_PARITY_N to vary)
#![cfg(test)]

use super::draft_ghost::draft_ghost_state;
use super::ghost_set::{hex_color_times, ride_ids, take_tracks};
use super::kernel_doc::{apply_delta, scene_differences, scene_ops};
use super::physics_overlay::{Dots, Tubes, DOT, LINE};
use super::view_ghosts::*;
use crate::oracle::diff;
use cc_doc::json::{self, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

/// A number the script wrote (non-finite numbers as their names).
fn n(v: Option<&Value>) -> f64 {
	match v {
		Some(Value::Num(x)) => *x,
		Some(Value::Str(s)) if s == "NaN" => f64::NAN,
		Some(Value::Str(s)) if s == "Infinity" => f64::INFINITY,
		Some(Value::Str(s)) if s == "-Infinity" => f64::NEG_INFINITY,
		_ => f64::NAN,
	}
}

fn points(v: &Value) -> Vec<[f64; 3]> {
	v.as_arr().unwrap_or(&[]).iter().map(|p| [n(p.as_arr().and_then(|a| a.first())), n(p.as_arr().and_then(|a| a.get(1))), n(p.as_arr().and_then(|a| a.get(2)))]).collect()
}

fn flat(ms: &[[f64; 16]]) -> Value {
	Value::Arr(ms.iter().flat_map(|m| m.iter().map(|x| Value::Num(*x))).collect())
}

/// The page modules against their JS on the script's cases: (kind, same, all) and the first differences.
pub fn run(seed: u64, count: usize) -> Option<(BTreeMap<String, (usize, usize)>, Vec<String>)> {
	if !repo_root().join("node_modules/three").exists() {
		eprintln!("page parity: needs the repository's node_modules (npm ci), nothing checked");
		return None;
	}
	let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/page/parity/ghosts.mjs");
	let out = Command::new("node").arg(script).arg(repo_root()).arg(seed.to_string()).arg(count.to_string()).output().ok()?;
	assert!(out.status.success(), "node ghosts.mjs: {}", String::from_utf8_lossy(&out.stderr));
	let all = json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
	let mut tally: BTreeMap<String, (usize, usize)> = BTreeMap::new();
	let mut shown = Vec::new();
	for c in all.get("cases").and_then(Value::as_arr).unwrap() {
		let kind = c.get("kind").and_then(Value::as_str).unwrap().to_string();
		let (want, got): (Value, Value) = match kind.as_str() {
			"normalize" => {
				let b = c.get("base").unwrap();
				let base = GhostSettings { mode: b.get("mode").and_then(Value::as_str).unwrap().into(), count: n(b.get("count")), step: n(b.get("step")) };
				let s = normalize_ghost_settings(c.get("patch").unwrap(), &base);
				(Value::Arr(vec![c.get("out").cloned().unwrap(), c.get("text").cloned().unwrap()]), Value::Arr(vec![s.to_value(), Value::str(describe_ghosts(&s))]))
			}
			"frames" => {
				let a = c.get("args").unwrap();
				let keys: Vec<f64> = a.get("keyFrames").and_then(Value::as_arr).unwrap().iter().map(|k| n(Some(k))).collect();
				let got = ghost_frames(n(a.get("frame")), n(a.get("last")), a.get("mode").and_then(Value::as_str).unwrap(), n(a.get("count")), n(a.get("step")), &keys);
				(c.get("out").cloned().unwrap(), Value::Arr(got.iter().map(GhostEntry::to_value).collect()))
			}
			"look" => {
				let (hex, opacity) = ghost_look(c.get("side").and_then(Value::as_str).unwrap(), n(c.get("rank")), n(c.get("count")));
				let color = hex_color_times(hex, 1.3);
				(Value::Arr(vec![c.get("out").cloned().unwrap(), c.get("color").cloned().unwrap()]), Value::Arr(vec![Value::obj(vec![("color", Value::str(hex)), ("opacity", Value::Num(opacity))]), Value::Arr(color.iter().map(|x| Value::Num(*x)).collect())]))
			}
			"keys" => {
				let got = take_key_frames(c.get("take").unwrap()).map(|k| Value::Arr(k.into_iter().map(Value::Num).collect())).unwrap_or(Value::str("refused"));
				(c.get("out").cloned().unwrap(), got)
			}
			"draft" => (c.get("out").cloned().unwrap(), draft_ghost_state(c.get("draft").unwrap(), n(c.get("now"))).to_value()),
			"ride" => {
				let objects = c.get("objects").and_then(Value::as_arr).unwrap();
				let take = c.get("take").unwrap();
				let tracks = Value::Arr(take_tracks(take).into_iter().map(|(id, t)| Value::Arr(vec![Value::str(id), t])).collect());
				(Value::Arr(vec![c.get("out").cloned().unwrap(), c.get("tracks").cloned().unwrap()]), Value::Arr(vec![Value::Arr(ride_ids(objects, take)), tracks]))
			}
			"tubes" => {
				let p = points(c.get("points").unwrap());
				let mut t = Tubes::new("#fff", n(c.get("capacity")) as usize, LINE * 0.75);
				t.set(&p, c.get("closed").and_then(Value::as_bool).unwrap(), c.get("dashed").and_then(Value::as_bool).unwrap());
				let mut d = Dots::new("#fff", p.len().max(1), DOT);
				d.set(&p);
				(Value::Arr(vec![c.get("out").cloned().unwrap(), c.get("dots").cloned().unwrap()]), Value::Arr(vec![flat(&t.matrices), flat(&d.matrices)]))
			}
			"doc" => {
				let names = c.get("names").unwrap();
				let pair = names.get("pageName").map(|p| (p.clone(), names.get("kernelName").cloned().unwrap_or(Value::str("\u{0}undefined"))));
				let ignore: Vec<&str> = c.get("ignore").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_str).collect();
				let ops = scene_ops(c.get("page"), c.get("kernel"), pair);
				let rows = scene_differences(c.get("page"), c.get("kernel"), &ignore);
				(Value::Arr(vec![c.get("ops").cloned().unwrap(), c.get("rows").cloned().unwrap()]), Value::Arr(vec![Value::Arr(ops), Value::Arr(rows)]))
			}
			"delta" => {
				let got = match apply_delta(c.get("doc").unwrap(), c.get("delta").unwrap(), Some(3.0)) {
					Ok(d) => Value::obj(vec![("ok", d)]),
					Err(e) => Value::obj(vec![("error", Value::str(e))]),
				};
				(c.get("applied").cloned().unwrap(), got)
			}
			_ => continue,
		};
		let slot = tally.entry(kind.clone()).or_default();
		slot.1 += 1;
		match diff(&want, &got, &kind, 1e-5) {
			None => slot.0 += 1,
			Some(d) if shown.len() < 12 => shown.push(format!("{d:?} in {}", c.to_json().chars().take(300).collect::<String>())),
			Some(_) => {}
		}
	}
	Some((tally, shown))
}

#[test]
fn page_modules_match_the_js() {
	let seed = std::env::var("PAGE_PARITY_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(11);
	let count = std::env::var("PAGE_PARITY_N").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
	let Some((tally, shown)) = run(seed, count) else { return };
	let (same, all) = tally.values().fold((0, 0), |(s, a), (x, y)| (s + x, a + y));
	println!("page parity (seed {seed}): {same} of {all} the same {tally:?}");
	for s in &shown {
		println!("  {s}");
	}
	assert_eq!(same, all);
}
