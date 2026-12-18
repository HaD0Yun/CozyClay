//! The trace check, one test per module (src/trace.rs):
//!   CC_POSE_TRACES=<traces dir> cargo test -j 2 -p cc-pose --test traces -- --exact <rust module name>
//! prints `<module>: F traced functions, P of N samples pass (S not ported)` and passes when all N pass.
use cc_pose::trace::check_module;
use std::path::PathBuf;

fn check(module: &str) {
	let Some(dir) = std::env::var_os("CC_POSE_TRACES").map(PathBuf::from) else {
		eprintln!("CC_POSE_TRACES is not set: no traces to check");
		return;
	};
	let (_, _, adapters) = cc_pose::m::MODULES.iter().find(|(m, _, _)| *m == module).expect("module in the list");
	let r = check_module(&dir, module, adapters);
	println!("{module}: {} traced functions, {} of {} samples pass ({} not ported)", r.functions, r.pass, r.samples, r.not_ported);
	for d in r.differ.iter().take(20) {
		println!("  differ: {d}");
	}
	assert_eq!(r.pass, r.samples, "{module}: not every sample passes");
}
#[test]
fn motion_ik() {
	check("motion/ik.js");
}
#[test]
fn motion_find_bone() {
	check("motion/find-bone.js");
}
#[test]
fn motion_fix_weight() {
	check("motion/fix-weight.js");
}
#[test]
fn motion_fix_keys() {
	check("motion/fix-keys.js");
}
#[test]
fn rig_model() {
	check("rig-model.js");
}
#[test]
fn poses() {
	check("poses.js");
}
#[test]
fn motion_fingers() {
	check("motion/fingers.js");
}
#[test]
fn motion_ik_key_json() {
	check("motion/ik-key-json.js");
}
#[test]
fn motion_placement_keys() {
	check("motion/placement-keys.js");
}
#[test]
fn motion3_rigs_index() {
	check("motion3/rigs/index.js");
}
#[test]
fn motion3_compiler_skeleton() {
	check("motion3/compiler/skeleton.js");
}
#[test]
fn motion3_compiler_math() {
	check("motion3/compiler/math.js");
}
#[test]
fn motion_fix_collisions() {
	check("motion/fix-collisions.js");
}
#[test]
fn motion_far_box() {
	check("motion/far-box.js");
}
#[test]
fn motion_collision_blockers() {
	check("motion/collision-blockers.js");
}
#[test]
fn motion_contact_project() {
	check("motion/contact-project.js");
}
#[test]
fn motion_ik_drag() {
	check("motion/ik-drag.js");
}
#[test]
fn motion3_qa_checks() {
	check("motion3/qa/checks.js");
}
#[test]
fn motion_range_pin() {
	check("motion/range-pin.js");
}
#[test]
fn range_pin_object_transform() {
	check("range-pin-object-transform.js");
}
#[test]
fn motion_physics_review() {
	check("motion/physics-review.js");
}
#[test]
fn motion3_take_edit() {
	check("motion3/take-edit.js");
}
#[test]
fn motion3_take_baked() {
	check("motion3/take-baked.js");
}
#[test]
fn commands_motion_timing() {
	check("commands/motion-timing.js");
}
#[test]
fn domains_motion_take_source() {
	check("domains/motion/take-source.js");
}
#[test]
fn domains_motion_motion_intent_codec() {
	check("domains/motion/motion-intent-codec.js");
}
#[test]
fn domains_motion_motion_range_pin_rules() {
	check("domains/motion/motion-range-pin-rules.js");
}
#[test]
fn domains_motion_fix_islands() {
	check("domains/motion/fix-islands.js");
}
#[test]
fn motion_pose_fill() {
	check("motion/pose-fill.js");
}
#[test]
fn motion3_bricks_authored_keys() {
	check("motion3/bricks/authored-keys.js");
}
#[test]
fn motion3_bricks_forward() {
	check("motion3/bricks/forward.js");
}
#[test]
fn motion3_bricks_reverse() {
	check("motion3/bricks/reverse.js");
}
#[test]
fn motion3_bricks_soma() {
	check("motion3/bricks/soma.js");
}
#[test]
fn motion_pose_breakdown() {
	check("motion/pose-breakdown.js");
}
#[test]
fn motion_pose_key_door() {
	check("motion/pose-key-door.js");
}
#[test]
fn domains_motion() {
	check("domains/motion.js");
}
#[test]
fn domains_motion_pose_keys() {
	check("domains/motion/pose-keys.js");
}
#[test]
fn commands_motion() {
	check("commands/motion.js");
}
#[test]
fn posestudio() {
	check("posestudio.jsx");
}
#[test]
fn pose_gizmo() {
	check("pose-gizmo.js");
}
#[test]
fn motion_ik_pick() {
	check("motion/ik-pick.js");
}
#[test]
fn motion_ik_exposure() {
	check("motion/ik-exposure.js");
}
#[test]
fn motion_fingertip_pick() {
	check("motion/fingertip-pick.js");
}
#[test]
fn pose_key_ghosts() {
	check("pose-key-ghosts.jsx");
}
#[test]
fn fix_original_ghost() {
	check("fix-original-ghost.jsx");
}
#[test]
fn finger_handles() {
	check("finger-handles.jsx");
}
#[test]
fn pose_overlays() {
	check("pose-overlays.jsx");
}
#[test]
fn pose_entry() {
	check("pose-entry.js");
}
#[test]
fn pose_fade() {
	check("pose-fade.js");
}
#[test]
fn ik_camera() {
	check("ik-camera.js");
}
#[test]
fn poser_ui_rig_bridge() {
	check("poser/ui/rig-bridge.js");
}
