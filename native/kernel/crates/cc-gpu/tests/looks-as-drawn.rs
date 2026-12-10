//! The figure looks (looks.rs, look_*.rs) as the JS tests of the JS looks checked them, now that those are gone:
//! - test/lowvis/verify-look-solids.mjs: cc-body/data/drawn-solids.txt (the solids the inside measure reads) is the block and cube
//!   looks' solids as drawn, number for number; `CC_WRITE_DRAWN_SOLIDS=1` writes it again from the looks
//! - test/lowvis/verify-look-slab.mjs: the slab look standing, sitting, turned, with and without arms, one box
//! - test/lowvis/verify-look-body.mjs part 3: the cube look's drawn height at its body, and every look's drawn
//!   standing height as figure.js STANDS states it
//! - test/lowvis/verify-body-studio.mjs, the viewer's figure: a sized block look puts its joints where the clip has them
//!
//! Heights are three's `Box3.setFromObject(object3D)` (not precise): each geometry's box through its node's world
//! matrix, every node with a geometry whether shown or not. The stand pose is the simple engine's `stand` demo
//! (engine-simple buildClip, frame 0), written here as the clip's Float32 numbers.
use cc_doc::json::{self, Value};
use cc_gpu::look_solids::{solid_of, Solid};
use cc_gpu::looks::{self, color_style, q_mul, q_rotate, rig17, Kind, Look, Q, V3, JOINT_COUNT};

const DRAWN_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cc-body/data/drawn-solids.txt");
const FIGURE_JS: &str = include_str!("../../../../../src/lowvis/studio/figure.js");
const SIT_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../public/lowvis/clips/simple/sit.json");

const STAND_POS: [f64; 51] = [
	0.0, 1.030748724937439, 0.015543158166110516, -4.255830497040813e-12, 1.1325645446777344, 0.016858404502272606, 9.556439550806317e-8, 1.3237119913101196,
	-0.011555073782801628, 1.916047409622479e-7, 1.4911158084869385, -0.032045356929302216, 2.444379560984089e-7, 1.586545705795288, -0.011370704509317875,
	0.151628315448761, 1.4286130666732788, -0.05548478662967682, 0.20187029242515564, 1.1563836336135864, -0.08518128842115402, 0.2199999988079071,
	0.9007487297058105, 0.035543158650398254, -0.15162798762321472, 1.4286130666732788, -0.05548484995961189, -0.2018701136112213, 1.1563836336135864,
	-0.08518137037754059, -0.2199999988079071, 0.9007487297058105, 0.035543158650398254, 0.08207788318395615, 0.9632316827774048, -0.00045241988846100867,
	0.08207760751247406, 0.5237574577331543, 0.060739271342754364, 0.08207733929157257, 0.08729483932256699, -0.027427086606621742, -0.08207789808511734,
	0.9632320404052734, -0.00045246482477523386, -0.08207761496305466, 0.5237571001052856, 0.06073930114507675, -0.08207733929157257, 0.08729483932256699,
	-0.027427086606621742,
];
const STAND_QUAT: [f64; 68] = [
	0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.01995617151260376, 0.0, 0.0, 0.9998008608818054, 0.0399043932557106, 0.0, 0.0, 0.9992035031318665,
	0.10745742917060852, -0.020271824672818184, -0.6398122310638428, 0.760711669921875, 0.07282979041337967, 0.22890564799308777, 0.6446725130081177,
	-0.7257378101348877, 0.07282979041337967, 0.22890564799308777, 0.6446725130081177, -0.7257378101348877, -0.1074570044875145, -0.020271871238946915,
	-0.6398129463195801, -0.760711133480072, 0.0728297233581543, -0.22890567779541016, -0.6446730494499207, -0.7257373332977295, 0.0728297233581543,
	-0.22890567779541016, -0.6446730494499207, -0.7257373332977295, -0.06521857529878616, 3.788529312487299e-8, -3.6953629489744344e-8, 0.9978709816932678,
	0.0654011070728302, -3.6598386543573724e-8, -5.8206008901606765e-8, 0.9978590607643127, 0.0, 0.0, 0.0, 1.0, -0.06523000448942184, -3.787161251267435e-9,
	5.791994226456154e-7, 0.9978702664375305, -0.0654108002781868, -5.1904565090410415e-9, -5.579450430559518e-7, -0.9978584051132202, 0.0, 0.0, 0.0, 1.0,
];

