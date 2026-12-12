//! verify_result's lighting facts on the kernel (lane facts), ported from the JS that made them on the page:
//! src/stage-light-facts.js `stageLightFacts` (what each drawn light does to each shown subject, and the subject's own
//! pixels) over the scene r_light.rs holds for the still, and src/studio-lighting-check.js `frameLighting` (the
//! exposure of the frame and of the subjects' pixel boxes) over the still's pixels. The JS read a three.js scene that
//! r-light.js built from this crate's nodes; here the same nodes are read directly: the lights of `nodes.lights`, the
//! mesh groups of `nodes.meshes` (a ray through `LightScene::ray`) and the still's camera `nodes.camera`.
//! Pixels are RGBA rows bottom first, as the GPU reads them back.

use crate::r_light::LightScene;
use cc_doc::json::Value;
use cc_doc::math;
use cc_measure::page_facts::{body_points, video_luma, Aabb, Lens};
use cc_view::camera::three_math::acos;
use cc_view::handles::object_patch::to_fixed;
use cc_view::scene::three_object::{self as t, V3};

/// Light rows per subject in an answer; the rest are counted in `moreLights`.
const MAX_LIGHT_ROWS: usize = 8;
const FRONT_DEG: f64 = 60.0;
const BACK_DEG: f64 = 120.0;
const MASK_RADIUS_M: f64 = 0.015;
const MIN_BONE_M: f64 = 0.05;
const MASK_TRIM: f64 = 0.25;
const MIN_MASK_PIXELS: usize = 40;
const CLIP: u8 = 254;
const CRUSH: u8 = 3;
const AROUND_SHARE: f64 = 0.25;

/// The sine of 15 degrees: above or below past it, screen left or right past it.
fn level() -> f64 {
	math::sin((15.0 * math::PI) / 180.0)
}
fn round(v: f64, digits: usize) -> f64 {
	to_fixed(v, digits)
}
fn num(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn vec3(v: Option<&Value>) -> V3 {
	match v {
		Some(Value::Arr(a)) => [num(a.first()), num(a.get(1)), num(a.get(2))],
		Some(o @ Value::Obj(_)) => [num(o.get("x")), num(o.get("y")), num(o.get("z"))],
		_ => [f64::NAN; 3],
	}
}
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
/// `ownerOf(node)`: the record or character a node's marks name, or None.
fn owner_of(owner: Option<&Value>) -> Option<String> {
	let o = owner?;
	for key in ["sceneObjectId", "characterPick"] {
		if let Some(v) = o.get(key).filter(|v| truthy(Some(v))) {
			return Some(v.as_str().map(str::to_string).unwrap_or_else(|| v.to_json()));
		}
	}
	None
}

/// The Rec. 709 luma of the pixel at byte `i`.
fn luma_of(data: &[u8], i: usize) -> f64 {
	0.2126 * data[i] as f64 + 0.7152 * data[i + 1] as f64 + 0.0722 * data[i + 2] as f64
}

/// One drawn light as stage-light-facts.js `drawnLights` makes its entry.
struct Entry<'a> {
	id: String,
	node: &'a Value,
	kind: &'static str,
	position: V3,
	end: f64,
}
impl Entry<'_> {
	fn is(&self, kind: &str) -> bool {
		self.node.get("type").and_then(Value::as_str) == Some(kind)
	}
	fn intensity(&self) -> f64 {
		num(self.node.get("intensity"))
	}
	fn casts(&self) -> bool {
		self.node.get("castShadow").and_then(Value::as_bool) == Some(true)
	}
	/// The aim as a unit vector from the light (spot, directional), None for a point light.
	fn aim(&self) -> Option<V3> {
		if self.is("PointLight") {
			return None;
		}
		let target = match self.node.get("target") {
			Some(Value::Arr(_)) => vec3(self.node.get("target")),
			_ => [0.0; 3],
		};
		Some(t::normalize(t::sub(target, self.position)))
	}
	/// Is p inside the light's shadow map, the only place it can draw a shadow?
	fn in_shadow_map(&self, p: V3) -> bool {
		let shadow = self.node.get("shadow").filter(|s| matches!(s, Value::Obj(_)));
		let (near, far) = shadow.map_or((0.5, 500.0), |s| (num(s.get("near")), num(s.get("far"))));
		if self.is("PointLight") {
			let d = t::length(t::sub(p, self.position));
			return d > near && d < far;
		}
		let mut m: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
		if let Some(a) = shadow.and_then(|s| s.get("matrix")).and_then(Value::as_arr).filter(|a| a.len() == 16) {
			for (i, x) in a.iter().enumerate() {
				m[i] = x.as_f64().unwrap_or(0.0);
			}
		}
		let q = t::apply_m4(p, &m);
		q[0] >= 0.0 && q[0] <= 1.0 && q[1] >= 0.0 && q[1] <= 1.0 && q[2] >= 0.0 && q[2] <= 1.0
	}
}

