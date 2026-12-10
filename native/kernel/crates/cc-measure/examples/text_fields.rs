//! Every number a fact's text tells, read again from the fact's own fields: the words and the fields must say the
//! same. Over the fixtures and a corpus directory (written by tools/corpus.mjs before it was deleted, commit 6926e99):
//!   cargo run --release -p cc-measure --example text_fields -- <corpus dir>

use cc_doc::json::fmt_number;
use cc_doc::model::Document;
use cc_doc::Value;
use cc_measure::{Fact, FactKind, MeasureOptions};

fn pct(v: f64) -> String {
	format!("{}%", fmt_number(cc_doc::math::round(v * 100.0)))
}

/// The pieces of text the fact's fields say it must hold.
fn expected(f: &Fact) -> Vec<String> {
	let num = |k: &str| f.data.get(k).and_then(Value::as_f64);
	let mut out = Vec::new();
	match f.kind {
		FactKind::Support => out.push(format!("at y {}:", fmt_number(num("y").unwrap()))),
		FactKind::Inside => out.push(format!("up to {} m of the box's height", fmt_number(num("depthM").unwrap()))),
		FactKind::Facing => {
			out.push(match num("angleDeg") {
				Some(a) => format!("its front is {} deg", fmt_number(a)),
				None => "at an unknown angle".into(),
			});
			out.push(match num("backGapM") {
				Some(g) => format!("its back is {} m", fmt_number(g)),
				None => "within 1 m behind its back".into(),
			});
		}
		FactKind::Travel => out.push(format!("moves {} m while", fmt_number(num("distanceM").unwrap()))),
		FactKind::Size => out.push(format!("reads as {}", f.data.get("derivedSize").and_then(Value::as_str).unwrap())),
		FactKind::View => {
			let pair = |v: &Value| -> (f64, f64) {
				let l = v.as_arr().unwrap();
				(l[0].as_f64().unwrap(), l[1].as_f64().unwrap())
			};
			let span = |(lo, hi): (f64, f64), write: &dyn Fn(f64) -> String| if lo == hi { write(lo) } else { format!("{} to {}", write(lo), write(hi)) };
			if f.data.get("inFrame") == Some(&Value::Bool(true)) {
				let in_frame = |v: f64| if v == 0.0 { "under 1%".to_string() } else { pct(v) };
				out.push(format!(": {} in frame", span(pair(f.data.get("share").unwrap()), &in_frame)));
				out.push(format!(", {} of the frame height", span(pair(f.data.get("heightShare").unwrap()), &fmt_number)));
				for e in f.data.get("cut").and_then(Value::as_arr).unwrap() {
					let e = e.as_str().unwrap();
					out.push(if e == "camera" { "the camera's lens plane".into() } else { format!("the {e} edge") });
				}
				match f.data.get("hiddenShare").filter(|v| v.as_arr().is_some()).map(pair).filter(|h| h.1 > 0.0) {
					Some(h) => {
						out.push(format!("; {} of what faces the camera hidden", span(h, &pct)));
						for b in f.data.get("by").and_then(Value::as_arr).unwrap() {
							let (least, most) = pair(b.get("share").unwrap());
							out.push(format!("{}{} by ", if least == most { "(" } else { "up to " }, pct(most)).replace("(", ""));
						}
					}
					None => out.push("NOT:hidden".into()),
				}
			} else {
				out.push(
					match f.data.get("where").and_then(Value::as_str).unwrap() {
						"behind" => "behind the camera: ",
						"around" => "the camera is inside: ",
						_ => "not in frame: ",
					}
					.into(),
				);
				// as many names as things
				out.push(format!("COUNT:{}", f.data.get("things").and_then(Value::as_arr).unwrap().len()));
			}
		}
		_ => {}
	}
	out
}

fn main() {
	let mut docs: Vec<(String, Document)> = Vec::new();
	for name in ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"] {
		docs.push((name.into(), Document::parse(&std::fs::read_to_string(format!("{}/../../fixtures/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()));
	}
	if let Some(dir) = std::env::args().nth(1) {
		let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".cclayproject")).collect();
		names.sort();
		for n in names {
			docs.push((n.clone(), Document::parse(&std::fs::read_to_string(format!("{dir}/{n}")).unwrap()).unwrap()));
		}
	}
	let (mut facts, mut pieces, mut wrong) = (0usize, 0usize, 0usize);
	let mut by_kind: Vec<(&str, usize)> = Vec::new();
	for (name, doc) in &docs {
		for f in cc_measure::facts(doc, &MeasureOptions::default()).unwrap() {
			facts += 1;
			match by_kind.iter_mut().find(|(k, _)| *k == f.kind.as_str()) {
				Some(slot) => slot.1 += 1,
				None => by_kind.push((f.kind.as_str(), 1)),
			}
			for piece in expected(&f) {
				pieces += 1;
				let holds = if let Some(n) = piece.strip_prefix("COUNT:") {
					f.text.split_once(": ").map(|(_, names)| names.split(", ").count().to_string()) == Some(n.to_string())
				} else if let Some(word) = piece.strip_prefix("NOT:") {
					!f.text.contains(word)
				} else {
					f.text.contains(&piece)
				};
				if !holds {
					wrong += 1;
					if wrong <= 10 {
						println!("{name} {} {}: text {:?} lacks {:?}", f.kind.as_str(), f.subject, f.text, piece);
					}
				}
			}
		}
	}
	println!("{} documents, {facts} facts ({}), {pieces} numbers and words checked, {wrong} not in the text", docs.len(), by_kind.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
}