fn built(name: &str, tint: Option<&str>, colour: Option<&str>) -> Look {
	looks::build(name, tint, colour).expect("a look of LOOKS").expect("its colours read")
}

/// `LOOKS[name]({ tint })` posed at `frame`: the look, and Box3.setFromObject of its object3D (min, max).
fn drawn(name: &str, tint: Option<&str>, pos: &[f64], quat: &[f64], frame: usize) -> (Look, V3, V3) {
	let mut look = built(name, tint, None);
	look.set_pose(pos, quat, frame, None);
	let world = look.graph.world(look.root, None);
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for i in look.graph.traverse(look.root) {
		let Some(g) = look.graph.nodes[i].geometry else { continue };
		let geo = &look.graph.geometries[g];
		let (mut a, mut b) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for k in 0..geo.count() {
			let p = geo.point(k);
			for c in 0..3 {
				a[c] = a[c].min(p[c]);
				b[c] = b[c].max(p[c]);
			}
		}
		for corner in 0..8 {
			let p = [if corner & 4 == 0 { a[0] } else { b[0] }, if corner & 2 == 0 { a[1] } else { b[1] }, if corner & 1 == 0 { a[2] } else { b[2] }];
			let w = looks::apply_m4(p, &world[i]);
			for c in 0..3 {
				lo[c] = lo[c].min(w[c]);
				hi[c] = hi[c].max(w[c]);
			}
		}
	}
	(look, lo, hi)
}

/// The slab look's one mesh (the root's first child).
fn slab_mesh(look: &Look) -> &cc_gpu::looks::Node {
	&look.graph.nodes[look.graph.nodes[look.root].children[0]]
}

/// The yaw of a turn about y.
fn yaw_of(q: Q) -> f64 {
	2.0 * q[1].atan2(q[3])
}

fn f32r(x: f64) -> f64 {
	x as f32 as f64
}

fn tpose() -> (Vec<f64>, Vec<f64>) {
	let rest = &rig17().rest;
	(rest.iter().flat_map(|p| p.iter().map(|x| f32r(*x))).collect(), (0..JOINT_COUNT).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).collect())
}

/// drawn-solids.js DRAWN as { look: [(joint, v, t)] } (the module's object literal read as JSON).
fn drawn_solids() -> Vec<(String, Vec<(usize, Vec<V3>, Vec<Vec<usize>>)>)> {
	let text = std::fs::read_to_string(DRAWN_PATH).expect("drawn-solids.js");
	let body = text.split_once("export const DRAWN =").expect("DRAWN").1.trim().trim_end_matches(';');
	let mut lines: Vec<String> = vec![];
	for line in body.lines() {
		let t = line.trim();
		let quoted = if let Some(name) = t.strip_suffix(": [").filter(|n| !n.starts_with('{')) {
			format!("\"{name}\": [")
		} else {
			t.replace("{ joint:", "{ \"joint\":").replace(", v:", ", \"v\":").replace(", t:", ", \"t\":")
		};
		lines.push(quoted);
	}
	let mut json_text = lines.join("\n");
	for (a, b) in [("},\n]", "}\n]"), ("],\n}", "]\n}")] {
		json_text = json_text.replace(a, b);
	}
	let v = json::parse(&json_text).expect("drawn-solids.js reads as JSON");
	let nums = |x: &Value| -> Vec<f64> { x.as_arr().unwrap().iter().map(|n| n.as_f64().unwrap()).collect() };
	v.as_obj()
		.unwrap()
		.iter()
		.map(|(look, rows)| {
			let rows = rows
				.as_arr()
				.unwrap()
				.iter()
				.map(|r| {
					let joint = r.get("joint").and_then(Value::as_f64).unwrap() as usize;
					let v = r.get("v").and_then(Value::as_arr).unwrap().iter().map(|p| { let p = nums(p); [p[0], p[1], p[2]] }).collect();
					let t = r.get("t").and_then(Value::as_arr).unwrap().iter().map(|p| nums(p).into_iter().map(|i| i as usize).collect()).collect();
					(joint, v, t)
				})
				.collect();
			(look.clone(), rows)
		})
		.collect()
}

