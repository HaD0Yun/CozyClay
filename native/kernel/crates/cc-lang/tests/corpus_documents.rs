//! `eval` against the base's own Studio functions on every one-run corpus script (tests/corpus/documents.json, made
//! by tests/corpus/documents.mjs from the JS original before both were deleted, commit 6926e99): the same document (ids by role, numbers to 9 decimals, the project's name,
//! savedAt, shot names, figureBody and the kernel block left out), or both refuse. The base's rest heights and
//! placements, recorded while it built, answer the kernel's measurement (a double), so this compares the
//! language and the writing of records, not the measurement. Each difference is either listed here as meant,
//! with its reason, or the test fails.

use cc_doc::json::{self, Value};
use cc_doc::math;
use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult};
use cc_lang::{eval, EvalOptions};

struct Recorded {
	rests: Vec<(Posture, f64, f64, f64, f64, f64)>,
	placements: Vec<((f64, f64), f64, Placement)>,
}

fn f(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

impl Recorded {
	fn of(case: &Value) -> Recorded {
		let rests = case.get("rests").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|r| (Posture::parse(r.get("posture").and_then(Value::as_str).unwrap_or("")).unwrap_or(Posture::Stand), f(r, "x"), f(r, "z"), f(r, "heading"), f(r, "scale"), f(r, "y"))).collect();
		let placements = case
			.get("placements")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.map(|p| {
				let start = p.get("start").and_then(Value::as_arr).unwrap();
				let at = p.get("at").unwrap();
				((start[0].as_f64().unwrap(), start[1].as_f64().unwrap()), f(p, "frame"), Placement { x: f(at, "x"), y: at.get("y").and_then(Value::as_f64).unwrap_or(0.0), z: f(at, "z"), heading: f(at, "rot"), posture: Posture::parse(at.get("posture").and_then(Value::as_str).unwrap_or("stand")).unwrap_or(Posture::Stand) })
			})
			.collect();
		Recorded { rests, placements }
	}
}

fn close(a: f64, b: f64) -> bool {
	(a - b).abs() < 1e-9
}

impl SceneProbe for Recorded {
	fn rest_height(&self, _doc: &Document, posture: Posture, x: f64, z: f64, heading: f64, scale: f64) -> KernelResult<Rest> {
		self.rests
			.iter()
			.find(|r| r.0 == posture && close(r.1, x) && close(r.2, z) && close(r.3, heading) && close(r.4, scale))
			.map(|r| Rest { y: r.5, on: None })
			.ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no recorded rest for {} at ({x}, {z}) facing {heading}", posture.as_str())))
	}
	fn placement_at(&self, c: &CharacterRecord, frame: f64) -> KernelResult<Placement> {
		self.placements.iter().find(|(s, fr, _)| close(s.0, c.x) && close(s.1, c.z) && *fr == frame).map(|p| p.2).ok_or_else(|| KernelError::new(ErrorCode::NotFound, format!("no recorded placement of {} at {frame}", c.id)))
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

fn role(id: &str) -> String {
	let parts: Vec<&str> = id.split('-').collect();
	parts.iter().take_while(|p| !(p.chars().all(|c| c.is_ascii_digit()) || (p.starts_with('k') && p.len() > 1 && p[1..].chars().all(|c| c.is_ascii_digit())))).copied().collect::<Vec<_>>().join("-")
}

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
	walk(&root, "", &mut Vec::new())
}

/// Why the kernel's answer is meant to differ from the base's for a script, by the general rule that differs.
fn meant(script: &str, base: Result<&Value, &str>, kernel: &Result<Document, KernelError>) -> Option<&'static str> {
	let kernel_error = kernel.as_ref().err().map(|e| e.message.as_str()).unwrap_or("");
	if script.contains("over=") && kernel_error.contains("is not built for box people yet") {
		return Some("over=shot|travel: the base frames a box person's shot as if over= were absent here, and its tools answer TARGET_NOT_READY (no take); the kernel refuses at the line with a sentence (CONTRACT 17.1)");
	}
	if kernel_error.contains("shots may not overlap") {
		return Some("overlapping shots: the base moves a new shot into free frames and keeps a range it did not ask for; the kernel refuses the overlap at the line (CONTRACT 6.3, 17.2)");
	}
	if let Err(base_error) = base {
		if base_error.contains("Framing/key frame must be inside the shot range") && kernel_error.contains("lies past the shot's last frame") {
			return Some("a key past the timeline's end: both refuse, each in its own words");
		}
	}
	None
}

