//! cc-view's draw (the document at a frame as the viewport draws it) as the draw list cc-gpu draws.
//!
//! cc-view (lane screen-scene) hands every material as `Material::Program { program: "<js file>#<export>" }` with the
//! JS parameters, and every sculpt part over an empty stand-in geometry (the shape group's mesh). This file binds the
//! two groups that landed since: each material becomes the cc-gpu kind of its three.js class with the same numbers
//! (as `cc_gpu::from_trace` does for a recorded three.js material), a sculpt part's look comes from
//! `cc_gpu::material_look` (`lookMaterial`), and a sculpt part's mesh from `cc_shape` (`buildSculptGroup`), matched by
//! the placed part id the item is named by. Nothing is drawn that cc-view did not hand over.
//!
//! The stage set (lane bind-stage): the deck (room.jsx makeDeckMaterial) and the grid view's plane (grid-floor.jsx)
//! become the programs cc-gpu draws them with (`cc_gpu::stage_set::{deck_material, grid_material}`, program slots 0
//! and 1); a sculpt part whose preset has a pattern takes the pattern program (`stage_set::pattern_material`, slot 2)
//! with its tile (material-textures.js) added to the list once per pattern; a scatter part's instances each become an
//! item with the instance's colour (three's `instanceColor`, which multiplies the material's colour, white for a
//! tinted part: sculpt-colours.js applySculptColours), and a gradient part draws its vertex colours; under auto colour
//! (autoFlat) a part takes neither, as buildSculptGroup with materialFor skips applySculptColours.
use cc_doc::json::Value;
use cc_gpu::frame::*;
use cc_view::scene::SceneDraw;
use std::collections::HashMap;

/// What the binding did, for the page's QA hook and the measure (counts by kind).
#[derive(Debug, Clone, Default)]
pub struct Report {
	pub items: usize,
	/// sculpt part items given their cc-shape mesh, and those left empty (with why)
	pub sculpt_meshes: usize,
	pub sculpt_missing: Vec<(String, u32)>,
	/// instanced sculpt parts (scatter) expanded into one item per instance
	pub instances: usize,
	/// materials made for a scatter instance's own colour
	pub instance_colours: usize,
	/// stage lights given the shadow the picture group's stage rig casts
	pub shadows: usize,
	/// materials by the cc-gpu kind they became; programs cc-gpu has no shader for keep their name
	pub kinds: Vec<(String, u32)>,
}

fn count(list: &mut Vec<(String, u32)>, key: impl Into<String>) {
	let key = key.into();
	match list.iter_mut().find(|(k, _)| *k == key) {
		Some(e) => e.1 += 1,
		None => list.push((key, 1)),
	}
}

impl Report {
	pub fn to_value(&self) -> Value {
		let pairs = |l: &Vec<(String, u32)>| Value::Obj(l.iter().map(|(k, n)| (k.clone(), Value::Num(*n as f64))).collect());
		Value::obj(vec![
			("items", Value::Num(self.items as f64)),
			("sculptMeshes", Value::Num(self.sculpt_meshes as f64)),
			("sculptMissing", pairs(&self.sculpt_missing)),
			("instances", Value::Num(self.instances as f64)),
			("instanceColours", Value::Num(self.instance_colours as f64)),
			("shadows", Value::Num(self.shadows as f64)),
			("kinds", pairs(&self.kinds)),
		])
	}
}

fn uniform<'a>(uniforms: &'a [(String, Param)], key: &str) -> Option<&'a Param> {
	uniforms.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}
fn ufloat(uniforms: &[(String, Param)], key: &str, d: f32) -> f32 {
	match uniform(uniforms, key) {
		Some(Param::Float(x)) => *x,
		_ => d,
	}
}
fn ubool(uniforms: &[(String, Param)], key: &str, d: bool) -> bool {
	match uniform(uniforms, key) {
		Some(Param::Bool(b)) => *b,
		_ => d,
	}
}
fn ucolor(uniforms: &[(String, Param)], key: &str, d: Rgb) -> Rgb {
	match uniform(uniforms, key) {
		Some(Param::Vec3(c)) => *c,
		Some(Param::Floats(f)) if f.len() == 3 => [f[0], f[1], f[2]],
		_ => d,
	}
}

