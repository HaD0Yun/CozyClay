//! The map's shared base against the JS original (tools/oracle/shapes/base.mjs, set "base"): sculpt-matrix.js,
//! sculpt-noise.js and the three.js geometry and matrix operations (buffer.rs).
mod support;

use cc_shape::buffer::{self, Mat4};
use cc_shape::matrix;
use cc_shape::noise::{self, Seed};
use cc_shape::oracle::{oracle_dir, read_case, CaseWriter, Tv};
use support::{diff, diff_geometry};

fn case(id: &str) -> Option<Tv> {
	let dir = oracle_dir("base")?;
	Some(read_case(&dir, id).expect("base case"))
}
fn v3(t: &Tv) -> [f64; 3] {
	let n = t.nums().unwrap();
	[n[0], n[1], n[2]]
}
fn m4(t: &Tv) -> Mat4 {
	let n = t.nums().unwrap();
	std::array::from_fn(|i| n[i])
}
fn nums(v: &[f64]) -> Tv {
	Tv::Arr(v.iter().map(|&x| Tv::Num(x)).collect())
}
fn finish(name: &str, out: Vec<String>) {
	assert!(out.is_empty(), "{name}: {} differ:\n{}", out.len(), out.join("\n"));
}

#[test]
fn matrix_matches_js() {
	let Some(c) = case("matrix") else { return eprintln!("CC_SHAPE_ORACLE is not set") };
	let mut out = Vec::new();
	for (i, row) in c.get("rows").unwrap().arr().unwrap().iter().enumerate() {
		if let Some(id) = row.get("identity") {
			diff(id, &nums(&matrix::identity()), "identity", &mut out, 40);
			diff(row.get("notArray").unwrap(), &nums(&matrix::compose_matrix([1.0, 2.0, 3.0], None, 1.0)), "notArray", &mut out, 40);
			continue;
		}
		let m = matrix::compose_matrix(v3(row.get("position").unwrap()), Some(v3(row.get("rotation").unwrap())), row.get("scale").unwrap().num().unwrap());
		diff(row.get("compose").unwrap(), &nums(&m), &format!("{i}/compose"), &mut out, 40);
		let n = m4(row.get("n").unwrap());
		diff(row.get("multiply").unwrap(), &nums(&matrix::multiply(&m4(row.get("compose").unwrap()), &n)), &format!("{i}/multiply"), &mut out, 40);
		diff(row.get("apply").unwrap(), &nums(&matrix::apply_matrix(&m4(row.get("compose").unwrap()), v3(row.get("point").unwrap()))), &format!("{i}/apply"), &mut out, 40);
		diff(row.get("invertRigid").unwrap(), &nums(&matrix::invert_rigid(&n)), &format!("{i}/invertRigid"), &mut out, 40);
		diff(row.get("reflectX").unwrap(), &nums(&matrix::reflect_x(&m4(row.get("compose").unwrap()))), &format!("{i}/reflectX"), &mut out, 40);
	}
	finish("matrix", out);
}

#[test]
fn noise_matches_js() {
	let Some(c) = case("noise") else { return eprintln!("CC_SHAPE_ORACLE is not set") };
	let mut out = Vec::new();
	for row in c.get("partSeed").unwrap().arr().unwrap() {
		let seed = match row.get("seed").unwrap() {
			Tv::Str(s) => Seed::Word(s.clone()),
			t => Seed::Num(t.num().unwrap()),
		};
		let got = noise::part_seed(row.get("id").unwrap().str().unwrap(), &seed, row.get("stream").unwrap().num().unwrap());
		if got as f64 != row.get("out").unwrap().num().unwrap() {
			out.push(format!("partSeed {:?} {seed:?}: js {:?} rust {got}", row.get("id"), row.get("out")));
		}
	}
	for row in c.get("random").unwrap().arr().unwrap() {
		let mut r = noise::SeededRandom::new(row.get("seed").unwrap().num().unwrap());
		let got: Vec<f64> = (0..64).map(|_| r.next()).collect();
		diff(row.get("out").unwrap(), &nums(&got), "random", &mut out, 40);
	}
	for (i, row) in c.get("fbm").unwrap().arr().unwrap().iter().enumerate() {
		let g = |k: &str| row.get(k).unwrap().num().unwrap();
		diff(row.get("out").unwrap(), &Tv::Num(noise::fbm3(g("x"), g("y"), g("z"), g("seed"))), &format!("fbm/{i}"), &mut out, 40);
	}
	finish("noise", out);
}

