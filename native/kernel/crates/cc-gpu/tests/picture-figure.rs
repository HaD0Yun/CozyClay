//! Lane picture-figure: checks that the module measures can fail (negative controls), and the port's own invariants.
//!   cd native/kernel && CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> cargo test -j 2 -p cc-gpu --test picture-figure
use cc_gpu::cases::Inputs;
use cc_gpu::looks;

/// A look built for another name, or one vertex moved by 1e-3, is reported as differing.
#[test]
fn looks_measure_sees_a_difference() {
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let cases = inputs.module_cases("looks").expect("looks cases");
	let boxed = cases.iter().find(|c| c.args.as_arr().and_then(|a| a.first()).and_then(|v| v.as_str()) == Some("box")).expect("a box case");
	let out = boxed.out.as_ref().unwrap();
	let other = looks::build("capsule", None, None).unwrap().unwrap();
	assert!(looks::same_graph(&other.graph, other.root, out).is_some(), "a capsule look passed for a box case");
	let mut same = looks::build("box", None, None).unwrap().unwrap();
	assert!(looks::same_graph(&same.graph, same.root, out).is_none(), "the box look differs from its case");
	same.graph.geometries[0].position[4] += 1e-3;
	assert!(looks::same_graph(&same.graph, same.root, out).is_some(), "a moved vertex passed");
}

/// JS toFixed: ties to the larger magnitude, -0 as 0.
#[test]
fn to_fixed_is_javascript_to_fixed() {
	assert_eq!(looks::to_fixed(0.015625, 5), "0.01563");
	assert_eq!(looks::to_fixed(-0.015625, 5), "-0.01563");
	assert_eq!(looks::to_fixed(-0.0, 5), "0.00000");
	assert_eq!(looks::to_fixed(-1e-7, 5), "-0.00000");
	assert_eq!(looks::to_fixed(1.23456789, 4), "1.2346");
}
