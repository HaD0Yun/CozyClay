//! The turns of `src/scene-objects.js` answered by the kernel (scene/scene_objects.rs, handles/object_patch.rs), one
//! answer line per case line, for a comparison with the JS page's answers on the same cases:
//!   cargo run --release -p cc-view --example scene_turns -- <cases.jsonl> <answers.jsonl>
//! A case is `{ fn: "rigid", before, after, points }`, `{ fn: "screen", start, axis, delta, snap? }` or
//! `{ fn: "update", objects, id, patch }`. Numbers are written as strings that read back to the same double.
use cc_doc::json::{self, Value};
use cc_view::handles::object_patch::screen_rotate_patch;
use cc_view::scene::scene_objects::{carry_point_by_motion, rigid_motion_between, update_scene_object};
use std::io::Write;

fn num(n: f64) -> String {
	if n == 0.0 && n.is_sign_negative() {
		return "\"-0\"".into();
	}
	format!("\"{n:?}\"")
}

fn write(v: &Value, out: &mut String) {
	match v {
		Value::Null => out.push_str("null"),
		Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
		Value::Num(n) => out.push_str(&num(*n)),
		Value::Str(_) => out.push_str(&v.to_json()),
		Value::Arr(a) => {
			out.push('[');
			for (i, x) in a.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				write(x, out);
			}
			out.push(']');
		}
		Value::Obj(o) => {
			out.push('{');
			for (i, (k, x)) in o.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				out.push_str(&Value::Str(k.clone()).to_json());
				out.push(':');
				write(x, out);
			}
			out.push('}');
		}
	}
}

fn nums(a: &[f64]) -> Value {
	Value::Arr(a.iter().map(|x| Value::num(*x)).collect())
}
fn xyz(p: [f64; 3]) -> Value {
	Value::obj(vec![("x", Value::num(p[0])), ("y", Value::num(p[1])), ("z", Value::num(p[2]))])
}
fn f(v: Option<&Value>, or: f64) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(or)
}

fn answer(c: &Value) -> Value {
	match c.get("fn").and_then(Value::as_str) {
		Some("rigid") => {
			let (before, after) = (c.get("before").unwrap(), c.get("after").unwrap());
			let Some(t) = rigid_motion_between(before, after) else { return Value::Null };
			let carried = c.get("points").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| xyz(carry_point_by_motion([f(p.get("x"), f64::NAN), f(p.get("y"), 0.0), f(p.get("z"), f64::NAN)], &t))).collect();
			Value::obj(vec![
				("quaternion", nums(&t.quaternion)),
				("matrix", nums(&t.matrix)),
				("yaw", Value::num(t.yaw)),
				("from", xyz(t.from)),
				("to", xyz(t.to)),
				("carried", Value::Arr(carried)),
			])
		}
		Some("screen") => {
			let a = c.get("axis").unwrap();
			let axis = [f(a.get("x"), 0.0), f(a.get("y"), 0.0), f(a.get("z"), 0.0)];
			let snap = f(c.get("snap"), 5.0);
			match screen_rotate_patch(c.get("start").unwrap(), axis, f(c.get("delta"), f64::NAN), snap) {
				None => Value::Null,
				Some(p) => Value::Obj(p.into_iter().map(|(k, v)| (k, Value::num(v))).collect()),
			}
		}
		Some("update") => {
			let objects = c.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
			let id = c.get("id").and_then(Value::as_str).unwrap_or("");
			match update_scene_object(objects, id, c.get("patch").unwrap()) {
				Ok(Some(next)) => Value::Arr(next),
				Ok(None) => Value::Arr(objects.to_vec()),
				Err(e) => Value::obj(vec![("refused", Value::Str(e))]),
			}
		}
		_ => Value::obj(vec![("refused", Value::Str("unknown case".into()))]),
	}
}

fn main() {
	let args: Vec<String> = std::env::args().collect();
	let text = std::fs::read_to_string(&args[1]).expect("cases");
	let t0 = std::time::Instant::now();
	let mut out = String::new();
	let mut n = 0;
	for line in text.lines().filter(|l| !l.is_empty()) {
		let c = json::parse(line).expect("a case line");
		write(&answer(&c), &mut out);
		out.push('\n');
		n += 1;
	}
	let ms = t0.elapsed().as_millis();
	std::fs::File::create(&args[2]).unwrap().write_all(out.as_bytes()).unwrap();
	println!("{{\"cases\":{n},\"ms\":{ms}}}");
}
