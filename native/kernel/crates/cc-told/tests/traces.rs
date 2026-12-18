//! The checked-in regression samples run by default. Set the directory below to replay the full external recording.
//! One test per told module: its port against its traces (cc_motion::trace). Written by tools/oracle/told/stubs.mjs.
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact <folder>_<module>
use cc_motion::trace::{check_module, Adapter};

fn check(module: &str, adapters: Vec<(&'static str, Adapter)>) {
	let dir = std::env::var_os("CC_TOLD_TRACES").map(std::path::PathBuf::from)
		.unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings"));
	let r = check_module(&dir, module, adapters).unwrap_or_else(|e| panic!("{e}"));
	let ok = r.not_ported.is_empty() && r.no_adapter.is_empty() && r.failures.is_empty();
	if r.functions == 0 {
		println!("{module}: no traced function (checked through its callers' traces and the told oracles)");
		return;
	}
	println!("{module}: {} traced functions, {} of {} samples pass", r.functions, r.passed, r.samples);
	if !ok {
		panic!("{module}: {} of {} samples pass; not ported: [{}]; no adapter: [{}]; failures:\n{}", r.passed, r.samples, r.not_ported.join(", "), r.no_adapter.join(", "), r.failures.join("\n"));
	}
}

#[test]
fn pi_compile_tool() {
	check("pi/compile-tool", cc_told::pi::compile_tool::adapters());
}

#[test]
fn pi_measure() {
	check("pi/measure", cc_told::pi::measure::adapters());
}

#[test]
fn pi_told() {
	check("pi/told", cc_told::pi::told::adapters());
}

#[test]
fn pi_span() {
	check("pi/span", cc_told::pi::span::adapters());
}

#[test]
fn pi_answer_parts() {
	check("pi/answer-parts", cc_told::pi::answer_parts::adapters());
}

#[test]
fn pi_scene_problems() {
	check("pi/scene-problems", cc_told::pi::scene_problems::adapters());
}

#[test]
fn pi_manual_parts() {
	check("pi/manual-parts", cc_told::pi::manual_parts::adapters());
}

#[test]
fn pi_hush() {
	check("pi/hush", cc_told::pi::hush::adapters());
}

#[test]
fn pi_balance() {
	check("pi/balance", cc_told::pi::balance::adapters());
}

#[test]
fn pi_low_rows() {
	check("pi/low-rows", cc_told::pi::low_rows::adapters());
}

#[test]
fn pi_inside() {
	check("pi/inside", cc_told::pi::inside::adapters());
}

#[test]
fn pi_edit() {
	check("pi/edit", cc_told::pi::edit::adapters());
}

#[test]
fn pi_shapes() {
	check("pi/shapes", cc_told::pi::shapes::adapters());
}

#[test]
fn pi_placed() {
	check("pi/placed", cc_told::pi::placed::adapters());
}

#[test]
fn pi_offender() {
	check("pi/offender", cc_told::pi::offender::adapters());
}

#[test]
fn pi_bodies() {
	check("pi/bodies", cc_told::pi::bodies::adapters());
}

#[test]
fn pi_gaps() {
	check("pi/gaps", cc_told::pi::gaps::adapters());
}

#[test]
fn pi_walk_told() {
	check("pi/walk-told", cc_told::pi::walk_told::adapters());
}

#[test]
fn pi_reach_why() {
	check("pi/reach-why", cc_told::pi::reach_why::adapters());
}

#[test]
fn pi_held_rows() {
	check("pi/held-rows", cc_told::pi::held_rows::adapters());
}

#[test]
fn pi_load_rows() {
	check("pi/load-rows", cc_told::pi::load_rows::adapters());
}

#[test]
fn pi_palm_rows() {
	check("pi/palm-rows", cc_told::pi::palm_rows::adapters());
}

#[test]
fn pi_instances() {
	check("pi/instances", cc_told::pi::instances::adapters());
}

#[test]
fn pi_prompt() {
	check("pi/prompt", cc_told::pi::prompt::adapters());
}

#[test]
fn pi_render() {
	check("pi/render", cc_told::pi::render::adapters());
}

#[test]
fn pi_outline() {
	check("pi/outline", cc_told::pi::outline::adapters());
}

#[test]
fn pi_figure() {
	check("pi/figure", cc_told::pi::figure::adapters());
}

#[test]
fn lowvis_jumps() {
	check("lowvis/jumps", cc_told::lowvis::jumps::adapters());
}

#[test]
fn studio_scene() {
	check("studio/scene", cc_told::studio::scene::adapters());
}

#[test]
fn studio_scene_pick() {
	check("studio/scene-pick", cc_told::studio::scene_pick::adapters());
}

#[test]
fn studio_line_objects() {
	check("studio/line-objects", cc_told::studio::line_objects::adapters());
}

#[test]
fn studio_take() {
	check("studio/take", cc_told::studio::take::adapters());
}

#[test]
fn studio_attach() {
	check("studio/attach", cc_told::studio::attach::adapters());
}

#[test]
fn studio_install() {
	check("studio/install", cc_told::studio::install::adapters());
}

#[test]
fn studio_contacts() {
	check("studio/contacts", cc_told::studio::contacts::adapters());
}

#[test]
fn studio_carried() {
	check("studio/carried", cc_told::studio::carried::adapters());
}

#[test]
fn studio_gaps() {
	check("studio/gaps", cc_told::studio::gaps::adapters());
}

#[test]
fn studio_tops() {
	check("studio/tops", cc_told::studio::tops::adapters());
}

#[test]
fn studio_first_hit() {
	check("studio/first-hit", cc_told::studio::first_hit::adapters());
}

#[test]
fn studio_figure() {
	check("studio/figure", cc_told::studio::figure::adapters());
}

#[test]
fn studio_parts() {
	check("studio/parts", cc_told::studio::parts::adapters());
}

#[test]
fn agent_motion_fit() {
	check("agent/motion-fit", cc_told::agent::motion_fit::adapters());
}

#[test]
fn agent_motion_sides() {
	check("agent/motion-sides", cc_told::agent::motion_sides::adapters());
}

#[test]
fn agent_motion_facts() {
	check("agent/motion-facts", cc_told::agent::motion_facts::adapters());
}

#[test]
fn agent_motion_props() {
	check("agent/motion-props", cc_told::agent::motion_props::adapters());
}

#[test]
fn agent_motion_request() {
	check("agent/motion-request", cc_told::agent::motion_request::adapters());
}

#[test]
fn agent_motion_left() {
	check("agent/motion-left", cc_told::agent::motion_left::adapters());
}

#[test]
fn agent_motion_since() {
	check("agent/motion-since", cc_told::agent::motion_since::adapters());
}

#[test]
fn agent_motion_leftovers() {
	check("agent/motion-leftovers", cc_told::agent::motion_leftovers::adapters());
}

#[test]
fn agent_motion_kept() {
	check("agent/motion-kept", cc_told::agent::motion_kept::adapters());
}

#[test]
fn agent_motion_engine() {
	check("agent/motion-engine", cc_told::agent::motion_engine::adapters());
}

#[test]
fn agent_motion_run() {
	check("agent/motion-run", cc_told::agent::motion_run::adapters());
}

#[test]
fn agent_human_kernel_install() {
	check("agent/human-kernel-install", cc_told::agent::human_kernel_install::adapters());
}

#[test]
fn agent_human_kernel_motion() {
	check("agent/human-kernel-motion", cc_told::agent::human_kernel_motion::adapters());
}

#[test]
fn agent_motion_door() {
	check("agent/motion-door", cc_told::agent::motion_door::adapters());
}

#[test]
fn records_scene_objects() {
	check("records/scene_objects", cc_told::records::scene_objects::adapters());
}

#[test]
fn records_scenes() {
	check("records/scenes", cc_told::records::scenes::adapters());
}

#[test]
fn records_scene_form() {
	check("records/scene_form", cc_told::records::scene_form::adapters());
}

#[test]
fn records_object_made() {
	check("records/object_made", cc_told::records::object_made::adapters());
}

#[test]
fn records_rigs() {
	check("records/rigs", cc_told::records::rigs::adapters());
}

#[test]
fn records_codec() {
	check("records/codec", cc_told::records::codec::adapters());
}

#[test]
fn records_literal() {
	check("records/literal", cc_told::records::literal::adapters());
}

#[test]
fn records_take_source() {
	check("records/take_source", cc_told::records::take_source::adapters());
}