/// `drawnLights`: the stage's key light (the nearest to `key_light` of its own shadow-casting directional lights), then
/// every record's light, in draw order.
fn drawn_lights<'a>(lights: &'a [Value], key_light: Option<V3>) -> Vec<Entry<'a>> {
	let (mut records, mut stage) = (Vec::new(), Vec::new());
	for node in lights {
		let kind = match node.get("type").and_then(Value::as_str) {
			Some("SpotLight") => "spot",
			Some("PointLight") => "point",
			Some("DirectionalLight") => "directional",
			_ => continue,
		};
		let owner = node.get("owner");
		let id = owner.and_then(|o| o.get("sceneObjectId")).filter(|v| truthy(Some(v))).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_json()));
		let directional = kind == "directional";
		let entry = Entry { id: id.clone().unwrap_or_else(|| "key".into()), node, kind, position: vec3(node.get("position")), end: if directional { 0.0 } else { num(node.get("distance")) } };
		if id.is_some() {
			records.push(entry);
		} else if directional && entry.casts() && !truthy(owner.and_then(|o| o.get("sceneLight"))) {
			stage.push(entry);
		}
	}
	if let Some(at) = key_light {
		stage.sort_by(|a, b| {
			let (da, db) = (t::length(t::sub(a.position, at)), t::length(t::sub(b.position, at)));
			da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
		});
	}
	let mut out = Vec::new();
	if !stage.is_empty() {
		out.push(stage.swap_remove(0));
	}
	out.extend(records);
	out
}

/// A mesh group of the still: its owner and shadow switches.
struct Mesh {
	group: usize,
	owner: Option<String>,
	cast: bool,
	receive: bool,
	beauty_only: bool,
}

/// `firstHit`: the owner of the nearest group of `meshes` the segment from origin along unit dir crosses within far
/// ("set" for one no record or character owns), or None.
fn first_hit(scene: &LightScene, meshes: &[&Mesh], origin: V3, dir: V3, far: f64) -> Option<String> {
	if !(far > 0.0) {
		return None;
	}
	let mut best: Option<(f64, &Mesh)> = None;
	for m in meshes {
		if let Some(d) = scene.ray(m.group, origin, dir) {
			if d >= 0.0 && d <= far && best.is_none_or(|(b, _)| d < b) {
				best = Some((d, m));
			}
		}
	}
	best.map(|(_, m)| m.owner.clone().unwrap_or_else(|| "set".into()))
}

