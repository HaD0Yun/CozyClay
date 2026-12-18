//! Cast members on the stage: box people, the cast's default colours, the rig character's clay.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/proxy-figure-parts.js 44` (proxyYaw, buildProxyFigure and its pose, placeProxyFigure)
//! - `src/proxy-figure-shape.js` boxPersonBox (the three posture boxes; read by the drawing)
//! - `src/proxy-figure.jsx 45` (ProxyFigure: the matte material of the tint, the group at the placement)
//! - `src/stage-characters.jsx 144` (Character: a box person or a rig character; RiggedCharacter's clay: the body tint
//!   0.9 of the tint, the joints 0.62 of that; the rig model at 0.01 of the character's scale)
//! - `src/stage-startup-defaults.js` defaultCharacterTint, defaultCharacterColour (the cast's colours by place)
//!
//! Measured by: module cases proxy-figure-parts.jsonl; the box people of the dumps (their body under the placement:
//! the posture's box, the unit box geometry, the material).
use crate::fragment::Fragment;
use crate::looks::{box_geometry, color_mul, color_style, decompose, m_invert, m_mul, same_graph, same_value, Graph, Kind, Mat, Rgb, M4, V3};
use crate::measure::{same_num, CaseResult};
use cc_doc::json::Value;
use cc_doc::math as m;

pub const BOX_WIDTH: f64 = 0.5;
pub const BOX_DEPTH: f64 = 0.22;
pub const BOX_HEIGHT: f64 = 1.7;
pub const BOX_SIT_HEIGHT: f64 = 0.9;

/// `boxPersonBox(posture)`: (min, max) in the figure's own frame.
pub fn box_person_box(posture: &str) -> (V3, V3) {
	let (w, d) = (BOX_WIDTH / 2.0, BOX_DEPTH / 2.0);
	if posture == "lie" {
		return ([-w, 0.0, 0.0], [w, BOX_DEPTH, BOX_HEIGHT]);
	}
	([-w, 0.0, -d], [w, if posture == "sit" { BOX_SIT_HEIGHT } else { BOX_HEIGHT }, d])
}

/// `proxyYaw(rot)`: degrees to radians, 0 for a value that is not a finite number.
pub fn proxy_yaw(rot: f64) -> f64 {
	((if rot.is_finite() { rot } else { 0.0 }) * m::PI) / 180.0
}

/// `buildProxyFigure(material)`: (graph, root, body); the body posed to "stand".
pub fn build_proxy_figure(material: Mat) -> (Graph, usize, usize) {
	let mut g = Graph::default();
	let root = g.node(Kind::Group, None);
	let geo = g.geometry(box_geometry(1.0, 1.0, 1.0));
	let mat = g.material(material);
	let body = g.mesh(Kind::Mesh, Some(root), geo, mat);
	g.nodes[body].cast_shadow = true;
	g.nodes[body].receive_shadow = true;
	pose(&mut g, body, "stand");
	(g, root, body)
}

/// buildProxyFigure's `pose(posture)`: the unit box stretched and moved to the posture's box.
pub fn pose(g: &mut Graph, body: usize, posture: &str) {
	let (min, max) = box_person_box(posture);
	g.nodes[body].scale = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
	g.nodes[body].position = [(max[0] + min[0]) / 2.0, (max[1] + min[1]) / 2.0, (max[2] + min[2]) / 2.0];
}

const BOX_PERSON_COLOURS: [&str; 6] = ["#c4161c", "#1f4fb4", "#e0b21a", "#2e8b57", "#7b3fa6", "#e07020"];
const CAST_COLOURS: [&str; 4] = ["#8fa8c2", "#a9bf98", "#c79aa6", "#c9b7a4"];

/// `defaultCharacterColour(entry, index)`
pub fn default_character_colour(model: &str, index: usize) -> Option<&'static str> {
	(model == "x-bot-tpose" && index > 0).then(|| CAST_COLOURS[(index - 1) % CAST_COLOURS.len()])
}

/// `defaultCharacterTint(entry, index)`
pub fn default_character_tint(model: &str, index: usize) -> &'static str {
	if model == "proxy-figure" {
		return BOX_PERSON_COLOURS[index % BOX_PERSON_COLOURS.len()];
	}
	default_character_colour(model, index).unwrap_or("#ffffff")
}

/// ProxyFigure's material: one solid colour, matte, no reflection.
pub fn proxy_material(tint: Rgb) -> Mat {
	Mat { env_map_intensity: 0.0, ..Mat::standard(tint, 1.0, 0.0) }
}

/// RiggedCharacter's clay colours of a tint: (body, joints).
pub fn rig_clay(tint: Rgb) -> (Rgb, Rgb) {
	let body = color_mul(tint, 0.9);
	(body, color_mul(body, 0.62))
}

