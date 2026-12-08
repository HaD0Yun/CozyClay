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

/// The owner's sheets of what this lane draws as a picture: flat lettering, the page's canvas (left) beside the port's
/// lettering from the bundled typeface (right), one PNG per text object and frame, into `CC_FIGURE_SHEETS`.
#[test]
fn lettering_sheets() {
	let (Some(inputs), Some(out)) = (Inputs::from_env(), std::env::var_os("CC_FIGURE_SHEETS")) else {
		eprintln!("skipped (CC_PICTURE_CORPUS, CC_PICTURE_JS and CC_FIGURE_SHEETS are not all set)");
		return;
	};
	let out = std::path::PathBuf::from(out);
	std::fs::create_dir_all(&out).unwrap();
	let mut written = 0;
	for (doc, name) in inputs.captures() {
		if !name.starts_with("toon-") && !name.starts_with("plain-") && !name.starts_with("off-") {
			continue;
		}
		let cap = inputs.capture(&doc, &name).unwrap();
		let Some(dump) = &cap.dump else { continue };
		let Ok(d) = cap.document(inputs.corpus()) else { continue };
		let Some(scene) = cc_gpu::trace::active_scene(&d) else { continue };
		for o in scene.get("objects").and_then(|v| v.as_arr()).unwrap_or(&[]) {
			if o.get("renderer").and_then(|v| v.as_str()) != Some("text") {
				continue;
			}
			let id = o.get("id").and_then(|v| v.as_str()).unwrap_or("");
			let t = cc_gpu::text::stored_text(o);
			if cc_gpu::text::text_is_solid(&t) {
				continue;
			}
			let node = dump.nodes.iter().find(|n| n.kind == "Mesh" && n.owner == cc_gpu::trace::Owner::Object(id.to_string()));
			let Some(tex) = node.and_then(|n| n.materials.first()).and_then(|u| cap.material(u)).and_then(|m| m.texture("map")) else { continue };
			let Some((w, h, blob)) = tex.texels() else { continue };
			let js = blob.bytes(&cap.run).unwrap();
			let (width, height, rows) = cc_gpu::text::layout(&t);
			let (_, _, ppm) = cc_gpu::text::flat_texture_size(&t, width, height);
			let ours = cc_gpu::text::flat_lettering(&t, &rows, w, h, ppm);
			// side by side on a mid grey, so white lettering on clear shows
			let (sw, sh) = (w * 2 + 8, h);
			let mut sheet = vec![0u8; (sw * sh * 4) as usize];
			for px in sheet.chunks_mut(4) {
				px.copy_from_slice(&[96, 96, 96, 255]);
			}
			for (k, img) in [(0u32, &js), (w + 8, &ours)] {
				for y in 0..h {
					for x in 0..w {
						let s = ((y * w + x) * 4) as usize;
						let a = img[s + 3] as u32;
						let d = (((y * sw) + x + k) * 4) as usize;
						for c in 0..3 {
							sheet[d + c] = ((img[s + c] as u32 * a + 96 * (255 - a)) / 255) as u8;
						}
					}
				}
			}
			let file = out.join(format!("{doc}-{name}-{id}.png"));
			std::fs::write(&file, cc_gpu::png::encode_rgba(sw, sh, &sheet)).unwrap();
			written += 1;
		}
	}
	eprintln!("lettering sheets: {written}");
}

/// Time of the module-case inputs (54 look builds), for the report beside the JS original's.
#[test]
fn looks_build_time() {
	let tints = [None, Some("#8a5a3c"), Some("#4f7cae"), Some("#d9a441"), Some("#2f5d8a"), Some("#7a3b3b")];
	let run = || {
		for n in looks::NAMES {
			for t in tints {
				looks::build(n, t, None).unwrap().unwrap();
			}
		}
	};
	run();
	let t = std::time::Instant::now();
	for _ in 0..5 {
		run();
	}
	eprintln!("looks 54 builds, ms per round: {:.1}", t.elapsed().as_secs_f64() * 1000.0 / 5.0);
}