/// The material base three.js gives a material of these parameters (polygon offset and alpha test read from the
/// parameters cc-view kept; the rest cc-view filled from the same parameters).
fn base_of(base: &MaterialBase, uniforms: &[(String, Param)]) -> MaterialBase {
	let mut b = base.clone();
	if ubool(uniforms, "polygonOffset", false) {
		b.polygon_offset = Some((ufloat(uniforms, "polygonOffsetFactor", 0.0), ufloat(uniforms, "polygonOffsetUnits", 0.0)));
	}
	b.alpha_test = ufloat(uniforms, "alphaTest", 0.0);
	if let Some(Param::Bool(f)) = uniform(uniforms, "fog") {
		b.fog = *f;
	}
	b
}

/// The sculpt part an item draws: its object (by the `sceneObjectId` owner mark) and the placed part (by the item's
/// name, the placed id `buildSculptGroup` names its meshes by).
struct Sculpts<'a> {
	scene: &'a Value,
	groups: HashMap<String, Built>,
}

type Built = std::rc::Rc<Result<(Vec<Value>, Vec<cc_shape::group::GroupMesh>), String>>;

thread_local! {
	/// Groups already built, by recipe text: a session draws the same objects at every event (the JS shares a
	/// sculpt's geometry the same way, shared-sculpt.js). Emptied when it holds more than 512 recipes.
	static BUILT: std::cell::RefCell<HashMap<String, Built>> = std::cell::RefCell::new(HashMap::new());
}

impl<'a> Sculpts<'a> {
	fn object(&self, id: &str) -> Option<&'a Value> {
		self.scene.get("objects").and_then(Value::as_arr)?.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))
	}
	fn group(&mut self, id: &str) -> &Result<(Vec<Value>, Vec<cc_shape::group::GroupMesh>), String> {
		if !self.groups.contains_key(id) {
			let built: Built = match self.object(id).and_then(|o| o.get("recipe")) {
				None => std::rc::Rc::new(Err("no recipe".to_string())),
				Some(recipe) => {
					let key = recipe.to_json();
					if let Some(b) = BUILT.with(|c| c.borrow().get(&key).cloned()) {
						b
					} else {
					let parts = cc_shape::recipe::expand_sculpt_parts(recipe);
					let steps = cc_shape::run::crate_steps();
					let mut warn = vec![];
					let b: Built = std::rc::Rc::new(match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cc_shape::group::try_build_sculpt_group_with(&parts, &steps, &mut warn))) {
						Ok(Ok(meshes)) => Ok((parts, meshes)),
						Ok(Err(e)) => Err(format!("refused: {e}")),
						Err(_) => Err("panicked".to_string()),
					});
					BUILT.with(|c| {
						let mut c = c.borrow_mut();
						if c.len() > 512 {
							c.clear();
						}
						c.insert(key, b.clone());
					});
					b
					}
				}
			};
			self.groups.insert(id.to_string(), built);
		}
		&*self.groups[id]
	}
}

