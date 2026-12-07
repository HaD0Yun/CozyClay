//! Every number a fact's text tells, read again from the fact's own fields: the words and the fields must say the
//! same. Over the fixtures and a corpus directory (tools/corpus.mjs):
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
			if f.data.get("inFrame") == Some(&Value::Bool(true)) {
				out.push(format!("{} of its box in frame", pct(num("share").unwrap())));
				out.push(format!("{} of the frame height", fmt_number(num("heightShare").unwrap())));
				for e in f.data.get("cut").and_then(Value::as_arr).unwrap() {
					let e = e.as_str().unwrap();
					out.push(if e == "camera" { "the camera's lens plane".into() } else { format!("the {e} edge") });
				}
				if let Some(h) = num("hiddenShare").filter(|h| *h > 0.0) {
					out.push(format!("{} of what faces the camera hidden", pct(h)));
					for b in f.data.get("by").and_then(Value::as_arr).unwrap() {
						let share = b.get("share").and_then(Value::as_f64).unwrap();
						if share > 0.0 {
							out.push(format!("{} by", pct(share)));
						}
					}
				}
			} else {
				out.push("not in frame".into());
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
				if !f.text.contains(&piece) {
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
