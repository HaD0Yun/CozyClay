//! The checked-in regression samples run by default. Set the directory below to replay the full external recording.
//! One test per engine module: its port against its traces (src/trace.rs). Written by tools/oracle/stubs.mjs.
//!   CC_MOTION_TRACES=<traces dir> cargo test -p cc-motion --test traces -- --exact <module>
use cc_motion::m;
use cc_motion::trace::{check_module, Adapter};

fn check(module: &str, adapters: Vec<(&'static str, Adapter)>) {
	let dir = std::env::var_os("CC_MOTION_TRACES").map(std::path::PathBuf::from)
		.unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings"));
	let r = check_module(&dir, module, adapters).unwrap_or_else(|e| panic!("{e}"));
	let ok = r.not_ported.is_empty() && r.no_adapter.is_empty() && r.failures.is_empty();
	if r.functions == 0 {
		println!("{module}: no traced function (its values and functions are checked through its callers' traces, engine.js by the whole-engine oracle)");
		return;
	}
	println!("{module}: {} traced functions, {} of {} samples pass", r.functions, r.passed, r.samples);
	if !ok {
		panic!("{module}: {} of {} samples pass; not ported: [{}]; no adapter: [{}]; failures:\n{}", r.passed, r.samples, r.not_ported.join(", "), r.no_adapter.join(", "), r.failures.join("\n"));
	}
}

#[test]
fn air() {
	check("air", m::air::adapters());
}

#[test]
fn air_data() {
	check("air-data", m::air_data::adapters());
}

#[test]
fn air_legs() {
	check("air-legs", m::air_legs::adapters());
}

#[test]
fn air_told() {
	check("air-told", m::air_told::adapters());
}

#[test]
fn arm_turn() {
	check("arm-turn", m::arm_turn::adapters());
}

#[test]
fn balance() {
	check("balance", m::balance::adapters());
}

#[test]
fn body_parts() {
	check("body-parts", m::body_parts::adapters());
}

#[test]
fn carry() {
	check("carry", m::carry::adapters());
}

#[test]
fn checks() {
	check("checks", m::checks::adapters());
}

#[test]
fn engine() {
	check("engine", m::engine::adapters());
}

#[test]
fn floor_place() {
	check("floor-place", m::floor_place::adapters());
}

#[test]
fn flow() {
	check("flow", m::flow::adapters());
}

#[test]
fn foot_turn() {
	check("foot-turn", m::foot_turn::adapters());
}

#[test]
fn gait() {
	check("gait", m::gait::adapters());
}

#[test]
fn gait_data() {
	check("gait-data", m::gait_data::adapters());
}

#[test]
fn hand_hold() {
	check("hand-hold", m::hand_hold::adapters());
}

#[test]
fn hand_ramp() {
	check("hand-ramp", m::hand_ramp::adapters());
}

#[test]
fn hand_touch() {
	check("hand-touch", m::hand_touch::adapters());
}

#[test]
fn hand_turn() {
	check("hand-turn", m::hand_turn::adapters());
}

#[test]
fn held_reach() {
	check("held-reach", m::held_reach::adapters());
}

#[test]
fn held_swing() {
	check("held-swing", m::held_swing::adapters());
}

#[test]
fn knee() {
	check("knee", m::knee::adapters());
}

#[test]
fn leg_reach() {
	check("leg-reach", m::leg_reach::adapters());
}

#[test]
fn legs() {
	check("legs", m::legs::adapters());
}

#[test]
fn legs_told() {
	check("legs-told", m::legs_told::adapters());
}

#[test]
fn line() {
	check("line", m::line::adapters());
}

#[test]
fn line_memo() {
	check("line-memo", m::line_memo::adapters());
}

#[test]
fn line_point() {
	check("line-point", m::line_point::adapters());
}

#[test]
fn line_push() {
	check("line-push", m::line_push::adapters());
}

#[test]
fn line_told() {
	check("line-told", m::line_told::adapters());
}

#[test]
fn load() {
	check("load", m::load::adapters());
}

#[test]
fn low_reach() {
	check("low-reach", m::low_reach::adapters());
}

#[test]
fn mass() {
	check("mass", m::mass::adapters());
}

#[test]
fn math() {
	check("math", m::math::adapters());
}

#[test]
fn notes() {
	check("notes", m::notes::adapters());
}

#[test]
fn own_body() {
	check("own-body", m::own_body::adapters());
}

#[test]
fn pace() {
	check("pace", m::pace::adapters());
}

#[test]
fn parts() {
	check("parts", m::parts::adapters());
}

#[test]
fn path() {
	check("path", m::path::adapters());
}

#[test]
fn place() {
	check("place", m::place::adapters());
}

#[test]
fn posture() {
	check("posture", m::posture::adapters());
}

#[test]
fn prop_frame() {
	check("prop-frame", m::prop_frame::adapters());
}

#[test]
fn prop_keys() {
	check("prop-keys", m::prop_keys::adapters());
}

#[test]
fn reach() {
	check("reach", m::reach::adapters());
}

#[test]
fn ride() {
	check("ride", m::ride::adapters());
}

#[test]
fn share() {
	check("share", m::share::adapters());
}

#[test]
fn size() {
	check("size", m::size::adapters());
}

#[test]
fn solve() {
	check("solve", m::solve::adapters());
}

#[test]
fn spec_layers() {
	check("spec-layers", m::spec_layers::adapters());
}

#[test]
fn step_up() {
	check("step-up", m::step_up::adapters());
}

#[test]
fn take() {
	check("take", m::take::adapters());
}

#[test]
fn terrain() {
	check("terrain", m::terrain::adapters());
}

#[test]
fn touch() {
	check("touch", m::touch::adapters());
}

#[test]
fn walk_top() {
	check("walk-top", m::walk_top::adapters());
}
