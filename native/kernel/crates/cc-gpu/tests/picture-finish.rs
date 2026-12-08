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