/// `sideOf`: side words from the subject's centre toward the light, seen from the camera.
fn side_of(to_light: V3, to_camera: V3, right: V3) -> String {
	let angle = (acos(t::dot(to_light, to_camera).clamp(-1.0, 1.0)) * 180.0) / math::PI;
	let (across, up) = (t::dot(to_light, right), to_light[1]);
	let words = [
		Some(if angle < FRONT_DEG {
			"front"
		} else if angle > BACK_DEG {
			"back"
		} else {
			"side"
		}),
		if across > level() {
			Some("right")
		} else if across < -level() {
			Some("left")
		} else {
			None
		},
		if up > level() {
			Some("above")
		} else if up < -level() {
			Some("below")
		} else {
			None
		},
	];
	words.iter().flatten().copied().collect::<Vec<_>>().join("-")
}

/// `lightOnSubject`: one light against one subject's points.
fn light_on_subject(scene: &LightScene, entry: &Entry, pts: &[V3], centre: V3, to_camera: V3, right: V3, casters: &[&Mesh], receives: bool) -> (f64, Value) {
	let aim = entry.aim();
	let directional = entry.is("DirectionalLight");
	let (mut range, mut cone, mut shadow) = (0usize, 0usize, 0usize);
	let mut by: Vec<(String, usize)> = Vec::new();
	let mut lit = 0usize;
	let intensity = entry.intensity();
	let lit_points: &[V3] = if intensity > 0.0 { pts } else { &[] };
	for p in lit_points {
		let to_light = if directional { t::scale(aim.unwrap_or([0.0; 3]), -1.0) } else { t::sub(entry.position, *p) };
		let d = t::length(to_light);
		if entry.end > 0.0 && d >= entry.end {
			range += 1;
			continue;
		}
		if entry.is("SpotLight") && t::dot(t::normalize(t::scale(t::sub(entry.position, *p), -1.0)), aim.unwrap_or([0.0; 3])) <= math::cos(num(entry.node.get("angle"))) {
			cone += 1;
			continue;
		}
		if entry.casts() && receives && entry.in_shadow_map(*p) {
			let far = if directional { t::dot(t::sub(entry.position, *p), to_light) } else { d };
			if let Some(hit) = first_hit(scene, casters, *p, t::normalize(to_light), far) {
				shadow += 1;
				match by.iter_mut().find(|(id, _)| *id == hit) {
					Some(slot) => slot.1 += 1,
					None => by.push((hit, 1)),
				}
				continue;
			}
		}
		lit += 1;
	}
	let to_light = if directional { t::scale(aim.unwrap_or([0.0; 3]), -1.0) } else { t::normalize(t::sub(entry.position, centre)) };
	let reach = round(lit as f64 / pts.len() as f64, 2);
	let mut fields = vec![("id", Value::str(entry.id.clone())), ("type", Value::str(entry.kind)), ("reach", Value::Num(reach)), ("side", Value::Str(side_of(to_light, to_camera, right)))];
	if !directional {
		fields.push(("distanceM", Value::Num(round(t::length(t::sub(entry.position, centre)), 2))));
	}
	if entry.end > 0.0 {
		fields.push(("endsAtM", Value::Num(round(entry.end, 2))));
	}
	if shadow > 0 {
		by.sort_by(|a, b| b.1.cmp(&a.1));
		let share = round(shadow as f64 / (pts.len() - range - cone) as f64, 2);
		fields.push(("shadow", Value::obj(vec![("share", Value::Num(share)), ("by", Value::Arr(by.into_iter().map(|(id, _)| Value::Str(id)).collect()))])));
	}
	if lit == 0 {
		let why = if !(intensity > 0.0) {
			"off"
		} else {
			let counts = [("range", range), ("cone", cone), ("shadow", shadow)];
			counts.iter().skip(1).fold(counts[0], |a, b| if b.1 > a.1 { *b } else { a }).0
		};
		fields.push(("why", Value::str(why)));
	}
	(reach, Value::obj(fields))
}