#[test]
fn buffer_matches_js() {
	let Some(c) = case("buffer") else { return eprintln!("CC_SHAPE_ORACLE is not set") };
	let mut out = Vec::new();
	for (i, row) in c.get("rows").unwrap().arr().unwrap().iter().enumerate() {
		let input = row.get("input").unwrap().geometry().unwrap();
		let m = m4(row.get("matrix").unwrap());
		let p = m4(row.get("other").unwrap());
		let geometry = |k: &str| row.get(k).unwrap().geometry().unwrap();
		let mut g = input.clone();
		g.apply_matrix4(&m);
		diff_geometry(&geometry("applyMatrix4"), &g, &format!("{i}/applyMatrix4"), &mut out);
		let s = v3(row.get("scaleBy").unwrap());
		let mut g = input.clone();
		g.scale(s[0], s[1], s[2]);
		diff_geometry(&geometry("scale"), &g, &format!("{i}/scale"), &mut out);
		let t = v3(row.get("translateBy").unwrap());
		let mut g = input.clone();
		g.translate(t[0], t[1], t[2]);
		diff_geometry(&geometry("translate"), &g, &format!("{i}/translate"), &mut out);
		let mut g = input.clone();
		g.delete_attribute("normal");
		g.compute_vertex_normals();
		diff_geometry(&geometry("normalsFresh"), &g, &format!("{i}/normalsFresh"), &mut out);
		let mut g = input.clone();
		g.apply_matrix4(&m);
		g.compute_vertex_normals();
		diff_geometry(&geometry("normalsAgain"), &g, &format!("{i}/normalsAgain"), &mut out);
		diff_geometry(&geometry("nonIndexed"), &input.to_non_indexed(), &format!("{i}/nonIndexed"), &mut out);
		let mut moved = input.clone();
		moved.apply_matrix4(&m);
		diff_geometry(&geometry("merged"), &buffer::merge_geometries(&[input.clone(), moved.clone()]).unwrap(), &format!("{i}/merged"), &mut out);
		diff(row.get("invert").unwrap(), &nums(&buffer::mat4_invert(&m)), &format!("{i}/invert"), &mut out, 40);
		diff(row.get("premultiply").unwrap(), &nums(&buffer::mat4_premultiply(&m, &p)), &format!("{i}/premultiply"), &mut out, 40);
		diff(row.get("multiply").unwrap(), &nums(&buffer::mat4_multiply(&m, &p)), &format!("{i}/multiply"), &mut out, 40);
		let b = moved.bounding_box();
		diff(row.get("boundingBox").unwrap(), &Tv::Obj(vec![("min".into(), nums(&b.min)), ("max".into(), nums(&b.max))]), &format!("{i}/boundingBox"), &mut out, 40);
	}
	let _ = CaseWriter::new();
	finish("buffer", out);
}

/// The trace harness reads what the lanes' tests read: every traced case of every set, its expanded parts and each
/// traced part's geometries.
#[test]
fn traces_read() {
	for set in ["objects", "calls", "csg"] {
		let (mut parts, mut geometries) = (0, 0);
		support::each_case(set, true, |_, case, out| {
			for row in support::traced_parts(case) {
				let id = row.get("id").and_then(Tv::str).unwrap();
				if support::expanded_part(case, id).is_none() {
					out.push(format!("{id}: not in expand"));
				}
				parts += 1;
				for key in ["raw", "detailed"] {
					if let Some(g) = row.get(key).filter(|g| g.get("attributes").is_some()) {
						if g.geometry().is_none() {
							out.push(format!("{id}/{key}: not a geometry"));
						}
						geometries += 1;
					}
				}
				if let Some(s) = row.get("solid") {
					if s.get("output").and_then(Tv::geometry).is_none() {
						out.push(format!("{id}/solid: no output"));
					}
					geometries += 1;
				}
			}
		});
		eprintln!("{set}: {parts} traced parts, {geometries} geometries");
	}
}
