//! A picture module against the JS original's records (PORT-PICTURE.md, "Measure").
//!   cd native/kernel && CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> cargo test -j 2 -p cc-gpu --test traces -- --exact <module> --nocapture
//! prints `<module>: N of M cases the same` and the first differing cases, and passes when all are the same. Without
//! the two variables every check is skipped (it passes and says so). Map file: lanes do not change it; a module's
//! `check` (in its own file) is what the lane writes.
use cc_gpu::cases::Inputs;
use cc_gpu::measure::CaseResult;

fn run(module: &str, check: fn(&Inputs) -> Vec<CaseResult>) {
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("{module}: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let results = check(&inputs);
	let differ: Vec<&CaseResult> = results.iter().filter(|r| r.differs.is_some()).collect();
	println!("{module}: {} of {} cases the same", results.len() - differ.len(), results.len());
	for r in differ.iter().take(12) {
		println!("  {}: {}", r.case, r.differs.as_deref().unwrap_or(""));
	}
	assert!(!results.is_empty(), "{module}: no case was checked");
	assert!(differ.is_empty(), "{module}: {} of {} cases differ", differ.len(), results.len());
}

#[test]
fn from_trace() {
	run("from_trace", cc_gpu::from_trace::check);
}

#[test]
fn device() {
	run("device", cc_gpu::device::check);
}

#[test]
fn order() {
	run("order", cc_gpu::order::check);
}

#[test]
fn unlit() {
	run("unlit", cc_gpu::unlit::check);
}

#[test]
fn output() {
	run("output", cc_gpu::output::check);
}

#[test]
fn background() {
	run("background", cc_gpu::background::check);
}

#[test]
fn passes() {
	run("passes", cc_gpu::passes::check);
}

#[test]
fn capture() {
	run("capture", cc_gpu::capture::check);
}

#[test]
fn overlay() {
	run("overlay", cc_gpu::overlay::check);
}

#[test]
fn pick() {
	run("pick", cc_gpu::pick::check);
}

#[test]
fn lit() {
	run("lit", cc_gpu::lit::check);
}

#[test]
fn env_light() {
	run("env_light", cc_gpu::env_light::check);
}

#[test]
fn pmrem() {
	run("pmrem", cc_gpu::pmrem::check);
}

#[test]
fn transmission() {
	run("transmission", cc_gpu::transmission::check);
}

#[test]
fn surface_look() {
	run("surface_look", cc_gpu::surface_look::check);
}

#[test]
fn material_look() {
	run("material_look", cc_gpu::material_look::check);
}

#[test]
fn glow() {
	run("glow", cc_gpu::glow::check);
}

#[test]
fn lights() {
	run("lights", cc_gpu::lights::check);
}

#[test]
fn shadow() {
	run("shadow", cc_gpu::shadow::check);
}

#[test]
fn shadow_fit() {
	run("shadow_fit", cc_gpu::shadow_fit::check);
}

#[test]
fn stage_set() {
	run("stage_set", cc_gpu::stage_set::check);
}

#[test]
fn hdr() {
	run("hdr", cc_gpu::hdr::check);
}

#[test]
fn finish() {
	run("finish", cc_gpu::finish::check);
}

#[test]
fn occlusion() {
	run("occlusion", cc_gpu::occlusion::check);
}

#[test]
fn composite() {
	run("composite", cc_gpu::composite::check);
}

#[test]
fn effects() {
	run("effects", cc_gpu::effects::check);
}

#[test]
fn effect_meshes() {
	run("effect_meshes", cc_gpu::effect_meshes::check);
}

#[test]
fn looks() {
	run("looks", cc_gpu::looks::check);
}

#[test]
fn look_parts() {
	run("look_parts", cc_gpu::look_parts::check);
}

#[test]
fn look_solids() {
	run("look_solids", cc_gpu::look_solids::check);
}

#[test]
fn look_block() {
	run("look_block", cc_gpu::look_block::check);
}

#[test]
fn look_box() {
	run("look_box", cc_gpu::look_box::check);
}

#[test]
fn look_cube() {
	run("look_cube", cc_gpu::look_cube::check);
}

#[test]
fn look_capsule() {
	run("look_capsule", cc_gpu::look_capsule::check);
}

#[test]
fn look_mannequin() {
	run("look_mannequin", cc_gpu::look_mannequin::check);
}

#[test]
fn look_loft() {
	run("look_loft", cc_gpu::look_loft::check);
}

#[test]
fn look_slab() {
	run("look_slab", cc_gpu::look_slab::check);
}

#[test]
fn look_stick() {
	run("look_stick", cc_gpu::look_stick::check);
}

#[test]
fn skin_pose() {
	run("skin_pose", cc_gpu::skin_pose::check);
}

#[test]
fn rig() {
	run("rig", cc_gpu::rig::check);
}

#[test]
fn part_colours() {
	run("part_colours", cc_gpu::part_colours::check);
}

#[test]
fn characters() {
	run("characters", cc_gpu::characters::check);
}

#[test]
fn text() {
	run("text", cc_gpu::text::check);
}