/// `placeProxyFigure(node, placement, fallbackY)`: the export's per-frame write of a box person's node from a sampled
/// placement `{ x, y, z, rot, posture }`: (the node's position, its quaternion (Euler 0, proxyYaw(rot), 0), the posture
/// the figure is posed to, the y used). A y that is not a finite number takes `fallback_y`; x and z are taken as they are
/// and become numbers where the matrix is written (JS ToNumber: a missing one is NaN, null 0). A rot that is not a finite
/// number is 0.
pub fn place_proxy_figure(placement: &Value, fallback_y: f64) -> (V3, crate::looks::Q, String, f64) {
	let num = |k: &str| match placement.get(k) {
		Some(Value::Num(n)) => Some(*n),
		_ => None,
	};
	let y = num("y").filter(|v| v.is_finite()).unwrap_or(fallback_y);
	let yaw = proxy_yaw(num("rot").unwrap_or(f64::NAN));
	// pose(posture = "stand"): an undefined posture is "stand"; any other value goes to boxPersonBox as it is
	let posture = match placement.get("posture") {
		None => "stand".to_string(),
		Some(Value::Str(p)) => p.clone(),
		Some(_) => String::new(),
	};
	let pos = [crate::text::js_number(placement.get("x")), y, crate::text::js_number(placement.get("z"))];
	(pos, crate::looks::q_from_euler_xyz(0.0, yaw, 0.0), posture, y)
}

/// A box person (`model: proxy-figure`) at its placement (the matrix of the group ProxyFigure mounts: position,
/// rotation [0, proxyYaw(rot), 0], scale), in its posture and tint.
pub fn proxy_figure(character: &Value, placement: &crate::frame::Mat4) -> Fragment {
	let tint = character.get("tint").and_then(Value::as_str).and_then(color_style).unwrap_or_else(|| color_style(default_character_tint("proxy-figure", 0)).unwrap());
	let (mut g, root, body) = build_proxy_figure(proxy_material(tint));
	pose(&mut g, body, character.get("posture").and_then(Value::as_str).unwrap_or("stand"));
	let place: M4 = placement.map(|x| x as f64);
	crate::looks::to_fragment(&g, root, Some(&place))
}

