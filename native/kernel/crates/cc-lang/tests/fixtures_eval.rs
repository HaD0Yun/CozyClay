//! `eval` of each fixture script on a new box project gives the document the base's own JavaScript built
//! (fixtures/*.cclayproject), up to ids (compared by role), the project's name, the names of shots, savedAt,
//! figureBody and the kernel block (CONTRACT.md 16). Measurement is the other lane's: rest heights, placements
//! and person boxes come from a test double that answers from the fixtures' recorded documents and placements.

use cc_doc::json::{self, Value};
use cc_doc::math;
use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult};
use cc_lang::{declare, eval, Declarations, EvalOptions};

const FIXTURES: [&str; 7] = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"];

fn read(name: &str, ext: &str) -> String {
	std::fs::read_to_string(format!("{}/../../fixtures/{name}.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn script(name: &str) -> String {
	std::fs::read_to_string(format!("{}/../../fixtures/scripts/{name}.script", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Answers what the base recorded for the fixture: rests seen in its document, placements at its sampled frames.
pub struct RecordedProbe {
	/// (posture, x, z, y)
	rests: Vec<(Posture, f64, f64, f64)>,
	/// per box person: start (x, z) and the recorded placements
	placements: Vec<((f64, f64), Vec<(f64, Placement)>)>,
}

impl RecordedProbe {
	pub fn of(name: &str) -> RecordedProbe {
		let doc = Document::parse(&read(name, "cclayproject")).unwrap();
		let mut rests = Vec::new();
		for c in doc.characters().into_iter().filter(|c| c.is_box_person()) {
			rests.push((c.posture, c.x, c.z, c.y));
			let mut now = c.posture;
			for w in &c.waypoints {
				now = w.posture.unwrap_or(now);
				if let Some(y) = w.y {
					rests.push((now, w.x, w.z, y));
				}
			}
		}
		let facts = json::parse(&read(name, "facts.json")).unwrap();
		let placements = facts
			.get("placements")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.map(|p| {
				let frames: Vec<(f64, Placement)> = p
					.get("frames")
					.and_then(Value::as_arr)
					.unwrap()
					.iter()
					.map(|f| {
						let g = |k: &str| f.get(k).and_then(Value::as_f64).unwrap();
						(g("frame"), Placement { x: g("x"), y: g("y"), z: g("z"), heading: g("rot"), posture: Posture::parse(f.get("posture").and_then(Value::as_str).unwrap()).unwrap() })
					})
					.collect();
				((frames[0].1.x, frames[0].1.z), frames)
			})
			.collect();
		RecordedProbe { rests, placements }
	}
}

fn unrecorded(what: String) -> KernelError {
	KernelError::new(ErrorCode::NotFound, format!("the test double has no recorded {what}"))
}

impl SceneProbe for RecordedProbe {
	fn rest_height(&self, _doc: &Document, posture: Posture, x: f64, z: f64, _heading: f64, _scale: f64) -> KernelResult<Rest> {
		self.rests.iter().find(|(p, rx, rz, _)| *p == posture && (rx - x).abs() < 1e-9 && (rz - z).abs() < 1e-9).map(|r| Rest { y: r.3, on: None }).ok_or_else(|| unrecorded(format!("rest for {} at ({x}, {z})", posture.as_str())))
	}
	fn placement_at(&self, c: &CharacterRecord, frame: f64) -> KernelResult<Placement> {
		let start = Placement { x: c.x, y: c.y, z: c.z, heading: c.rot, posture: c.posture };
		if c.waypoints.is_empty() {
			return Ok(start);
		}
		if let Some((_, frames)) = self.placements.iter().find(|((x, z), _)| (x - c.x).abs() < 1e-9 && (z - c.z).abs() < 1e-9) {
			if let Some((_, p)) = frames.iter().find(|(f, _)| *f == frame) {
				return Ok(*p);
			}
		}
		let last = c.waypoints.last().unwrap();
		if frame >= last.frame + 12.0 {
			if let Some(heading) = last.heading {
				let posture = c.waypoints.iter().rev().find_map(|w| w.posture).unwrap_or(c.posture);
				return Ok(Placement { x: last.x, y: last.y.unwrap_or(0.0), z: last.z, heading, posture });
			}
		}
		Err(unrecorded(format!("placement of {} at frame {frame}", c.id)))
	}
	fn person_bounds(&self, c: &CharacterRecord, frame: f64) -> KernelResult<Aabb> {
		let p = self.placement_at(c, frame)?;
		let (lo, hi) = match p.posture {
			Posture::Stand => ([-0.25, 0.0, -0.11], [0.25, 1.7, 0.11]),
			Posture::Sit => ([-0.25, 0.0, -0.11], [0.25, 0.9, 0.11]),
			Posture::Lie => ([-0.25, 0.0, 0.0], [0.25, 0.22, 1.7]),
		};
		let a = math::rad(p.heading);
		let (cos, sin) = (math::cos(a), math::sin(a));
		let mut b = Aabb { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] };
		for lx in [lo[0], hi[0]] {
			for ly in [lo[1], hi[1]] {
				for lz in [lo[2], hi[2]] {
					let (lx, ly, lz) = (lx * c.scale, ly * c.scale, lz * c.scale);
					let w = [p.x + lx * cos + lz * sin, p.y + ly, p.z - lx * sin + lz * cos];
					for i in 0..3 {
						b.min[i] = b.min[i].min(w[i]);
						b.max[i] = b.max[i].max(w[i]);
					}
				}
			}
		}
		Ok(b)
	}
}

/// The id with its clock or counter cut off: `sculpt-3`, `sculpt-k1` -> `sculpt`; `camera-key-0-5` -> `camera-key`.
fn role(id: &str) -> String {
	let parts: Vec<&str> = id.split('-').collect();
	let keep: Vec<&str> = parts.iter().take_while(|p| !(p.chars().all(|c| c.is_ascii_digit()) || (p.starts_with('k') && p.len() > 1 && p[1..].chars().all(|c| c.is_ascii_digit())))).copied().collect();
	keep.join("-")
}

/// The document with ids replaced by role and order of first appearance, numbers to 9 decimals, and the fields
/// the comparison leaves out removed.
fn comparable(doc: &Document) -> Value {
	let mut root = doc.root.clone();
	root.remove("name");
	root.remove("savedAt");
	if let Some(scene) = root.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut).and_then(|l| l.get_mut(0)) {
		if let Some(stage) = scene.get_mut("stage") {
			stage.remove("figureBody");
			stage.remove("kernel");
		}
		if let Some(shots) = scene.get_mut("shotDocument").and_then(|d| d.get_mut("shots")).and_then(Value::as_arr_mut) {
			for shot in shots {
				shot.remove("name");
			}
		}
	}
	let mut seen: Vec<(String, String)> = Vec::new();
	fn walk(v: &Value, key: &str, seen: &mut Vec<(String, String)>) -> Value {
		match v {
			Value::Num(n) => Value::Num(math::round(n * 1e9) / 1e9),
			Value::Str(s) if key == "id" || key == "subjectIds" => {
				if let Some((_, r)) = seen.iter().find(|(k, _)| k == s) {
					return Value::str(r.clone());
				}
				let r = format!("{}#{}", role(s), seen.len());
				seen.push((s.clone(), r.clone()));
				Value::str(r)
			}
			Value::Arr(items) => Value::Arr(items.iter().map(|i| walk(i, key, seen)).collect()),
			Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), walk(v, k, seen))).collect()),
			other => other.clone(),
		}
	}
	walk(&root, "", &mut seen)
}