/// `bodyMask`: pixels of the subject in the frame (rows bottom-up), a thin line along each posed bone whose two ends the
/// camera sees past `seen`.
fn body_mask(scene: &LightScene, bones: &[(usize, usize)], pts: &[V3], lens: &Lens, width: usize, height: usize, seen: &[&Mesh]) -> Vec<u8> {
	let mut mask = vec![0u8; width * height];
	let focal_px = height as f64 / 2.0 / math::tan((lens.fov * math::PI) / 360.0);
	let forward = lens.direction();
	struct At {
		x: f64,
		y: f64,
		r: f64,
		world: V3,
	}
	let projected: Vec<Option<At>> = pts
		.iter()
		.map(|world| {
			let depth = t::dot(t::sub(*world, lens.position), forward);
			if depth <= lens.near {
				return None;
			}
			let to_point = t::sub(*world, lens.position);
			let length = t::length(to_point);
			if first_hit(scene, seen, lens.position, t::scale(to_point, 1.0 / length), length).is_some() {
				return None;
			}
			let ndc = lens.project(*world);
			Some(At { x: ((ndc[0] + 1.0) / 2.0) * width as f64, y: ((ndc[1] + 1.0) / 2.0) * height as f64, r: (MASK_RADIUS_M * focal_px / depth).max(1.0), world: *world })
		})
		.collect();
	for &(i, j) in bones {
		let (Some(Some(a)), Some(Some(b))) = (projected.get(i), projected.get(j)) else { continue };
		if t::length(t::sub(a.world, b.world)) < MIN_BONE_M {
			continue;
		}
		let r = a.r.min(b.r);
		let (dx, dy) = (b.x - a.x, b.y - a.y);
		let span = dx * dx + dy * dy;
		let y_lo = math::floor(a.y.min(b.y) - r).max(0.0);
		let y_hi = math::ceil(a.y.max(b.y) + r).min(height as f64 - 1.0);
		let x_lo = math::floor(a.x.min(b.x) - r).max(0.0);
		let x_hi = math::ceil(a.x.max(b.x) + r).min(width as f64 - 1.0);
		let mut y = y_lo;
		while y <= y_hi {
			let mut x = x_lo;
			while x <= x_hi {
				let tt = if span > 0.0 { ((x + 0.5 - a.x) * dx + (y + 0.5 - a.y) * dy) / span } else { -1.0 };
				if tt >= MASK_TRIM && tt <= 1.0 - MASK_TRIM && math::hypot(x + 0.5 - a.x - tt * dx, y + 0.5 - a.y - tt * dy) <= r {
					mask[y as usize * width + x as usize] = 1;
				}
				x += 1.0;
			}
			y += 1.0;
		}
	}
	mask
}

/// `maskLumas`: the sorted lumas of the mask's pixels, or None under MIN_MASK_PIXELS.
fn mask_lumas(data: &[u8], mask: &[u8]) -> Option<Vec<f64>> {
	let mut lumas: Vec<f64> = mask.iter().enumerate().filter(|(_, m)| **m != 0).map(|(i, _)| luma_of(data, i * 4)).collect();
	if lumas.len() < MIN_MASK_PIXELS {
		return None;
	}
	lumas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
	Some(lumas)
}
/// `litToShade`: the brightest quarter's mean over the darkest quarter's (each at least 1).
fn lit_to_shade(lumas: &[f64]) -> f64 {
	let quarter = lumas.len() / 4;
	let mean = |list: &[f64]| list.iter().fold(0.0, |s, v| s + v) / list.len() as f64;
	let top = if quarter == 0 { lumas } else { &lumas[lumas.len() - quarter..] };
	round(mean(top).max(1.0) / mean(&lumas[..quarter]).max(1.0), 1)
}

fn bones_of(v: Option<&Value>) -> Vec<(usize, usize)> {
	v.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.filter_map(|pair| {
			let a = pair.as_arr()?;
			let (i, j) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
			(i >= 0.0 && j >= 0.0).then_some((i as usize, j as usize))
		})
		.collect()
}
fn pts_of(v: Option<&Value>) -> Vec<V3> {
	v.and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| vec3(Some(p))).collect()
}