#[test]
fn eval_builds_the_base_s_documents_for_the_corpus() {
	let text = std::fs::read_to_string(format!("{}/tests/corpus/documents.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
	let cases = json::parse(&text).unwrap();
	let cases = cases.as_arr().unwrap();
	let (mut same_doc, mut both_refuse, mut meant_n, mut same_name, mut unnamed) = (0, 0, 0, 0, 0);
	let mut reasons: Vec<(&str, usize)> = Vec::new();
	let mut differ = Vec::new();
	for case in cases {
		let name = case.get("name").and_then(Value::as_str).unwrap();
		let script = case.get("script").and_then(Value::as_str).unwrap();
		let probe = Recorded::of(case);
		let mut doc = Document::new_project(Form::Box);
		let kernel = eval(&mut doc, script, EvalOptions::default(), &probe).map(|_| doc);
		let base_ok = case.get("ok") == Some(&Value::Bool(true));
		let base: Result<&Value, &str> = if base_ok { Ok(case.get("document").unwrap()) } else { Err(case.get("error").and_then(Value::as_str).unwrap()) };
		match (&base, &kernel) {
			(Ok(want), Ok(got)) => {
				let want = Document::from_value((*want).clone()).unwrap();
				if comparable(got).to_json() == comparable(&want).to_json() {
					same_doc += 1;
				} else {
					let (g, w) = (comparable(got).to_json_pretty(1), comparable(&want).to_json_pretty(1));
					let first = g.lines().zip(w.lines()).enumerate().find(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("line {i}: kernel {a} base {b}")).unwrap_or_default();
					differ.push(format!("{name}: documents differ: {first}\n  {script:?}"));
				}
			}
			(Err(_), Err(e)) if e.code == ErrorCode::Script && e.message.contains("shots may not overlap") => {
				meant_n += 1;
				let reason = "overlapping shots: the base moves a new shot into free frames and keeps a range it did not ask for; the kernel refuses the overlap at the line (CONTRACT 6.3, 17.2)";
				match reasons.iter_mut().find(|(r, _)| *r == reason) {
					Some(slot) => slot.1 += 1,
					None => reasons.push((reason, 1)),
				}
			}
			(Err(base_error), Err(e)) if e.code == ErrorCode::Script => {
				both_refuse += 1;
				// the same statement fails: the base names it first when it can, the kernel always
				let named = base_error.split_once(": ").map(|(n, _)| n).filter(|n| !n.contains(' '));
				match named {
					Some(n) if e.message.starts_with(&format!("{n}: ")) => same_name += 1,
					Some(n) => differ.push(format!("{name}: the base refuses {n}, the kernel {}\n  {script:?}", e.message)),
					None => {
						unnamed += 1;
						// a framing refusal: the kernel names the shot and keeps the base's sentence
						let sentence = base_error.trim_end_matches(|c: char| c.is_ascii_digit());
						if !e.message.contains(sentence.trim_end_matches('.')) {
							differ.push(format!("{name}: the base says {base_error:?}, the kernel {:?}\n  {script:?}", e.message));
						}
					}
				}
			}
			_ => match meant(script, base, &kernel) {
				Some(reason) => {
					meant_n += 1;
					match reasons.iter_mut().find(|(r, _)| *r == reason) {
						Some(slot) => slot.1 += 1,
						None => reasons.push((reason, 1)),
					}
				}
				None => differ.push(format!("{name}: base {} | kernel {}\n  {script:?}", base.map(|_| "a document".to_string()).unwrap_or_else(|e| e.to_string()), kernel.as_ref().map(|_| "a document".to_string()).unwrap_or_else(|e| e.to_string()))),
			},
		}
	}
	println!("corpus documents: {} scripts, {same_doc} the same document, {both_refuse} refused by both ({same_name} at the same named statement, {unnamed} framing refusals in the base's sentence), {meant_n} meant differences, {} different", cases.len(), differ.len());
	for (r, n) in &reasons {
		println!("  meant ({n}): {r}");
	}
	assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}