/// The test's `--write`: drawn-solids.js from the looks as drawn, in the JS writer's text (a -0 written "-0").
fn write_drawn_solids(looks: &[(&str, Vec<Solid>)]) {
	let num = |x: f64| if x == 0.0 && x.is_sign_negative() { "-0".to_string() } else { json::fmt_number(x) };
	let list = |items: Vec<String>| format!("[{}]", items.join(","));
	let mut out = String::from("// Written by native/kernel/crates/cc-gpu/tests/looks-as-drawn.rs (CC_WRITE_DRAWN_SOLIDS=1) from the looks as drawn\n// (look_solids.rs solids_of): per look, each solid's rig joint, corners (metres from the joint at rest) and triangles\n// (corner indices). cc-told reads it (pi/inside.rs, studio/carried.rs).\nexport const DRAWN = {\n");
	for (look, solids) in looks {
		out.push_str(&format!("\t{look}: [\n"));
		for s in solids {
			let v = list(s.v.iter().map(|p| list(p.iter().map(|x| num(*x)).collect())).collect());
			let t = list(s.t.iter().map(|tri| list(tri.iter().map(|i| i.to_string()).collect())).collect());
			out.push_str(&format!("\t\t{{ joint: {}, v: {v}, t: {t} }},\n", s.joint));
		}
		out.push_str("\t],\n");
	}
	out.push_str("};\n");
	std::fs::write(DRAWN_PATH, out).expect("write drawn-solids.js");
}

fn same(a: f64, b: f64) -> bool {
	a == b || (a.is_nan() && b.is_nan())
}

#[test]
fn drawn_solids_are_the_looks_as_drawn() {
	let looks = [("block", cc_gpu::look_block::block_solids()), ("cube", cc_gpu::look_cube::cube_solids())];
	if std::env::var("CC_WRITE_DRAWN_SOLIDS").as_deref() == Ok("1") {
		write_drawn_solids(&looks);
	}
	let stored = drawn_solids();
	assert_eq!(stored.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), vec!["block", "cube"], "drawn-solids.js keeps the looks that state solids");
	for (look, want) in &looks {
		let rows = &stored.iter().find(|(l, _)| l == look).unwrap().1;
		assert_eq!(rows.len(), want.len(), "{look}: solid count");
		for (i, (w, (joint, v, t))) in want.iter().zip(rows).enumerate() {
			assert_eq!(*joint, w.joint, "{look}: solid {i}'s joint");
			assert!(v.len() == w.v.len() && v.iter().zip(&w.v).all(|(a, b)| (0..3).all(|k| a[k] == b[k])), "{look}: solid {i} (joint {joint}): corners differ from the look as drawn");
			assert_eq!(t, &w.t, "{look}: solid {i}: triangles");
			// solids.js solidOf from the stored corners gives what solidsOf gives
			let got = solid_of(*joint, v.clone(), t.clone());
			assert!(got.n.len() == w.n.len() && got.n.iter().zip(&w.n).all(|(a, b)| (0..3).all(|k| same(a[k], b[k]))), "{look}: solid {i}: normals");
			assert!(
				got.e.len() == w.e.len() && got.e.iter().zip(&w.e).all(|(a, b)| a.0 == b.0 && a.1 == b.1 && (0..3).all(|k| same(a.2[k], b.2[k]) && same(a.3[k], b.3[k]))),
				"{look}: solid {i}: edges"
			);
			assert!((0..3).all(|k| same(got.c[k], w.c[k]) && same(got.h[k], w.h[k])), "{look}: solid {i}: box");
		}
	}
}