/// `stageLightFacts` over the held scene: `request` `{ subjects: [{ id, bounds, posed, points, bones }], keyLight,
/// lightIds }` (`posed`: the points the body is measured at, `points` and `bones` the posed skeleton the mask draws;
/// `lightIds`: the ids of the light records on stage, in order). The image is the still, `width` x `height`.
pub fn scene_facts(scene: &LightScene, data: &[u8], width: usize, height: usize, request: &Value) -> Value {
	let lights_json = scene.nodes.get("lights").and_then(Value::as_arr).unwrap_or(&[]);
	let key_light = request.get("keyLight").filter(|k| matches!(k, Value::Obj(_))).map(|k| vec3(Some(k)));
	let lights = drawn_lights(lights_json, key_light);
	let drawn: Vec<&str> = lights.iter().map(|e| e.id.as_str()).collect();
	let not_drawn: Vec<Value> = request.get("lightIds").and_then(Value::as_arr).unwrap_or(&[]).iter().filter(|id| !drawn.contains(&id.as_str().unwrap_or(""))).cloned().collect();
	let aim_not_found: Vec<Value> = lights.iter().filter(|e| e.node.get("aimFound") == Some(&Value::Bool(false))).map(|e| Value::str(e.id.clone())).collect();

	let meshes: Vec<Mesh> = scene
		.nodes
		.get("meshes")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.enumerate()
		.map(|(group, m)| Mesh {
			group,
			owner: owner_of(m.get("owner")),
			cast: m.get("castShadow") == Some(&Value::Bool(true)),
			receive: m.get("receiveShadow") == Some(&Value::Bool(true)),
			beauty_only: truthy(m.get("owner").and_then(|o| o.get("beautyOnly"))),
		})
		.collect();
	let casters: Vec<&Mesh> = meshes.iter().filter(|m| !m.beauty_only && m.cast).collect();
	let seen: Vec<&Mesh> = meshes.iter().filter(|m| !m.beauty_only).collect();
	let cam = scene.nodes.get("camera");
	let lens = Lens::new(
		num(cam.and_then(|c| c.get("fov"))),
		width as f64 / height as f64,
		num(cam.and_then(|c| c.get("near"))),
		num(cam.and_then(|c| c.get("far"))),
		vec3(cam.and_then(|c| c.get("position"))),
		{
			let q = cam.and_then(|c| c.get("quaternion")).and_then(Value::as_arr).unwrap_or(&[]);
			[num(q.first()), num(q.get(1)), num(q.get(2)), num(q.get(3))]
		},
	);
	let right = t::normalize([lens.world[0], lens.world[1], lens.world[2]]);
	let mut facts: Vec<(String, Value)> = Vec::new();
	for s in request.get("subjects").and_then(Value::as_arr).unwrap_or(&[]) {
		let Some(b) = s.get("bounds").filter(|b| matches!(b, Value::Obj(_))) else { continue };
		let id = s.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		let bounds = Aabb { min: vec3(b.get("min")), max: vec3(b.get("max")) };
		let pts = body_points(&pts_of(s.get("posed")), &bounds);
		let centre: V3 = std::array::from_fn(|k| (bounds.min[k] + bounds.max[k]) / 2.0);
		let receives = meshes.iter().any(|m| m.receive && m.owner.as_deref() == Some(id.as_str()));
		let to_camera = t::normalize(t::sub(lens.position, centre));
		let others: Vec<&Mesh> = casters.iter().copied().filter(|m| m.owner.as_deref() != Some(id.as_str())).collect();
		let mut rows: Vec<(f64, Value)> = lights.iter().map(|e| light_on_subject(scene, e, &pts, centre, to_camera, right, &others, receives)).collect();
		rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
		let bones = bones_of(s.get("bones"));
		let lumas = if bones.is_empty() {
			None
		} else {
			let unseen: Vec<&Mesh> = seen.iter().copied().filter(|m| m.owner.as_deref() != Some(id.as_str())).collect();
			mask_lumas(data, &body_mask(scene, &bones, &pts_of(s.get("points")), &lens, width, height, &unseen))
		};
		let mut fields = vec![("litToShade", lumas.as_deref().map_or(Value::Null, |l| Value::Num(lit_to_shade(l))))];
		if let Some(l) = &lumas {
			fields.push(("luma", Value::Num(video_luma(l[l.len() / 2]))));
		}
		let total = rows.len();
		fields.push(("lights", Value::Arr(rows.into_iter().take(MAX_LIGHT_ROWS).map(|(_, v)| v).collect())));
		if total > MAX_LIGHT_ROWS {
			fields.push(("moreLights", Value::Num((total - MAX_LIGHT_ROWS) as f64)));
		}
		let row = Value::obj(fields);
		match facts.iter_mut().find(|(k, _)| *k == id) {
			Some(slot) => slot.1 = row,
			None => facts.push((id, row)),
		}
	}
	let mut out = vec![("subjects", Value::Obj(facts))];
	if !not_drawn.is_empty() {
		out.push(("notDrawn", Value::Arr(not_drawn)));
	}
	if !aim_not_found.is_empty() {
		out.push(("aimNotFound", Value::Arr(aim_not_found)));
	}
	Value::obj(out)
}

