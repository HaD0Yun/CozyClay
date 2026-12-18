//! The compiler against the JS's own answers (tests-expect.json: compile.js compileMotion on the X Bot with fixes off and
//! no scene bodies, written once by running the JS in Node): a reach with a fit, a look, poles, fingers and the idle
//! layer; a walk's baked channels and its leg joints; and the validator's message for a broken spec.
use std::rc::Rc;

use super::compile::{compile_motion, CompileOpts};
use super::skeleton::{create_skeleton_text, shipped_rig};
use super::test_env;
use super::validate::{validate_spec, SpecOpts};
use crate::js::{parse, JsVal};

fn expect() -> JsVal {
	parse(include_str!("tests-expect.json")).unwrap()
}
fn close(a: f64, b: f64, tol: f64, what: &str) {
	assert!((a - b).abs() <= tol || (a.is_nan() && b.is_nan()), "{what}: rust {a} js {b}");
}

const REACH: &str = r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":60,"fix":false,
"anchors":{"cup":{"kind":"world","p":[-0.25,1.2,0.35]},"pocket":{"kind":"body","p":[0.12,0.95,0.05]}},
"fits":[{"side":"r","anchor":"cup","effector":{"joints":["RightHandIndex2","RightHandMiddle2"]}}],
"keys":[
{"f":0,"set":{"root":[0,1.0,0],"foot_l":[0.1,0.087,0],"foot_r":[-0.1,0.087,0],"yaw":0,"spine_pitch":0,"armw_r":0,"w_cup_r":0,"fingers_r":{"relaxed":1},"head_yaw":0}},
{"f":20,"set":{"armw_r":1,"w_cup_r":1,"spine_pitch":10,"fingers_r":{"grip":1},"yaw":20}},
{"f":40,"set":{"armw_r":1,"w_cup_r":1,"aswing_l":20,"abend_l":40,"head_yaw":15,"wtwist_l":30}},
{"f":59,"set":{"armw_r":0,"w_cup_r":0,"spine_pitch":0,"armw_l":1,"w_pocket_l":1,"root":[0.1,0.95,0.1]}}],
"look":[{"f":30,"at":[1,1.5,2]}]}"#;

const WALK: &str = r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":150,"fix":false,
"keys":[{"f":0,"set":{"root":[0,1.03,0],"foot_l":[0.09,0.087,0],"foot_r":[-0.09,0.087,0],"yaw":0}}],
"generators":[{"type":"walk","f0":5,"steps":4,"heading":[0,40]}]}"#;

fn sk() -> Rc<super::skeleton::Skeleton> {
	Rc::new(create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap())
}

#[test]
fn reach_matches_the_js() {
	test_env::install();
	let spec = parse(REACH).unwrap();
	let out = compile_motion(&spec, sk(), &parse(r#"{"objects":{}}"#).unwrap(), CompileOpts { fixes: false, ..Default::default() }).unwrap();
	let e = expect();
	for fr in e.get("reach").arr().unwrap() {
		let f = fr.get("f").num().unwrap() as usize;
		let got = out.frame(f).unwrap();
		for (j, p) in fr.get("P").arr().unwrap().iter().enumerate() {
			let p = p.v3().unwrap();
			for c in 0..3 {
				close(got.s.p[j][c], p[c], 1e-9, &format!("reach f{f} joint {j}"));
			}
		}
		close(got.diag.num("arm_miss_r").unwrap(), fr.get("miss").num().unwrap(), 1e-9, &format!("arm_miss_r f{f}"));
	}
	let auto = out.auto.borrow().clone().unwrap();
	assert_eq!(super::vocab::stringify(&auto), super::vocab::stringify(e.get("auto")));
}

#[test]
fn walk_matches_the_js() {
	test_env::install();
	let spec = parse(WALK).unwrap();
	let out = compile_motion(&spec, sk(), &parse(r#"{"objects":{}}"#).unwrap(), CompileOpts { fixes: false, ..Default::default() }).unwrap();
	let e = expect();
	assert_eq!(out.keys.borrow().len() as f64, e.get("keys").num().unwrap());
	let baked = out.baked.borrow();
	for (ch, vals) in super::compile::entries(e.get("walkBaked")) {
		let got = baked.get(&ch).unwrap_or_else(|| panic!("no channel {ch}"));
		for (f, v) in vals.arr().unwrap().iter().enumerate() {
			match v {
				JsVal::Num(x) => close(got[f].as_num().unwrap(), *x, 1e-9, &format!("{ch} f{f}")),
				_ => {
					let x = v.v3().unwrap();
					let g = got[f].as_v3().unwrap();
					for c in 0..3 {
						close(g[c], x[c], 1e-9, &format!("{ch} f{f}"));
					}
				}
			}
		}
	}
	let legs: Vec<usize> = e.get("legs").arr().unwrap().iter().map(|x| x.num().unwrap() as usize).collect();
	for fr in e.get("walk").arr().unwrap() {
		let f = fr.get("f").num().unwrap() as usize;
		let got = out.frame(f).unwrap();
		for (n, p) in fr.get("P").arr().unwrap().iter().enumerate() {
			let p = p.v3().unwrap();
			for c in 0..3 {
				close(got.s.p[legs[n]][c], p[c], 1e-9, &format!("walk f{f} joint {}", legs[n]));
			}
		}
	}
}

#[test]
fn a_broken_spec_reads_as_the_js_says() {
	test_env::install();
	let mut spec = parse(r#"{"schema":"x","frames":0,"keys":[{"f":3,"set":{"yaw":"a","knee_l":[0,0,-1]}}],"flow":{"lag":9}}"#).unwrap();
	let s = sk();
	let err = validate_spec(&mut spec, SpecOpts { sk: Some(&s), scene: &JsVal::Undef, lenient: false, problems: Vec::new(), notes: None }).unwrap_err();
	assert_eq!(err, expect().get("invalid").str().unwrap());
}