#[test]
fn slab_look_as_verify_look_slab() {
	// 1: standing, the box within 2 cm of the cube look's height, its bottom on the floor, not turned
	let (_, _, cube_hi) = drawn("cube", None, &STAND_POS, &STAND_QUAT, 0);
	let (up, up_lo, up_hi) = drawn("slab", Some("#88aacc"), &STAND_POS, &STAND_QUAT, 0);
	assert!((up_hi[1] - cube_hi[1]).abs() < 0.02, "slab stands {} m, the cube look {} m", up_hi[1], cube_hi[1]);
	assert!(up_lo[1].abs() < 0.005, "its bottom is on the floor ({})", up_lo[1]);
	let up_mesh = slab_mesh(&up).clone();
	assert!(yaw_of(up_mesh.quaternion).abs() < 1e-3, "a body facing +Z: the box is not turned");
	// 2: sitting (the sit demo, seated at frame 140): lower and deeper
	let sit = json::parse(&std::fs::read_to_string(SIT_PATH).expect("sit.json")).expect("sit.json parses");
	let c = &sit.get("characters").and_then(Value::as_arr).unwrap()[0];
	let arr = |k: &str| -> Vec<f64> { c.get(k).and_then(Value::as_arr).unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
	let (seated, _, seated_hi) = drawn("slab", None, &arr("pos"), &arr("quat"), 140);
	assert!(seated_hi[1] < up_hi[1] - 0.3, "seated top {} m is well under the standing {} m", seated_hi[1], up_hi[1]);
	assert!(slab_mesh(&seated).scale[2] > up_mesh.scale[2] + 0.2, "and deeper: the thighs reach forward");
	// 3: a body turned about y: the box turns with it, keeps its size, its centre turns with the body
	for deg in [35.0f64, 90.0, -120.0] {
		let yaw = deg.to_radians();
		let r = [0.0, (yaw / 2.0).sin(), 0.0, (yaw / 2.0).cos()];
		let mut p = vec![0.0; JOINT_COUNT * 3];
		let mut q = vec![0.0; JOINT_COUNT * 4];
		for j in 0..JOINT_COUNT {
			let a = q_rotate(r, [STAND_POS[j * 3], STAND_POS[j * 3 + 1], STAND_POS[j * 3 + 2]]);
			let b = q_mul(r, [STAND_QUAT[j * 4], STAND_QUAT[j * 4 + 1], STAND_QUAT[j * 4 + 2], STAND_QUAT[j * 4 + 3]]);
			for k in 0..3 {
				p[j * 3 + k] = f32r(a[k]);
			}
			for k in 0..4 {
				q[j * 4 + k] = f32r(b[k]);
			}
		}
		let (turned, _, _) = drawn("slab", None, &p, &q, 0);
		let mesh = slab_mesh(&turned);
		let d = yaw_of(mesh.quaternion) - yaw;
		assert!(d.sin().atan2(d.cos()).abs() < 1e-3, "turned {deg}: the box turns with the body");
		assert!((0..3).all(|k| (mesh.scale[k] - up_mesh.scale[k]).abs() < 1e-4), "turned {deg}: same size");
		let at = q_rotate(r, up_mesh.position);
		assert!(looks::distance(mesh.position, at) < 1e-4, "turned {deg}: the box's centre turns with the body");
	}
	// 4: arms out (the T-pose): slab-core (no arms) is narrower than slab; with the arms down no wider
	let (tp, tq) = tpose();
	let wide = slab_mesh(&drawn("slab", None, &tp, &tq, 0).0).scale[0];
	let core = slab_mesh(&drawn("slab-core", None, &tp, &tq, 0).0).scale[0];
	assert!(wide > 1.5 && core < 0.5 && core < wide, "T-pose: slab {wide} m wide, slab-core {core} m");
	let core_down = slab_mesh(&drawn("slab-core", None, &STAND_POS, &STAND_QUAT, 0).0).scale[0];
	assert!(core_down <= up_mesh.scale[0] + 1e-6, "arms down: slab-core {core_down} m, slab {} m", up_mesh.scale[0]);
	// 5: one mesh, one material, in the tint or the character's own colour
	let meshes: Vec<usize> = up.graph.traverse(up.root).into_iter().filter(|&i| up.graph.nodes[i].kind == Kind::Mesh).collect();
	assert_eq!(meshes.len(), 1, "one mesh");
	let colour_of = |look: &Look| look.graph.materials[look.graph.nodes[look.graph.nodes[look.root].children[0]].material.unwrap()].color;
	assert_eq!(colour_of(&up), color_style("#88aacc").unwrap(), "in the tint");
	assert_eq!(colour_of(&built("slab", Some("#88aacc"), Some("#112233"))), color_style("#112233").unwrap(), "or the character's own colour");
}

/// figure.js STANDS: each look's drawn standing height at scale 1 (m).
fn stands() -> Vec<(String, f64)> {
	let line = FIGURE_JS.lines().find(|l| l.starts_with("const STANDS = {")).expect("figure.js STANDS");
	let inner = line.split_once('{').unwrap().1.split_once('}').unwrap().0;
	inner
		.split(',')
		.map(|pair| {
			let (k, v) = pair.split_once(':').unwrap();
			(k.trim().trim_matches('"').to_string(), v.trim().parse::<f64>().unwrap())
		})
		.collect()
}

#[test]
fn drawn_heights_as_verify_look_body() {
	// figure.js BODY.cube: the cube look's body as a share of the rig's own
	let body = 0.943;
	let stand = drawn("cube", None, &STAND_POS, &STAND_QUAT, 0).2[1] * body;
	let (tp, tq) = tpose();
	let t = drawn("cube", None, &tp, &tq, 0).2[1] * body;
	assert!((stand - 1.653).abs() < 0.002, "the cube look stands {stand} m tall with the arms down at its body");
	assert!((t - 1.658).abs() < 0.002, "and {t} m in the T-pose");
	let table = stands();
	assert_eq!(table.len(), looks::NAMES.len(), "STANDS names every look");
	for name in looks::NAMES {
		let want = table.iter().find(|(k, _)| k == name).unwrap_or_else(|| panic!("STANDS has no {name}")).1;
		let got = drawn(name, None, &STAND_POS, &STAND_QUAT, 0).2[1];
		assert!((want - got).abs() < 0.0006, "{name}: STANDS {want} against the drawn {got} m");
	}
}

#[test]
fn sized_block_look_stands_where_the_clip_has_its_joints() {
	// a clip of two frames: the stand pose, then the same at half size and moved; the viewer's look at scale 0.5
	let scale = 0.5;
	let mut pos = STAND_POS.to_vec();
	pos.extend(STAND_POS.chunks(3).flat_map(|p| [f32r(p[0] * scale + 1.25), f32r(p[1] * scale), f32r(p[2] * scale - 0.5)]));
	let mut quat = STAND_QUAT.to_vec();
	quat.extend_from_slice(&STAND_QUAT);
	let mut look = built("block", None, Some("#a9bf98"));
	looks::sized_set_pose(&mut look, scale, &pos, &quat, 1, None);
	let world = look.graph.world(look.root, None);
	let joints = &look.graph.nodes[look.root].children;
	assert_eq!(joints.len() >= JOINT_COUNT, true, "the look's first children are its joints");
	for j in 0..JOINT_COUNT {
		let w = world[joints[j]];
		let want = [pos[(JOINT_COUNT + j) * 3], pos[(JOINT_COUNT + j) * 3 + 1], pos[(JOINT_COUNT + j) * 3 + 2]];
		assert!(looks::distance([w[12], w[13], w[14]], want) < 1e-5, "{} of the viewer's figure is where the clip has it", rig17().joints[j]);
	}
}