/// The module against the JS original's records: module cases proxy-figure-parts.jsonl, and every box person of the
/// dumps.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	match inputs.module_cases("proxy-figure-parts") {
		Err(e) => out.push(CaseResult::differs("proxy-figure-parts module cases", e)),
		Ok(cases) => {
			for (i, c) in cases.iter().enumerate() {
				let label = format!("proxy-figure-parts[{i}] {}", c.fn_name);
				let Some(js) = &c.out else {
					out.push(CaseResult::differs(label, "the JS threw"));
					continue;
				};
				let arg = c.args.as_arr().and_then(|a| a.first());
				let r = match c.fn_name.as_str() {
					"proxyYaw" => {
						let rot = arg.and_then(Value::as_f64).unwrap_or(f64::NAN);
						same_value(js, &Value::num(proxy_yaw(rot)), "out")
					}
					"buildProxyFigure" => {
						// the case's material: new MeshStandardMaterial({ color: 0x888888 })
						let (g, root, body) = build_proxy_figure(Mat::standard(crate::looks::color_hex(0x888888), 1.0, 0.0));
						let mut why = js.get("root").and_then(|r| same_graph(&g, root, r));
						if why.is_none() && js.get("pose").and_then(|p| p.get("fn")).and_then(Value::as_bool) != Some(true) {
							why = Some("pose is not a function".into());
						}
						if why.is_none() {
							let mut parts = Graph::default();
							let n = parts.node(Kind::Mesh, None);
							parts.nodes[n] = g.nodes[body].clone();
							parts.nodes[n].parent = None;
							parts.nodes[n].children = vec![];
							parts.geometries = g.geometries.clone();
							parts.materials = g.materials.clone();
							// parts.body serialized on its own: its matrixWorld under the root (the root is at the origin)
							why = js.path(&["parts", "body"]).and_then(|b| same_graph(&parts, n, b));
						}
						why
					}
					other => Some(format!("no port of {other}")),
				};
				out.push(match r {
					None => CaseResult::same(label),
					Some(d) => CaseResult::differs(label, d),
				});
			}
		}
	}
	out.extend(crate::rig::each_capture(inputs, &|cap| {
		let Some(dump) = &cap.dump else { return vec![] };
		let Ok(doc) = cap.document(inputs.corpus()) else { return vec![] };
		let Some(scene) = crate::trace::active_scene(&doc) else { return vec![] };
		let cast = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
		let mut res = vec![];
		for (index, c) in cast.iter().enumerate() {
			if c.get("model").and_then(Value::as_str) != Some("proxy-figure") || c.get("hidden").and_then(Value::as_bool) == Some(true) {
				continue;
			}
			let id = c.get("id").and_then(Value::as_str).unwrap_or("");
			let label = format!("{}/{} {id}", cap.doc, cap.name);
			// the group ProxyFigure mounts: tagged with the character; under it the figure's root, under that the body
			let group = dump.nodes.iter().find(|n| n.rec.raw.path(&["userData", "characterPick"]).and_then(Value::as_str) == Some(id));
			let Some(group) = group else {
				res.push(CaseResult::differs(label, "no box person in the dump"));
				continue;
			};
			let root = dump.nodes.iter().find(|n| n.parent == Some(group.id));
			let body = root.and_then(|r| dump.nodes.iter().find(|n| n.parent == Some(r.id)));
			let (Some(root), Some(body)) = (root, body) else {
				res.push(CaseResult::differs(label, "no body under the box person"));
				continue;
			};
			let tint_s = c.get("tint").and_then(Value::as_str).unwrap_or_else(|| default_character_tint("proxy-figure", index));
			let Some(tint) = color_style(tint_s) else {
				res.push(CaseResult::differs(label, "a tint style the port does not read"));
				continue;
			};
			let (mut g, groot, gbody) = build_proxy_figure(proxy_material(tint));
			// the posture at this frame is the placement's (root-path.js placementAt, the view group's): the saved one,
			// or a pin's along the figure's path. The drawing is checked for the saved posture, and where the frame
			// draws another, for that one of the three (the case is labelled so)
			let saved = c.get("posture").and_then(Value::as_str).unwrap_or("stand");
			let local = m_mul(&m_invert(&root.matrix_world), &body.matrix_world);
			let mut drawn = saved;
			for p in [saved, "stand", "sit", "lie"] {
				pose(&mut g, gbody, p);
				if crate::measure::first_num_diff(&local, &g.world(groot, None)[gbody]).is_none() {
					drawn = p;
					break;
				}
			}
			pose(&mut g, gbody, drawn);
			let label = if drawn != saved { format!("{label} (posture {drawn} from the path, saved {saved})") } else { label };
			let mine = g.world(groot, None)[gbody];
			let mut why = crate::measure::first_num_diff(&local, &mine).map(|d| format!("body under its root ({drawn}) {d}"));
			// the figure's root sits on the group with no move of its own
			if why.is_none() {
				let (p, _, s) = decompose(&m_mul(&m_invert(&group.matrix_world), &root.matrix_world));
				if !(p.iter().all(|x| x.abs() < 1e-9) && s.iter().all(|x| same_num(*x, 1.0))) {
					why = Some("the figure's root is moved".into());
				}
			}
			if why.is_none() && (body.cast_shadow, body.receive_shadow, body.frustum_culled) != (true, true, false) {
				why = Some("castShadow / receiveShadow / frustumCulled".into());
			}
			if why.is_none() {
				why = body.geometry.as_ref().and_then(|u| cap.geometry(u)).map(|geo| {
					let p = geo.attribute("position").and_then(|a| a.data.values(&cap.run).ok()).unwrap_or_default();
					let ours: Vec<f64> = g.geometries[0].position.iter().map(|&x| x as f64).collect();
					crate::measure::first_num_diff(&p, &ours).map(|d| format!("geometry {d}"))
				}).unwrap_or(Some("no geometry".into()));
			}
			if why.is_none() {
				let mat = body.materials.first().and_then(|u| cap.material(u));
				why = match mat {
					None => Some("no material".into()),
					Some(mr) => {
						let mm = &g.materials[0];
						let col = mr.color("color").unwrap_or([f64::NAN; 3]);
						if mr.kind != "MeshStandardMaterial" {
							Some(format!("material {}", mr.kind))
						} else if !(0..3).all(|k| same_num(col[k], mm.color[k])) {
							Some(format!("colour {col:?} vs {:?}", mm.color))
						} else if !(same_num(mr.num("roughness").unwrap_or(f64::NAN), mm.roughness) && same_num(mr.num("metalness").unwrap_or(f64::NAN), mm.metalness) && same_num(mr.num("envMapIntensity").unwrap_or(f64::NAN), mm.env_map_intensity)) {
							Some("roughness / metalness / envMapIntensity".into())
						} else {
							None
						}
					}
				};
			}
			res.push(match why {
				None => CaseResult::same(label),
				Some(w) => CaseResult::differs(label, w),
			});
		}
		res
	}));
	out
}
