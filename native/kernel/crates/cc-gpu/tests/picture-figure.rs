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

/// A wide corpus made by calling the JS original on generated inputs (`CC_FIGURE_WIDE`, a folder with
/// `module-cases/looks-posed.jsonl` and `module-cases/text-sweep.jsonl`): every look posed by setPose (several
/// frames, grips, tints, the character's colour, sizedLook's scales) and by followBones (bone matrices with scale,
/// missing joints, finger turns about the closed-hand threshold); text records over every printable character, line
/// and size limits, repairs of odd fields, and the solid letters' geometry.
#[test]
fn wide_corpus() {
	use cc_doc::json::Value;
	let Some(dir) = std::env::var_os("CC_FIGURE_WIDE") else {
		eprintln!("skipped (CC_FIGURE_WIDE is not set)");
		return;
	};
	let inputs = Inputs { corpus: dir.into(), js: Default::default() };
	let nums = |v: &Value| -> Vec<f64> { v.as_arr().unwrap_or(&[]).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect() };
	let opt_str = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
	let mut differ = vec![];
	let mut total = 0;
	for c in inputs.module_cases("looks-posed").expect("looks-posed cases") {
		total += 1;
		let a = c.args.as_arr().unwrap();
		let (look, tint, colour) = (a[0].as_str().unwrap(), opt_str(a.get(1)), opt_str(a.get(2)));
		let label = format!("{} {look} {tint:?} {colour:?}", c.fn_name);
		let Some(out) = &c.out else {
			differ.push(format!("{label}: the JS threw {:?}", c.threw));
			continue;
		};
		let body = match c.fn_name.as_str() {
			"setPose" => {
				let (pos, quat) = (nums(&a[3]), nums(&a[4]));
				let frame = a[5].as_f64().unwrap() as usize;
				let grip = a[6].get("Left").map(|_| [a[6].get("Left").and_then(Value::as_f64) == Some(1.0), a[6].get("Right").and_then(Value::as_f64) == Some(1.0)]);
				let scale = a[7].as_f64().unwrap();
				let mut body = looks::build(look, tint.as_deref(), colour.as_deref()).unwrap().unwrap();
				if scale != 1.0 {
					body.graph.nodes[body.root].scale = [scale; 3];
				}
				looks::sized_set_pose(&mut body, scale, &pos, &quat, frame, grip);
				body
			}
			"followBones" => {
				let bones: Vec<Option<looks::M4>> = a[3].as_arr().unwrap().iter().map(|b| (!b.is_null()).then(|| nums(b).try_into().unwrap())).collect();
				let fingers: Vec<Option<looks::Q>> = a[5].as_arr().unwrap().iter().map(|q| (!q.is_null()).then(|| nums(q).try_into().unwrap())).collect();
				let closed = cc_gpu::skin_pose::hands_closed([fingers[0], fingers[1]]);
				cc_gpu::skin_pose::posed_look(look, tint.as_deref(), colour.as_deref(), &bones, a[4].as_f64().unwrap(), closed).unwrap()
			}
			f => panic!("unknown case {f}"),
		};
		if let Some(d) = looks::same_graph(&body.graph, body.root, out) {
			differ.push(format!("{label}: {d}"));
		}
	}
	for c in inputs.module_cases("text-sweep").expect("text-sweep cases") {
		total += 1;
		let raw = c.args.as_arr().unwrap()[0].clone();
		let label = format!("text {}", raw.to_json().chars().take(60).collect::<String>());
		let out = c.out.as_ref().unwrap();
		let t = cc_gpu::text::normalize_text(&raw);
		let js_t = out.get("text").unwrap();
		let same_n = |k: &str, v: f64| js_t.get(k).and_then(Value::as_f64).is_some_and(|x| cc_gpu::measure::same_num(x, v));
		if js_t.get("value").and_then(Value::as_str) != Some(t.value.as_str()) || js_t.get("align").and_then(Value::as_str) != Some(t.align.as_str()) || !same_n("size", t.size) || !same_n("depth", t.depth) {
			differ.push(format!("{label}: normalizeText {} vs {t:?}", js_t.to_json().chars().take(120).collect::<String>()));
			continue;
		}
		if out.get("solid").and_then(Value::as_bool) != Some(cc_gpu::text::text_is_solid(&t)) {
			differ.push(format!("{label}: textIsSolid"));
			continue;
		}
		let (w, h, rows) = cc_gpu::text::layout(&t);
		let jl = out.get("layout").unwrap();
		let jrows = jl.get("rows").and_then(Value::as_arr).unwrap();
		let rows_same = jrows.len() == rows.len()
			&& jrows.iter().zip(&rows).all(|(j, r)| {
				j.get("text").and_then(Value::as_str) == Some(r.text.as_str()) && [("width", r.width), ("x", r.x), ("baseline", r.baseline)].iter().all(|(k, v)| j.get(k).and_then(Value::as_f64).is_some_and(|x| cc_gpu::measure::same_num(x, *v)))
			});
		if !rows_same || !cc_gpu::measure::same_num(jl.get("width").and_then(Value::as_f64).unwrap(), w) || !cc_gpu::measure::same_num(jl.get("height").and_then(Value::as_f64).unwrap(), h) {
			differ.push(format!("{label}: textLayout"));
			continue;
		}
		let object = Value::obj(vec![("renderer", Value::str("text")), ("text", raw.clone())]);
		let tm = cc_gpu::text::text_meshes(&object, false);
		let lines = out.get("lines").and_then(Value::as_arr).unwrap();
		if tm.flat.is_none() && lines.len() != tm.meshes.len() {
			differ.push(format!("{label}: {} lines vs {}", lines.len(), tm.meshes.len()));
			continue;
		}
		if tm.flat.is_none() {
			if let Some(d) = lines.iter().zip(&tm.meshes).find_map(|(j, (g, _))| looks::same_geometry(g, j)) {
				differ.push(format!("{label}: {d}"));
			}
		}
	}
	for c in inputs.module_cases("rig-models").expect("rig-models cases") {
		total += 1;
		let model = c.args.as_arr().unwrap()[0].as_str().unwrap().to_string();
		let label = format!("rig {model}");
		let sk = cc_gpu::rig::skeleton(&model);
		let (out, sk) = match (&c.out, sk) {
			(None, Err(e)) => {
				if c.threw.as_deref() != Some(e.as_str()) {
					differ.push(format!("{label}: threw {:?} vs {e:?}", c.threw));
				}
				continue;
			}
			(Some(o), Ok(s)) => (o, s),
			(o, s) => {
				differ.push(format!("{label}: JS answered {} vs port {}", o.is_some(), s.is_ok()));
				continue;
			}
		};
		let names: Vec<String> = out.get("names").and_then(Value::as_arr).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
		let parents: Vec<Option<usize>> = nums(out.get("parents").unwrap()).iter().map(|&p| (p >= 0.0).then_some(p as usize)).collect();
		let mats = |k: &str| -> Vec<Vec<f64>> { out.get(k).and_then(Value::as_arr).unwrap().iter().map(nums).collect() };
		let (local, world, inv) = (mats("local"), mats("world"), mats("inverses"));
		let why = if names != sk.names {
			Some("names".to_string())
		} else if parents != sk.parents {
			Some("parents".into())
		} else {
			(0..names.len()).find_map(|i| {
				cc_gpu::measure::first_num_diff(&local[i], &sk.rest_local[i]).map(|d| format!("bone {i} local {d}"))
					.or_else(|| cc_gpu::measure::first_num_diff(&world[i], &sk.bind_world[i]).map(|d| format!("bone {i} world {d}")))
					.or_else(|| cc_gpu::measure::first_num_diff(&inv[i], &sk.bone_inverses[i]).map(|d| format!("bone {i} inverse {d}")))
			})
		};
		if let Some(w) = why {
			differ.push(format!("{label}: {w}"));
		}
	}
	// the looks' solids: solidsOf over the drawn block and cube looks, solids.js solidOf over drawn-solids.js's rows
	let flat = |s: &cc_gpu::look_solids::Solid| -> Vec<f64> {
		let mut o = vec![s.joint as f64];
		o.extend(s.v.iter().flatten());
		o.extend(s.t.iter().flatten().map(|&x| x as f64));
		o.extend(s.n.iter().flatten());
		for (p, q, a, b) in &s.e {
			o.extend([*p as f64, *q as f64]);
			o.extend(a.iter().chain(b.iter()));
		}
		o.extend(s.c.iter().chain(s.h.iter()));
		o
	};
	let flat_js = |s: &Value| -> Vec<f64> {
		let mut o = vec![s.get("joint").and_then(Value::as_f64).unwrap()];
		for k in ["v", "t", "n"] {
			for x in s.get(k).and_then(Value::as_arr).unwrap() {
				o.extend(nums(x));
			}
		}
		for x in s.get("e").and_then(Value::as_arr).unwrap() {
			let x = x.as_arr().unwrap();
			o.extend([x[0].as_f64().unwrap(), x[1].as_f64().unwrap()]);
			o.extend(nums(&x[2]).into_iter().chain(nums(&x[3])));
		}
		o.extend(nums(s.get("c").unwrap()).into_iter().chain(nums(s.get("h").unwrap())));
		o
	};
	for c in inputs.module_cases("look-solids").expect("look-solids cases") {
		total += 1;
		let a = c.args.as_arr().unwrap();
		let ours: Vec<cc_gpu::look_solids::Solid> = match c.fn_name.as_str() {
			"blockSolids" => cc_gpu::look_block::block_solids(),
			"cubeSolids" => cc_gpu::look_cube::cube_solids(),
			_ => a[1].as_arr().unwrap().iter().map(|r| {
				let v = r.get("v").and_then(Value::as_arr).unwrap().iter().map(|p| nums(p).try_into().unwrap()).collect();
				let t = r.get("t").and_then(Value::as_arr).unwrap().iter().map(|tri| nums(tri).iter().map(|&x| x as usize).collect()).collect();
				cc_gpu::look_solids::solid_of(r.get("joint").and_then(Value::as_f64).unwrap() as usize, v, t)
			}).collect(),
		};
		let js = c.out.as_ref().and_then(Value::as_arr).unwrap();
		let why = if js.len() != ours.len() {
			Some(format!("{} solids vs {}", js.len(), ours.len()))
		} else {
			js.iter().zip(&ours).enumerate().find_map(|(i, (j, o))| cc_gpu::measure::first_num_diff(&flat_js(j), &flat(o)).map(|d| format!("solid {i}: {d}")))
		};
		if let Some(w) = why {
			differ.push(format!("look-solids {} {:?}: {w}", c.fn_name, a.first().and_then(Value::as_str)));
		}
	}
	// box people placed per frame (placeProxyFigure)
	for c in inputs.module_cases("proxy-place").expect("proxy-place cases") {
		total += 1;
		let a = c.args.as_arr().unwrap();
		let (placement, fallback_y, scale) = (&a[0], a[1].as_f64().unwrap(), a[2].as_f64().unwrap());
		let out = c.out.as_ref().unwrap();
		let (pos, q, posture, y) = cc_gpu::characters::place_proxy_figure(placement, fallback_y);
		let mat = looks::Mat { env_map_intensity: 0.0, ..looks::Mat::standard(looks::color_hex(0x1f4fb4), 1.0, 0.0) };
		let (mut g, root, body) = cc_gpu::characters::build_proxy_figure(mat);
		cc_gpu::characters::pose(&mut g, body, &posture);
		let node = g.node(looks::Kind::Group, None);
		g.nodes[node].children.push(root);
		g.nodes[root].parent = Some(node);
		(g.nodes[node].position, g.nodes[node].quaternion, g.nodes[node].scale) = (pos, q, [scale; 3]);
		let why = if !cc_gpu::measure::same_num(out.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN), y) {
			Some(format!("y {:?} vs {y}", out.get("y").map(|v| v.to_json())))
		} else {
			looks::same_graph(&g, node, out.get("node").unwrap())
		};
		if let Some(w) = why {
			differ.push(format!("placeProxyFigure {}: {w}", placement.to_json()));
		}
	}
	// part colours: the module's own check over the wide cases (<wide>/pc/module-cases/part-colours.jsonl)
	let pc = Inputs { corpus: inputs.corpus.join("pc"), js: Default::default() };
	for r in cc_gpu::part_colours::check(&pc) {
		total += 1;
		if let Some(why) = r.differs {
			differ.push(format!("{}: {why}", r.case));
		}
	}
	eprintln!("wide corpus: {} of {total} cases the same", total - differ.len());
	for d in differ.iter().take(30) {
		eprintln!("  {d}");
	}
	assert!(differ.is_empty(), "{} cases differ", differ.len());
}