/// A cc-shape geometry as a cc-gpu mesh (positions, normals, uv, colours, index, groups, draw range).
pub fn mesh_of(g: &cc_shape::buffer::Geometry) -> Mesh {
	let vec3 = |name: &str| -> Vec<Vec3> {
		match g.attribute(name) {
			Some(a) if a.size >= 3 => a.array.chunks_exact(a.size).map(|c| [c[0], c[1], c[2]]).collect(),
			_ => vec![],
		}
	};
	let uvs = match g.attribute("uv") {
		Some(a) if a.size >= 2 => a.array.chunks_exact(a.size).map(|c| [c[0], c[1]]).collect(),
		_ => vec![],
	};
	let mut mesh = Mesh {
		positions: vec3("position"),
		normals: vec3("normal"),
		uvs,
		colors: vec3("color"),
		indices: g.index.clone().unwrap_or_default(),
		topology: Some(Topology::Triangles),
		groups: g.groups.iter().map(|gr| (gr.start as u32, gr.count as u32, gr.material_index as u32)).collect(),
	};
	// drawRange: a range narrower than the geometry draws only that range (one group over it)
	let total = if mesh.indices.is_empty() { mesh.positions.len() } else { mesh.indices.len() };
	let (start, count) = (g.draw_range.0, g.draw_range.1.unwrap_or(usize::MAX));
	if (start > 0 || count < total) && mesh.groups.is_empty() {
		let end = total.min(start.saturating_add(count));
		mesh.groups.push((start as u32, end.saturating_sub(start) as u32, 0));
	}
	mesh
}

fn mul(a: &Mat4, b: &[f32]) -> Mat4 {
	let mut o = [0f32; 16];
	for c in 0..4 {
		for r in 0..4 {
			let mut s = 0f64;
			for k in 0..4 {
				s += a[k * 4 + r] as f64 * b[c * 4 + k] as f64;
			}
			o[c * 4 + r] = s as f32;
		}
	}
	o
}