/// The percentile of a 256-bin luma histogram, as 0..1.
fn percentile(histogram: &[u32; 256], count: usize, fraction: f64) -> f64 {
	let mut seen = 0u64;
	for (bin, h) in histogram.iter().enumerate() {
		seen += *h as u64;
		if seen as f64 >= fraction * count as f64 {
			return bin as f64 / 255.0;
		}
	}
	1.0
}
fn bin(luma: f64) -> usize {
	math::round(luma).min(255.0) as usize
}

/// `frameLighting`: exposure statistics of one RGBA frame and of the pixel boxes `boxes` (`[{ id, x0, y0, x1, y1 }]`,
/// y up; `{ id }` alone for a subject out of frame).
pub fn frame_lighting(data: &[u8], width: usize, height: usize, boxes: &Value) -> Value {
	let pixels = width * height;
	let (mut sum, mut clipped, mut crushed) = (0.0f64, 0usize, 0usize);
	for i in (0..pixels * 4).step_by(4) {
		sum += luma_of(data, i);
		let high = data[i].max(data[i + 1]).max(data[i + 2]);
		if high >= CLIP {
			clipped += 1;
		} else if high <= CRUSH {
			crushed += 1;
		}
	}
	let subjects = boxes
		.as_arr()
		.unwrap_or(&[])
		.iter()
		.map(|b| {
			let id = b.get("id").cloned().unwrap_or(Value::Null);
			let (x0, y0, x1, y1) = (num(b.get("x0")), num(b.get("y0")), num(b.get("x1")), num(b.get("y1")));
			if b.get("x0").is_none() || x1 < x0 || y1 < y0 || x0.is_nan() {
				return Value::obj(vec![("id", id), ("meanLuma", Value::Null), ("contrast", Value::Null)]);
			}
			let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
			let mut histogram = [0u32; 256];
			let (mut total, mut count) = (0.0f64, 0usize);
			for y in y0..=y1 {
				for x in x0..=x1 {
					let luma = luma_of(data, (y * width + x) * 4);
					histogram[bin(luma)] += 1;
					total += luma;
					count += 1;
				}
			}
			let mut fields = vec![("id", id), ("meanLuma", Value::Num(round(total / count as f64 / 255.0, 3))), ("contrast", Value::Num(round(percentile(&histogram, count, 0.95) - percentile(&histogram, count, 0.05), 3)))];
			// what is behind it: the median luma of a band around its box, inside the frame
			let pad = math::round(AROUND_SHARE * ((x1 - x0 + 1).max(y1 - y0 + 1)) as f64).max(1.0) as usize;
			let mut around = [0u32; 256];
			let mut n = 0usize;
			for y in y0.saturating_sub(pad)..=(y1 + pad).min(height - 1) {
				for x in x0.saturating_sub(pad)..=(x1 + pad).min(width - 1) {
					if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
						continue;
					}
					around[bin(luma_of(data, (y * width + x) * 4))] += 1;
					n += 1;
				}
			}
			if n > 0 {
				fields.push(("around", Value::Num(video_luma(percentile(&around, n, 0.5) * 255.0))));
			}
			Value::obj(fields)
		})
		.collect();
	Value::obj(vec![
		("meanLuma", Value::Num(round(sum / pixels as f64 / 255.0, 3))),
		("frameLuma", Value::Num(video_luma(sum / pixels as f64))),
		("clippedPct", Value::Num(round((100.0 * clipped as f64) / pixels as f64, 1))),
		("crushedPct", Value::Num(round((100.0 * crushed as f64) / pixels as f64, 1))),
		("subjects", Value::Arr(subjects)),
	])
}

