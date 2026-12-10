//! bricks/host `Host` for `BrickHost`: the fill's compile runs here (pipeline.rs compileSpec on the job's skeleton and
//! scene); the network's answers still come from the page (`Replay`) (group seam-env).
use std::rc::Rc;

use cc_doc::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

use super::conv::value_of;
use super::Ports;
use crate::v3::bricks::host::{thrown, Answer, Host, Replay, RunOut, R};
use crate::v3::bricks::model_io::Feed;
use crate::v3::bricks::Compiled;
use crate::v3::edit_vals::get;
use crate::v3::pipeline::{compile_spec, CompileOpts};

/// A fill's host: compileSpec(s, { sk, scene }) in Rust, the network's answers replayed.
pub struct BrickHost<'a> {
	pub replay: Replay<'a>,
	pub sk: &'a Skeleton,
	pub scene: &'a Value,
}

/// What a compile answers the fill (bricks-kernel.mjs `compiled(r)`): { baked: out.baked, frames: out.frames' { P, R },
/// groups: qa.groups' { kind, subject, first, last, worstFrame, count } }.
pub fn compiled_answer(sk: &Skeleton, scene: &Value, spec: &Value) -> Result<Rc<Compiled>, String> {
	match Answer::from_value(&compiled_value(sk, scene, spec)?)? {
		Answer::Compiled(c) => Ok(c),
		Answer::Run(_) => Err("a compile answered as a network call".into()),
	}
}

/// compiled_answer as the value a host sends the fill (the kernel's `bricks.fill` answer to `need.compile`).
pub fn compiled_value(sk: &Skeleton, scene: &Value, spec: &Value) -> Result<Value, String> {
	crate::v3::compiler::seam::install(Rc::new(Ports));
	let r = compile_spec(&Ports, spec, sk, scene, &CompileOpts::default())?;
	let out = &r.out.out;
	let baked = Value::Obj(out.baked.borrow().iter().map(|(k, v)| (k.clone(), Value::Arr(v.iter().map(|c| value_of(&c.to_js())).collect()))).collect());
	let vec = |v: &[f64; 3]| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
	let frames = out
		.frames
		.borrow()
		.iter()
		.map(|f| match f {
			Some(f) => Value::obj(vec![("P", Value::Arr(f.s.p.iter().map(vec).collect())), ("R", Value::Arr(f.s.r.iter().map(|m| Value::Arr(m.iter().map(vec).collect())).collect()))]),
			None => Value::Obj(Vec::new()),
		})
		.collect();
	let field = |g: &Value, k: &str| get(g, k).clone();
	let groups = get(&r.qa, "groups")
		.as_arr()
		.unwrap_or(&[])
		.iter()
		.map(|g| Value::obj(vec![("kind", field(g, "kind")), ("subject", field(g, "subject")), ("first", field(g, "first")), ("last", field(g, "last")), ("worstFrame", field(g, "worstFrame")), ("count", field(g, "count"))]))
		.collect();
	Ok(Value::obj(vec![("baked", baked), ("frames", Value::Arr(frames)), ("groups", Value::Arr(groups))]))
}

impl Host for BrickHost<'_> {
	fn compile(&mut self, spec: &Value) -> R<Rc<Compiled>> {
		compiled_answer(self.sk, self.scene, spec).or_else(|message| thrown(None, message))
	}
	fn run(&mut self, feed: &Feed) -> R<RunOut> {
		self.replay.run(feed)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	/// compileSpec on the X Bot through the bound ports, against the JS's answer for the same spec (pipeline.js
	/// compileSpec in Node, read once: the baked yaw and spine_pitch, the frame count, the hips and head, no QA group).
	#[test]
	fn a_short_spec_compiles_as_the_js_does() {
		let spec = parse(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":12,"keys":[{"f":0,"set":{"root":[0,1.0,0],"foot_l":[0.1,0.087,0],"foot_r":[-0.1,0.087,0],"yaw":0}},{"f":11,"set":{"yaw":20,"spine_pitch":10}}]}"#).unwrap();
		let sk = cc_pose::m::motion3_rigs_index::skeleton_for_typed("x-bot-tpose").unwrap();
		let scene = parse(r#"{"objects":{}}"#).unwrap();
		let mut host = BrickHost { replay: Replay { answers: &[], at: 0 }, sk: &sk, scene: &scene };
		let c = host.compile(&spec).unwrap_or_else(|e| panic!("{e:?}"));
		let close = |a: f64, b: f64, what: &str| assert!((a - b).abs() <= 1e-9, "{what}: rust {a} js {b}");
		let series = |ch: &str| get(&c.baked, ch).as_arr().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<f64>>();
		assert_eq!(c.baked.as_obj().unwrap().len(), 11);
		let (yaw, spine) = (series("yaw"), series("spine_pitch"));
		for (i, f) in [0, 6, 11].into_iter().enumerate() {
			close(yaw[f], [0.0, 11.359879789631858, 20.0][i], &format!("yaw f{f}"));
			close(spine[f], 10.0, &format!("spine_pitch f{f}"));
		}
		assert_eq!(c.frames.len(), 12);
		let i = |name: &str| sk.index.iter().find(|(n, _)| n == name).unwrap().1;
		for f in [0, 11] {
			for k in 0..3 {
				close(c.frames[f].p[i("Hips")][k], [0.0, 1.0, 0.0][k], &format!("hips f{f}"));
			}
		}
		let head = [[2.444379610619421e-7, 1.5548292169499243, 0.031662622084694954], [0.0070836178504852295, 1.5548331031951097, 0.03084968129555945], [0.010829484240022101, 1.5548292169499243, 0.02975304872501431]];
		for (j, f) in [0, 6, 11].into_iter().enumerate() {
			for k in 0..3 {
				close(c.frames[f].p[i("Head")][k], head[j][k], &format!("head f{f}"));
			}
		}
		assert!(c.groups.is_empty());
	}
}
