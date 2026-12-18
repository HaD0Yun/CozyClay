//! Lane picture-finish: every differing case of its modules, with the time each check took.
//!   cd native/kernel && CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> cargo test -j 2 -p cc-gpu --test picture-finish -- --nocapture --test-threads 1
//! `CC_FINISH_SHEETS=<dir>` also writes the finish frames beside their references (`finish`), one PNG per frame,
//! reference left, port right. Without the two corpus variables every test is skipped.
use cc_gpu::cases::Inputs;
use cc_gpu::measure::CaseResult;

fn all(module: &str, check: fn(&Inputs) -> Vec<CaseResult>) {
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("{module}: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let t = std::time::Instant::now();
	let results = check(&inputs);
	let ms = t.elapsed().as_millis();
	let differ: Vec<&CaseResult> = results.iter().filter(|r| r.differs.is_some()).collect();
	println!("{module}: {} of {} cases the same ({ms} ms)", results.len() - differ.len(), results.len());
	for r in &differ {
		println!("  {}: {}", r.case, r.differs.as_deref().unwrap_or(""));
	}
}

#[test]
fn finish_all() {
	all("finish", cc_gpu::finish::check);
}

#[test]
fn composite_all() {
	all("composite", cc_gpu::composite::check);
}

#[test]
fn occlusion_all() {
	all("occlusion", cc_gpu::occlusion::check);
}

#[test]
fn effects_all() {
	all("effects", cc_gpu::effects::check);
}

#[test]
fn effect_meshes_all() {
	all("effect_meshes", cc_gpu::effect_meshes::check);
}

/// The finish's fixed parts without the corpus: the looks as data, the line width rule.
#[test]
fn finish_looks() {
	let toon = cc_gpu::finish::finish_look("toon").expect("toon");
	assert_eq!(toon.line_width, 0.5);
	assert_eq!(toon.saturation, 1.1);
	assert!(cc_gpu::finish::finish_look("plain").is_some());
	assert!(cc_gpu::finish::finish_look("off").is_none());
	assert_eq!(cc_gpu::composite::look_for(Some("box"), false), Some("plain"));
	assert_eq!(cc_gpu::composite::look_for(None, true), Some("toon"));
	assert_eq!(cc_gpu::composite::look_for(Some("human"), false), None);
}

/// The lane's WGSL compiles on this machine's device (the effect programs with a stand-in for the renderer's prelude).
#[test]
fn wgsl_compiles() {
	let Ok(gpu) = cc_gpu::Gpu::headless() else {
		eprintln!("wgsl_compiles: skipped (no GPU)");
		return;
	};
	const PRELUDE: &str = "
fn cc_ambient_irradiance() -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_hemisphere_irradiance(n: vec3<f32>) -> vec3<f32> { return n * 0.0; }
fn cc_dir_count() -> u32 { return 0u; }
fn cc_dir_color(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_dir_direction(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_point_count() -> u32 { return 0u; }
fn cc_point_position(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_point_color(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_point_distance(i: u32) -> f32 { return 0.0; }
fn cc_point_decay(i: u32) -> f32 { return 0.0; }
fn cc_spot_count() -> u32 { return 0u; }
fn cc_spot_position(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_spot_color(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_spot_direction(i: u32) -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_spot_distance(i: u32) -> f32 { return 0.0; }
fn cc_spot_decay(i: u32) -> f32 { return 0.0; }
fn cc_spot_cone_cos(i: u32) -> f32 { return 0.0; }
fn cc_spot_penumbra_cos(i: u32) -> f32 { return 0.0; }
fn cc_distance_attenuation(d: f32, cutoff: f32, decay: f32) -> f32 { return 1.0; }
fn cc_spot_attenuation(a: f32, b: f32, c: f32) -> f32 { return 1.0; }
fn cc_tone_and_encode(c: vec3<f32>) -> vec3<f32> { return c; }
fn cc_fog_factor(d: f32) -> f32 { return 0.0; }
fn cc_fog_color() -> vec3<f32> { return vec3<f32>(0.0); }
fn cc_depth_ramp(z: f32, n: f32, f: f32, c: f32) -> f32 { return z; }
";
	let sources = [("finish", cc_gpu::finish::WGSL.to_string()), ("occlusion", cc_gpu::occlusion::WGSL.to_string()), ("composite", cc_gpu::composite::WGSL.to_string()), ("effect_meshes", format!("{PRELUDE}{}", cc_gpu::effect_meshes::WGSL))];
	for (name, src) in sources {
		let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
		let _ = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(src.into()) });
		let err = cc_gpu::block_on(scope.pop());
		assert!(err.is_none(), "{name}: {err:?}");
	}
}

/// The time of `evaluate_effects` on the module cases' inputs (every effects-simulate call), for the times beside
/// the JS original's (run with --release).
#[test]
fn effects_time() {
	use cc_doc::json::Value;
	use cc_gpu::effects::{evaluate_effects, EffectScene, Take};
	let Some(inputs) = Inputs::from_env() else { return };
	let cases = inputs.module_cases("effects-simulate").expect("cases");
	let mut docs: Vec<(String, Vec<Value>)> = Vec::new();
	for c in &cases {
		let id = c.args.as_arr().unwrap()[0].as_str().unwrap().to_string();
		if docs.iter().any(|(d, _)| *d == id) {
			continue;
		}
		let text = std::fs::read_to_string(inputs.corpus().join("docs").join(format!("{id}.json"))).unwrap();
		let doc = cc_doc::json::parse(&text).unwrap();
		let objects = cc_gpu::trace::active_scene(&doc).and_then(|s| s.get("objects")).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
		docs.push((id, objects));
	}
	let run = || {
		let mut n = 0;
		for c in &cases {
			let a = c.args.as_arr().unwrap();
			let objects = &docs.iter().find(|(d, _)| Some(d.as_str()) == a[0].as_str()).unwrap().1;
			let scene = EffectScene { lookup: EffectScene::lookup_of(objects), take: Take { fps: 24.0, frame_count: f64::NAN, tracks: None }, hidden: None, live: None };
			let records: Vec<&Value> = objects.iter().collect();
			n += evaluate_effects(&records, &scene, a[1].as_f64().unwrap(), None).1.len();
		}
		n
	};
	run();
	let t = std::time::Instant::now();
	for _ in 0..5 {
		run();
	}
	println!("effects_time: {} cases, {:.2} ms per pass", cases.len(), t.elapsed().as_secs_f64() * 1000.0 / 5.0);
}

/// Generated effect scenes against the JS original (`CC_EFFECTS_GEN=<effects-gen.jsonl>`, written by the review's
/// generator through simulate.js and state.js).
#[test]
fn effects_generated() {
	let Some(path) = std::env::var_os("CC_EFFECTS_GEN") else {
		eprintln!("effects_generated: skipped (CC_EFFECTS_GEN is not set)");
		return;
	};
	let results = cc_gpu::effects::check_generated(std::path::Path::new(&path));
	let differ: Vec<_> = results.iter().filter(|r| r.differs.is_some()).collect();
	println!("effects_generated: {} of {} cases the same", results.len() - differ.len(), results.len());
	for r in &differ {
		println!("  {}: {}", r.case, r.differs.as_deref().unwrap_or(""));
	}
}