/// The page's entry for `frameLighting` (wasm-bindgen): the frame's bytes and the boxes as JSON text; answers JSON.
#[cfg(target_arch = "wasm32")]
pub mod page {
	use wasm_bindgen::prelude::*;

	#[wasm_bindgen]
	pub fn light_frame(rgba: &[u8], width: u32, height: u32, boxes: String) -> Result<String, JsValue> {
		let boxes = cc_doc::json::parse(&boxes).map_err(|e| JsValue::from_str(&format!("the boxes are not JSON: {e:?}")))?;
		if rgba.len() < width as usize * height as usize * 4 {
			return Err(JsValue::from_str("the frame is shorter than its size"));
		}
		Ok(super::frame_lighting(rgba, width as usize, height as usize, &boxes).to_json())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// frameLighting: a mid-grey frame reads its luma; a black box inside it reads as crushed with no contrast.
	#[test]
	fn a_grey_frame_and_a_black_box() {
		let (w, h) = (8usize, 8usize);
		let mut data = vec![128u8; w * h * 4];
		for y in 2..4 {
			for x in 2..4 {
				let i = (y * w + x) * 4;
				data[i..i + 3].copy_from_slice(&[0, 0, 0]);
			}
		}
		let boxes = cc_doc::json::parse(r#"[{"id":"a","x0":2,"y0":2,"x1":3,"y1":3},{"id":"b"}]"#).unwrap();
		let out = frame_lighting(&data, w, h, &boxes);
		assert_eq!(out.get("crushedPct").and_then(Value::as_f64), Some(6.3));
		let a = &out.get("subjects").and_then(Value::as_arr).unwrap()[0];
		assert_eq!(a.get("meanLuma").and_then(Value::as_f64), Some(0.0));
		assert_eq!(a.get("contrast").and_then(Value::as_f64), Some(0.0));
		assert_eq!(a.get("around").and_then(Value::as_f64), Some(video_luma(128.0)));
		assert!(out.get("subjects").and_then(Value::as_arr).unwrap()[1].get("meanLuma").unwrap().is_null());
	}

	/// sideOf: a light at the camera is in front; one to the camera's right and above reads front-right-above.
	#[test]
	fn side_words() {
		assert_eq!(side_of([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), "front");
		assert_eq!(side_of(t::normalize([1.0, 1.0, 1.0]), [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), "front-right-above");
		assert_eq!(side_of([0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]), "back");
	}

	/// litToShade: the brightest quarter over the darkest.
	#[test]
	fn lit_to_shade_ratio() {
		let lumas: Vec<f64> = (0..40).map(|i| if i < 10 { 10.0 } else if i >= 30 { 50.0 } else { 30.0 }).collect();
		assert_eq!(lit_to_shade(&lumas), 5.0);
	}
}