/// The draw list cc-gpu draws for `draw`, the document's active scene `scene`.
pub fn gpu_list(draw: &SceneDraw, scene: &Value) -> (DrawList, Report) {
	let src = &draw.list;
	let mut report = Report::default();
	let mut list = DrawList { meshes: src.meshes.clone(), textures: src.textures.clone(), materials: Vec::with_capacity(src.materials.len()), items: Vec::with_capacity(src.items.len()), lights: src.lights.clone(), camera: src.camera.clone(), look: src.look.clone(), overlays: src.overlays.clone(), layer: src.layer, ext: src.ext.clone() };
	// the stage rig's shadows: cc-view hands each light with `shadow: None`; the picture group's stage lights
	// (`cc_gpu::lights::stage_lights`, stage-lighting.js and room.jsx StageLights) carry the shadow each casting light
	// has. Taken light by light where the kinds line up, the numbers staying cc-view's.
	let stage = scene.get("stage").unwrap_or(&Value::Null);
	let rig = cc_gpu::lights::stage_lights(stage);
	let kind = |l: &Light| std::mem::discriminant(l);
	for (i, l) in list.lights.iter_mut().enumerate() {
		// the rig comes first and has no owner marks (an object's light has its `sceneObjectId`)
		if !draw.light_owners.get(i).map_or(false, |o| o.is_null() || o.as_obj().map_or(false, |f| f.is_empty())) {
			break;
		}
		let Some(r) = rig.get(i).filter(|r| kind(r) == kind(l)) else { break };
		let shadow = match r {
			Light::Directional { shadow, .. } | Light::Point { shadow, .. } | Light::Spot { shadow, .. } => shadow.clone(),
			_ => None,
		};
		match l {
			Light::Directional { shadow: s, .. } | Light::Point { shadow: s, .. } | Light::Spot { shadow: s, .. } => {
				if shadow.is_some() {
					report.shadows += 1;
				}
				*s = shadow;
			}
			_ => {}
		}
	}
	let mut sculpts = Sculpts { scene, groups: HashMap::new() };
	// a material is converted once per (material, item kind)
	let mut converted: HashMap<(u32, String), MaterialId> = HashMap::new();
	let mut sculpt_mesh_ids: HashMap<(String, String), MeshId> = HashMap::new();
	let mut patterns: Vec<(&'static str, TextureId)> = vec![];
	// a scatter instance's own colour: one material per (material, colour)
	let mut tinted: HashMap<(u32, [u32; 3]), MaterialId> = HashMap::new();
	for (item, info) in src.items.iter().zip(&draw.info) {
		let mut mesh_id = item.mesh;
		let mut instances: Option<(usize, Vec<f32>, Option<Vec<f32>>)> = None;
		let mut vertex_colors = false;
		let object_id = info.owner.get("sceneObjectId").and_then(Value::as_str).map(String::from);
		// cc-view's stand-in for the shape group's mesh (summary null; filled by `fill_shapes` when bound)
		let is_sculpt_part = info.geometry.is_null() && info.owner.get("sceneObjectId").is_some() && matches!(info.kind.as_str(), "Mesh" | "InstancedMesh");
		let mut part: Option<Value> = None;
		if is_sculpt_part {
			if let Some(oid) = &object_id {
				match sculpts.group(oid) {
					Ok((parts, meshes)) => {
						part = parts.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(info.name.as_str())).cloned();
						match meshes.iter().find(|m| m.name == info.name) {
							Some(m) => {
								if src.meshes[item.mesh.0 as usize].positions.is_empty() {
									let key = (oid.clone(), info.name.clone());
									mesh_id = *sculpt_mesh_ids.entry(key).or_insert_with(|| {
										list.meshes.push(mesh_of(&m.geometry));
										MeshId(list.meshes.len() as u32 - 1)
									});
								}
								if let Some(i) = &m.instances {
									instances = Some((i.count, i.matrix.clone(), i.color.clone()));
								}
								vertex_colors = m.vertex_colors;
								report.sculpt_meshes += 1;
							}
							None => count(&mut report.sculpt_missing, "part not built"),
						}
					}
					Err(e) => count(&mut report.sculpt_missing, e.clone()),
				}
			} else {
				count(&mut report.sculpt_missing, "no owner object");
			}
		}
		// a primitive with a surface preset (primitive-look.js usePrimitiveLook): lookMaterial over the record's own
		// fields, as a sculpt part's over the part's
		if part.is_none() && !item.materials.is_empty() && item.materials.iter().all(|m| matches!(&src.materials[m.0 as usize], Material::Program { program, .. } if program == "src/material-look.js#lookMaterial")) {
			if let Some(o) = object_id.as_deref().and_then(|id| sculpts.object(id)) {
				let renderer = o.get("renderer").and_then(Value::as_str).unwrap_or("");
				let field = |k: &str| o.get(k).cloned().unwrap_or(Value::Null);
				let mut fields = vec![("material".to_string(), field("material")), ("finish".to_string(), field("finish")), ("color".to_string(), field("color")), ("side".to_string(), Value::Num(if renderer == "plane" { 2.0 } else { 0.0 }))];
				if let Some(size) = cc_gpu::material_look::primitive_size(renderer) {
					fields.push(("size".to_string(), Value::Arr(size.iter().map(|x| Value::Num(*x)).collect())));
				}
				// the record's own material, not a sculpt's clone (see `material`)
				fields.push(("primitiveLook".to_string(), Value::Bool(true)));
				part = Some(Value::Obj(fields));
			}
		}
		// applySculptColours runs only when buildSculptGroup is given no materialFor (sculpt-geometry.js 155): under
		// auto colour (autoFlat) the part keeps no gradient and no instance tint
		if !item.materials.iter().all(|m| matches!(&src.materials[m.0 as usize], Material::Program { program, .. } if program == "src/material-look.js#lookMaterial")) {
			vertex_colors = false;
			if let Some(i) = instances.as_mut() {
				i.2 = None;
			}
		}
		let mut mats = Vec::with_capacity(item.materials.len());
		for (j, mid) in item.materials.iter().enumerate() {
			let kind = info.material_types.get(j).cloned().unwrap_or_default();
			let key = (mid.0, if part.is_some() { format!("{kind} {}/{}", object_id.clone().unwrap_or_default(), info.name) } else { format!("{kind} {}", info.geometry.get("type").and_then(Value::as_str).unwrap_or("")) });
			if let Some(id) = converted.get(&key) {
				mats.push(*id);
				continue;
			}
			let tint = vertex_colors || instances.as_ref().is_some_and(|i| i.2.is_some());
			let mut m = material(&src.materials[mid.0 as usize], &kind, info, part.as_ref(), tint, vertex_colors, &mut list.textures, &mut patterns, &mut report);
			// pose-fade.js applyPoseFade: a record's own opacity on its meshes (cc-view marks them `objectOpacity`)
			if let Material::Program { uniforms, .. } = &src.materials[mid.0 as usize] {
				if let Some(Param::Float(own)) = uniform(uniforms, "objectOpacity") {
					if let Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Program { base, .. } = &mut m {
						base.transparent = true;
						base.opacity *= *own;
						base.depth_write = false;
					}
				}
			}
			list.materials.push(m);
			let id = MaterialId(list.materials.len() as u32 - 1);
			converted.insert(key, id);
			mats.push(id);
		}
		// a scatter part's instances: each its own item (the device draws no instanced item), with the part's material
		// times the instance's colour (three's instanceColor) when the part has colours
		match instances {
			Some((n, matrices, colors)) => {
				for k in 0..n {
					let Some(m) = matrices.get(k * 16..k * 16 + 16) else { break };
					let own = match colors.as_ref().and_then(|c| c.get(k * 3..k * 3 + 3)) {
						Some(c) => mats.iter().map(|id| *tinted.entry((id.0, [c[0].to_bits(), c[1].to_bits(), c[2].to_bits()])).or_insert_with(|| {
							list.materials.push(times_colour(&list.materials[id.0 as usize], [c[0], c[1], c[2]]));
							report.instance_colours += 1;
							MaterialId(list.materials.len() as u32 - 1)
						})).collect(),
						None => mats.clone(),
					};
					list.items.push(Item { mesh: mesh_id, transform: mul(&item.transform, m), materials: own, ..item.clone() });
					report.instances += 1;
				}
			}
			None => list.items.push(Item { mesh: mesh_id, materials: mats, ..item.clone() }),
		}
		report.items += 1;
	}
	(list, report)
}