#[test]
fn declare_equals_each_fixture_s_declarations() {
	for name in FIXTURES {
		let d = declare(&script(name), &Declarations::default()).unwrap();
		let want = json::parse(&read(name, "decls.json")).unwrap();
		let names: Vec<Value> = d.after.names.iter().map(|(n, v, _)| Value::obj(vec![("name", Value::str(n.clone())), ("value", v.clone())])).collect();
		let wanted: Vec<Value> = want.get("names").and_then(Value::as_arr).unwrap().iter().map(|r| Value::obj(vec![("name", r.get("name").unwrap().clone()), ("value", r.get("value").unwrap().clone())])).collect();
		let r9 = |v: &Value| comparable_value(v);
		assert_eq!(r9(&Value::Arr(names)).to_json(), r9(&Value::Arr(wanted)).to_json(), "{name}");
		assert_eq!(d.touched, want.get("touched").and_then(Value::as_arr).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>(), "{name}");
	}
}

fn comparable_value(v: &Value) -> Value {
	match v {
		Value::Num(n) => Value::Num(math::round(n * 1e9) / 1e9),
		Value::Arr(items) => Value::Arr(items.iter().map(comparable_value).collect()),
		Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), comparable_value(v))).collect()),
		other => other.clone(),
	}
}

#[test]
fn eval_of_each_fixture_script_builds_the_studio_s_document() {
	for name in FIXTURES {
		let want = Document::parse(&read(name, "cclayproject")).unwrap();
		let mut doc = Document::new_project(Form::Box);
		let mut want_value = want.clone();
		if name == "06-human-carried" {
			// the rig character the base put in the stage before the script ran; the unknown fields a later Studio
			// wrote are the document's, not the script's
			let rig = want.scene().unwrap().path(&["stage", "characters"]).unwrap().as_arr().unwrap()[0].clone();
			doc.scene_mut().unwrap().get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap().push(rig);
			want_value.root.remove("futureField");
			let scene = want_value.scene_mut().unwrap();
			scene.get_mut("stage").unwrap().remove("unknownStageField");
			scene.get_mut("objects").unwrap().as_arr_mut().unwrap()[0].remove("unknownObjectField");
		}
		let probe = RecordedProbe::of(name);
		let out = eval(&mut doc, &script(name), EvalOptions::default(), &probe).unwrap_or_else(|e| panic!("{name}: {e}"));
		let (got, wanted) = (comparable(&doc), comparable(&want_value));
		if got.to_json() != wanted.to_json() {
			let (g, w) = (got.to_json_pretty(1), wanted.to_json_pretty(1));
			let first = g.lines().zip(w.lines()).enumerate().find(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("line {i}: got {a} want {b}")).unwrap_or_default();
			panic!("{name}: the document differs; {first}");
		}
		assert!(out.removed.is_empty() && out.same.is_empty(), "{name}: {out:?}");
	}
}

#[test]
fn a_second_eval_of_the_same_script_writes_nothing_and_counts_it_same() {
	for name in ["01-sit-walk", "03-multi-shot", "04-stacked-nested"] {
		let probe = RecordedProbe::of(name);
		let mut doc = Document::new_project(Form::Box);
		eval(&mut doc, &script(name), EvalOptions::default(), &probe).unwrap();
		let before = doc.to_json();
		let out = eval(&mut doc, &script(name), EvalOptions::default(), &probe).unwrap();
		assert_eq!(doc.to_json(), before, "{name}");
		assert!(out.added.is_empty() && out.changed.is_empty() && out.reframed.is_empty(), "{name}: {out:?}");
		assert_eq!(out.same.len(), declare(&script(name), &Declarations::default()).unwrap().touched.len(), "{name}");
	}
}