/// A material times an instance's colour (three's instanceColor multiplies the diffuse colour).
fn times_colour(m: &Material, c: Rgb) -> Material {
	let mut m = m.clone();
	match &mut m {
		Material::Standard { color, .. } | Material::Physical { color, .. } | Material::Basic { color, .. } => *color = [color[0] * c[0], color[1] * c[1], color[2] * c[2]],
		Material::Program { uniforms, .. } => {
			if let Some((_, Param::Vec3(color))) = uniforms.iter_mut().find(|(k, _)| k == "color") {
				*color = [color[0] * c[0], color[1] * c[1], color[2] * c[2]];
			}
		}
		_ => {}
	}
	m
}

/// One cc-view material as the cc-gpu kind of its three.js class. `tint`: the part draws its colours per vertex or
/// instance (applySculptColours: the look's colour white); `vertex_colors`: the shape group's mesh has them.
#[allow(clippy::too_many_arguments)]
fn material(m: &Material, kind: &str, info: &cc_view::scene::ItemInfo, part: Option<&Value>, tint: bool, vertex_colors: bool, textures: &mut Vec<Texture>, patterns: &mut Vec<(&'static str, TextureId)>, report: &mut Report) -> Material {
	let Material::Program { base, program, uniforms } = m else {
		count(&mut report.kinds, "as given");
		return m.clone();
	};
	// a sculpt part's look: lookMaterial over the part's own fields (cc-view keeps the preset's name as text, which
	// its uniforms do not carry), with its pattern when the preset has one, or autoFlat's plain standard material
	// under auto colour
	if program == "src/material-look.js#lookMaterial" {
		if let Some(part) = part {
			let look = cc_gpu::material_look::LookInput::from(part);
			// the part's coplanar depth rank (tintSculpt: the offset cc-view kept on the material)
			let rank = ubool(uniforms, "polygonOffset", false).then(|| (ufloat(uniforms, "polygonOffsetFactor", 0.0) as f64, ufloat(uniforms, "polygonOffsetUnits", 0.0) as f64));
			let mut lm = cc_gpu::material_look::look_mat(&look, rank);
			if tint {
				lm.color = [1.0; 3];
			}
			// tintSculpt: the record's colour multiplies the part's look colour (cc-view passes it when it applies)
			if let Some(Param::Vec3(c)) = uniform(uniforms, "sculptTint") {
				for k in 0..3 {
					lm.color[k] *= c[k] as f64;
				}
			}
			let mut out = cc_gpu::material_look::material_of(&lm);
			if let Material::Standard { base, .. } | Material::Physical { base, .. } = &mut out {
				base.vertex_colors = vertex_colors;
			}
			// a glow on the record (object-glow.js forEachGlowMesh sets emissive and its intensity on the part's look)
			if let (Some(Param::Vec3(c)), Material::Standard { emissive, emissive_intensity, .. } | Material::Physical { emissive, emissive_intensity, .. }) = (uniform(uniforms, "emissive"), &mut out) {
				*emissive = *c;
				*emissive_intensity = ufloat(uniforms, "emissiveIntensity", 1.0);
			}
			// shared-sculpt.js sculptInstance draws a clone of each part's material (`material.clone()`), and three's
			// Material.copy does not carry `onBeforeCompile`: the clone a sculpt draws has lost addPattern's hook and
			// draws no pattern. A primitive's preset (usePrimitiveLook) is drawn as made and keeps it.
			// The pattern program stays (it carries what frame.rs's Physical cannot, the preset's sheenRoughness, which
			// the clone keeps) with every amount of the pattern at 0.
			let cloned = part.get("primitiveLook").is_none();
			let pattern = lm.pattern.clone().map(|mut p| {
				if cloned {
					p.amount = [0.0; 4];
				}
				p
			});
			if let Some(p) = &pattern {
				let id = patterns.iter().find(|(n, _)| *n == p.pattern).map(|(_, id)| *id).or_else(|| {
					let t = cc_gpu::material_look::pattern_texture(p.pattern)?;
					textures.push(t);
					let id = TextureId(textures.len() as u32 - 1);
					patterns.push((p.pattern, id));
					Some(id)
				});
				if let Some(mut m) = id.and_then(|id| cc_gpu::stage_set::pattern_material(&out, p, id)) {
					count(&mut report.kinds, "lookMaterial pattern");
					// the preset's sheenRoughness, which frame.rs's Physical does not carry (cc-gpu device.rs reads it)
					if let Material::Program { uniforms, .. } = &mut m {
						if lm.sheen > 0.0 {
							uniforms.push(("sheenRoughness".into(), cc_gpu::frame::Param::Float(lm.sheen_roughness as f32)));
						}
					}
					return m;
				}
			}
			count(&mut report.kinds, "lookMaterial");
			return out;
		}
	}
	// the stage set's programs (lane bind-stage)
	if program == "src/room.jsx#makeDeckMaterial" {
		count(&mut report.kinds, "deck");
		return cc_gpu::stage_set::deck_material(ubool(uniforms, "light", false));
	}
	if program == "src/grid-floor.jsx#GridFloor" {
		count(&mut report.kinds, "grid floor");
		return Material::Program { base: base_of(base, uniforms), program: cc_gpu::stage_set::GRID_PROGRAM.into(), uniforms: uniforms.clone() };
	}
	let mut base = base_of(base, uniforms);
	// props.jsx Primitive: a plane is drawn double sided (the side cc-view passes as text)
	if program == "src/props.jsx#Primitive" && info.geometry.get("type").and_then(Value::as_str) == Some("PlaneGeometry") {
		base.side = Side::Double;
	}
	let color = ucolor(uniforms, "color", [1.0, 1.0, 1.0]);
	let out = match kind {
		"MeshStandardMaterial" => Material::Standard {
			base,
			color,
			roughness: ufloat(uniforms, "roughness", 1.0),
			metalness: ufloat(uniforms, "metalness", 0.0),
			emissive: ucolor(uniforms, "emissive", [0.0; 3]),
			emissive_intensity: ufloat(uniforms, "emissiveIntensity", 1.0),
			flat_shading: ubool(uniforms, "flatShading", false),
			map: None,
			normal_map: None,
			roughness_map: None,
			env_map_intensity: ufloat(uniforms, "envMapIntensity", 1.0),
		},
		"MeshPhysicalMaterial" => Material::Physical {
			base,
			color,
			roughness: ufloat(uniforms, "roughness", 1.0),
			metalness: ufloat(uniforms, "metalness", 0.0),
			emissive: ucolor(uniforms, "emissive", [0.0; 3]),
			emissive_intensity: ufloat(uniforms, "emissiveIntensity", 1.0),
			flat_shading: ubool(uniforms, "flatShading", false),
			map: None,
			clearcoat: ufloat(uniforms, "clearcoat", 0.0),
			clearcoat_roughness: ufloat(uniforms, "clearcoatRoughness", 0.0),
			transmission: ufloat(uniforms, "transmission", 0.0),
			thickness: ufloat(uniforms, "thickness", 0.0),
			ior: ufloat(uniforms, "ior", 1.5),
			sheen: ufloat(uniforms, "sheen", 0.0),
			sheen_color: ucolor(uniforms, "sheenColor", [0.0; 3]),
		},
		"MeshBasicMaterial" => Material::Basic { base, color, map: None },
		"LineBasicMaterial" => Material::Line { base, color, width: ufloat(uniforms, "linewidth", 1.0) },
		"SpriteMaterial" => {
			// a glow halo (object-glow.js makeHalo) carries the halo map (glow.rs `halo_texture`), made once a list
			let map = (program == "src/object-glow.js#makeHalo").then(|| {
				patterns.iter().find(|(n, _)| *n == "halo").map(|(_, id)| *id).unwrap_or_else(|| {
					textures.push(cc_gpu::glow::halo_texture());
					let id = TextureId(textures.len() as u32 - 1);
					patterns.push(("halo", id));
					id
				})
			});
			Material::Sprite { base, color, map, size_attenuation: ubool(uniforms, "sizeAttenuation", true) }
		}
		_ => {
			count(&mut report.kinds, format!("program {program}"));
			return Material::Program { base, program: program.clone(), uniforms: uniforms.clone() };
		}
	};
	count(&mut report.kinds, kind);
	out
}

/// cc-view's `ShapeMeshes`: every sculpt part's stand-in mesh of `draw` filled with its cc-shape mesh (one mesh per
/// part; a scatter part's instances stay one item, as cc-view hands it). `doc` is `{ activeSceneId, scene }`.
pub fn fill_shapes(doc: &Value, draw: &mut SceneDraw) {
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	let mut sculpts = Sculpts { scene, groups: HashMap::new() };
	for (item, info) in draw.list.items.iter().zip(&draw.info) {
		let m = item.mesh.0 as usize;
		if !info.geometry.is_null() || !draw.list.meshes[m].positions.is_empty() || !matches!(info.kind.as_str(), "Mesh" | "InstancedMesh") {
			continue;
		}
		let Some(oid) = info.owner.get("sceneObjectId").and_then(Value::as_str) else { continue };
		if let Ok((_, meshes)) = sculpts.group(oid) {
			if let Some(g) = meshes.iter().find(|g| g.name == info.name) {
				draw.list.meshes[m] = mesh_of(&g.geometry);
			}
		}
	}
}

/// Binds cc-shape's meshes into cc-view's draws on this thread (the page's module and the native tools call it once).
pub fn bind() {
	cc_view::scene::set_shape_meshes(Some(fill_shapes));
}
