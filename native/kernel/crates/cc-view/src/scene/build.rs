//! The lane's part of the App.jsx Canvas (4459-4600) at a frame, in the order the page mounts it: the stage's
//! lights (StageLights), the floor (GridFloor or Room), the props (SetProps), the figure looks (LowvisSkin) and the
//! characters' group; then the walk page.js DRAW makes over the scene (items, lights, background, fog). The other
//! lanes' parts of the same Canvas (the key-light puck, gizmos, editor handles, plan board, ghosts) are theirs and
//! join their items into the same traversal in the page lane (session.rs).

use super::three_object::{self as t, Draws, Graph};
use super::{EditorShow, ItemInfo, SceneDraw};
use super::stage_characters::{PosedRig, View};
use crate::types::{CamState, Setup, ViewCams};
use cc_doc::json::Value;
use cc_gpu::frame as f;

/// page.js OWNER_KEYS.
pub const OWNER_KEYS: [&str; 15] = ["sceneObjectId", "characterPick", "shotCameraPick", "keyLightPick", "pathIndex", "pathRing", "craneIndex", "craneRing", "emptyPick", "emptyMarker", "lightMarker", "lightCone", "sceneLight", "gizmoHandleProxy", "cutoutTexture"];

/// The scene graph of the lane's part at `frame`.
pub fn graph_at(doc: &Value, frame: u32, show: &EditorShow) -> Graph {
	graph_with(doc, frame, show, |_, _, _, _| {})
}

/// Read the very transforms used for a draw, including carriers, take tracks and the pose layer.
/// Only a caller explicitly asking for the transforms pays for the records.
pub fn transforms(doc: &Value, frame: u32, show: &EditorShow) -> Value {
	let mut objects = Vec::new();
	let mut rigs = Vec::new();
	let number = |n: &[f64]| Value::Arr(n.iter().copied().map(Value::Num).collect());
	graph_with(doc, frame, show, |graph, views, posed, carriers| {
		for (id, node) in graph.nodes.iter().enumerate() {
			let Some((_, Value::Str(key))) = node.user.iter().find(|(name, _)| name == "sceneObjectId") else { continue };
			if !graph.shown(id) { continue; }
			let ([x, y, z], q, _) = t::decompose(&graph.world(id));
			let quat = Value::obj(vec![("x", Value::Num(q[0])), ("y", Value::Num(q[1])), ("z", Value::Num(q[2])), ("w", Value::Num(q[3]))]);
			objects.push((key.clone(), Value::obj(vec![
				("frame", Value::Num(frame as f64)), ("x", Value::Num(x)), ("y", Value::Num(y)), ("z", Value::Num(z)), ("quat", quat),
			])));
		}
		for ((view, rig), carrier) in views.iter().zip(posed).zip(carriers) {
			if let Some(actor) = &view.imported {
				rigs.push((view.pick_id.clone(), actor.bones(view, carrier)));
				continue;
			}
			let Some(p) = rig else { continue };
			let bones = p.rig.bone_names.iter().enumerate().map(|(i, name)| {
				let name = name.strip_prefix("mixamorig").unwrap_or(name).trim_start_matches(':');
				(name.to_string(), Value::obj(vec![("position", number(&p.worlds[i][12..15])), ("quaternion", number(&p.rig.quaternion[i]))]))
			}).collect();
			rigs.push((view.pick_id.clone(), Value::Obj(bones)));
		}
	});
	Value::obj(vec![("frame", Value::Num(frame as f64)), ("objects", Value::Obj(objects)), ("rigs", Value::Obj(rigs))])
}

fn graph_with(doc: &Value, frame: u32, show: &EditorShow, inspect: impl FnOnce(&Graph, &[View], &[Option<PosedRig>], &[t::M4])) -> Graph {
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	let stage = scene.get("stage").unwrap_or(&Value::Null);
	let mut graph = Graph::new();
	// the fill and rim aim as the look the list draws (`finish_look::passes`: the view setting's default) sets them
	let bands = cc_gpu::composite::look_for(None, super::finish_look::TOON_DEFAULT).and_then(cc_gpu::finish::finish_look).is_some_and(|l| matches!(l.surface, cc_gpu::finish::Surface::Bands { .. }));
	super::room::stage_lights(&mut graph, stage, show.light_theme, show.grid, bands);
	graph.mark_part("lights");
	let lighting = stage.get("lighting");
	let sky = lighting.and_then(|l| l.get("sky")).map_or(true, Value::is_null);
	let hdr_back = lighting.map_or(false, |l| l.get("hdr").map_or(false, |h| !h.is_null()) && l.get("hdrBackground").and_then(Value::as_bool).unwrap_or(true));
	let floor_light = show.light_theme && sky && !hdr_back;
	if show.grid {
		super::grid_floor::grid_floor(&mut graph, floor_light);
	} else if stage.get("floor").and_then(Value::as_bool).unwrap_or(true) {
		super::room::room(&mut graph, floor_light);
	}
	graph.mark_part("floor");
	// the cast as the page holds it after opening the stage (scenes.js createSceneStage carries each row over)
	let characters = super::figure::opened_cast(stage);
	let views = super::stage_characters::character_views(&characters, frame as f64);
	let carriers = super::stage_characters::carriers_at(scene, &views, frame as f64);
	let posed = super::stage_characters::pose_cast_carried(&views, frame as f64, &carriers);
	let attach_frame = |character: &str, bone: Option<&str>| -> Option<t::M4> {
		let i = views.iter().position(|v| v.pick_id == character)?;
		super::stage_attach_frames::attach_frame_matrix(posed[i].as_ref()?, bone)
	};
	super::props::set_props(&mut graph, scene, frame as f64, show, &attach_frame);
	graph.mark_part("props");
	inspect(&graph, &views, &posed, &carriers);
	super::stage_characters::add_cast_carried(&mut graph, &views, &posed, &carriers);
	// add_cast adds the skins first, then the characters' group as the last root child
	let last = *graph.nodes[Graph::ROOT].children.last().unwrap();
	graph.mark_part("skin");
	if let Some(slot) = graph.parts.iter_mut().find(|(n, _)| *n == last) {
		slot.1 = "cast";
	}
	graph
}

/// The drawing camera for a session camera, before the viewport crops it.
pub fn camera_of(c: &CamState) -> f::Camera {
	f::Camera {
		world: c.world.map(|v| v as f32),
		projection: f::Projection::Perspective { fov_y_deg: c.fov.unwrap_or(50.0) as f32, aspect: c.aspect.unwrap_or(1.0) as f32, near: c.near as f32, far: c.far as f32, zoom: c.zoom as f32 },
		lens: None,
		frame_aspect: None,
	}
}

fn rgb(c: t::Rgb) -> f::Rgb {
	[c[0] as f32, c[1] as f32, c[2] as f32]
}

fn param(v: &Value) -> f::Param {
	match v {
		Value::Bool(b) => f::Param::Bool(*b),
		Value::Num(n) => f::Param::Float(*n as f32),
		Value::Str(s) => match t::color_style(s) {
			Some(c) => f::Param::Vec3(rgb(c)),
			None => f::Param::Floats(Vec::new()),
		},
		Value::Arr(a) => f::Param::Floats(a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()),
		_ => f::Param::Floats(Vec::new()),
	}
}

/// The document at `frame` as a draw list beside what the oracle reads.
pub fn draw_at(doc: &Value, frame: u32, cams: &ViewCams, _setup: &Setup, show: &EditorShow) -> SceneDraw {
	let graph = graph_at(doc, frame, show);
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	let stage = scene.get("stage").unwrap_or(&Value::Null);
	let (background, fog_color, near, far) = super::room::atmosphere(stage, show.light_theme, show.grid);
	let mut list = f::DrawList {
		meshes: Vec::new(),
		textures: Vec::new(),
		materials: Vec::new(),
		items: Vec::new(),
		lights: Vec::new(),
		camera: camera_of(if cams.look_through_shot { &cams.shot } else { &cams.editor }),
		look: f::Look {
			tone_mapping: f::ToneMapping::AgX,
			exposure: 1.0,
			srgb_output: true,
			shadows: f::ShadowKind::Pcf,
			background: f::Background::Color(rgb(t::color_style(&format!("#{background}")).unwrap_or([0.0; 3]))),
			environment: None,
			environment_intensity: 0.0,
			fog: Some(f::Fog::Linear { color: rgb(t::color_style(&format!("#{fog_color}")).unwrap_or([0.0; 3])), near: near as f32, far: far as f32 }),
			samples: 4,
			pixel_ratio: 1.0,
			letterbox: [0.0; 3],
			passes: super::finish_look::passes(stage, show),
		},
		overlays: Vec::new(),
		layer: f::Layer::ViewOnly,
		ext: Default::default(),
	};
	stage_look(&mut list, stage, show);
	let mut info = Vec::new();
	let mut lights = Vec::new();
	let mut light_owners = Vec::new();
	let mut mesh_of: Vec<Option<u32>> = vec![None; graph.geometries.len()];
	let mut pick = 0u32;
	for id in graph.traverse() {
		let node = &graph.nodes[id];
		match &node.draws {
			Draws::Group => {}
			Draws::Light(l) => {
				if !graph.shown(id) {
					continue;
				}
				let world = graph.world(id);
				let owner = graph.owner(id, &OWNER_KEYS);
				let hex = |c: t::Rgb| Value::str(t::hex_string(c));
				let onum = |x: Option<f64>| x.map_or(Value::Null, Value::Num);
				lights.push(Value::obj(vec![
					("type", Value::str(l.kind)),
					("color", hex(l.color)),
					("intensity", Value::Num(l.intensity)),
					("world", Value::Arr(world.iter().map(|v| Value::Num(*v)).collect())),
					("target", l.target.map_or(Value::Null, |m| Value::Arr(vec![Value::Num(m[12]), Value::Num(m[13]), Value::Num(m[14])]))),
					("castShadow", Value::Bool(l.cast_shadow)),
					("distance", onum(l.distance)),
					("angle", onum(l.angle)),
					("penumbra", onum(l.penumbra)),
					("decay", onum(l.decay)),
					("groundColor", l.ground.map_or(Value::Null, hex)),
					("owner", owner.clone()),
				]));
				light_owners.push(owner);
				let p = [world[12] as f32, world[13] as f32, world[14] as f32];
				list.lights.push(match l.kind {
					"HemisphereLight" => f::Light::Hemisphere { sky: rgb(l.color), ground: rgb(l.ground.unwrap_or([0.0; 3])), intensity: l.intensity as f32, up: [0.0, 1.0, 0.0] },
					"AmbientLight" => f::Light::Ambient { color: rgb(l.color), intensity: l.intensity as f32 },
					"PointLight" => f::Light::Point { color: rgb(l.color), intensity: l.intensity as f32, position: p, distance: l.distance.unwrap_or(0.0) as f32, decay: l.decay.unwrap_or(2.0) as f32, shadow: None },
					"SpotLight" => f::Light::Spot {
						color: rgb(l.color),
						intensity: l.intensity as f32,
						position: p,
						target: l.target.map_or([0.0; 3], |m| [m[12] as f32, m[13] as f32, m[14] as f32]),
						distance: l.distance.unwrap_or(0.0) as f32,
						angle: l.angle.unwrap_or(0.0) as f32,
						penumbra: l.penumbra.unwrap_or(0.0) as f32,
						decay: l.decay.unwrap_or(2.0) as f32,
						shadow: None,
					},
					_ => f::Light::Directional { color: rgb(l.color), intensity: l.intensity as f32, position: p, target: l.target.map_or([0.0; 3], |m| [m[12] as f32, m[13] as f32, m[14] as f32]), shadow: None },
				});
			}
			Draws::Item { kind, geometry, materials } => {
				if !graph.shown(id) {
					continue;
				}
				let world = graph.world(id);
				let g = &graph.geometries[*geometry];
				let mesh = match mesh_of[*geometry] {
					Some(m) => m,
					None => {
						let topology = match *kind {
							"LineSegments" => f::Topology::Lines,
							"Line" => f::Topology::LineStrip,
							"Points" => f::Topology::Points,
							_ => f::Topology::Triangles,
						};
						list.meshes.push(g.mesh(topology));
						let m = (list.meshes.len() - 1) as u32;
						mesh_of[*geometry] = Some(m);
						m
					}
				};
				let mats: Vec<f::MaterialId> = materials
					.iter()
					.map(|m| {
						list.materials.push(f::Material::Program {
							base: f::MaterialBase {
								opacity: m.param("opacity").and_then(Value::as_f64).unwrap_or(1.0) as f32,
								transparent: m.param("transparent").and_then(Value::as_bool).unwrap_or(false),
								side: f::Side::Front,
								// three's material.blending (object-glow.js's halo: AdditiveBlending)
								blend: if m.param("blending").and_then(Value::as_str) == Some("additive") { f::Blend::Additive } else { f::Blend::Normal },
								depth_test: m.param("depthTest").and_then(Value::as_bool).unwrap_or(true),
								depth_write: m.param("depthWrite").and_then(Value::as_bool).unwrap_or(true),
								alpha_test: 0.0,
								vertex_colors: m.param("vertexColors").and_then(Value::as_bool).unwrap_or(false),
								polygon_offset: None,
								tone_mapped: true,
								fog: true,
							},
							program: m.program.clone(),
							uniforms: m.params.iter().map(|(k, v)| (k.clone(), param(v))).collect(),
						});
						f::MaterialId((list.materials.len() - 1) as u32)
					})
					.collect();
				pick += 1;
				list.items.push(f::Item {
					mesh: f::MeshId(mesh),
					transform: world.map(|v| v as f32),
					materials: mats,
					pick: f::PickId(pick),
					pick_sub: 0,
					visible: true,
					cast_shadow: node.cast_shadow,
					receive_shadow: node.receive_shadow,
					// stage-finish.js noLine's marks: an item that takes no ink (the finish reads it when its pass says
					// `outlines`, cc_gpu::finish::stage_pass)
					outline: !node.user.iter().any(|(k, v)| ((k == "noInk" || k == "beautyOnly") && v.as_bool() == Some(true)) || k == "cutoutTexture"),
					render_order: node.render_order,
					layer: if node.layers & 1 != 0 { f::Layer::Both } else { f::Layer::ViewOnly },
				});
				info.push(ItemInfo {
					kind: kind.to_string(),
					name: node.name.clone(),
					layers: node.layers,
					owner: graph.owner(id, &OWNER_KEYS),
					material_types: materials.iter().map(|m| m.kind.to_string()).collect(),
					world,
					geometry: super::sh_assets::geometry_summary(node, g.summary()),
					instances: node.user.iter().find(|(k, _)| k == "instances").and_then(|(_, v)| v.as_f64()).map(|n| n as u32),
					part: graph.part_of(id),
				});
			}
		}
	}
	SceneDraw {
		list,
		info,
		light_owners,
		lights,
		background: Value::str(background),
		fog: Value::obj(vec![("color", Value::str(fog_color)), ("near", Value::Num(near)), ("far", Value::Num(far)), ("density", Value::Null)]),
	}
}

/// StageAtmosphere's look of the list (lane bind-stage; `cc_gpu::stage_set::atmosphere`, stage-sky.jsx): the sky a
/// perspective camera sees (a flat colour, the gradient sky as an equirectangular texture, or a built-in HDR map as
/// the backdrop), its intensity, the exposure, the environment's intensity and turn, and a built-in HDR map as the
/// environment's float source (the look's own environment map, `environmentSpec`, is bind-surface's to make). The
/// draw's summary keeps the flat colour (what the page's scene record reads).
fn stage_look(list: &mut f::DrawList, stage: &Value, show: &EditorShow) {
	use cc_gpu::stage_set::{atmosphere, gradient_texture, Backdrop};
	let a = atmosphere(stage, show.light_theme, show.grid);
	let perspective = matches!(list.camera.projection, f::Projection::Perspective { .. });
	// a built-in map is drawn and converted once a thread (stage-hdr-map.js caches it the same way): the backdrop as
	// an RGBA8 texture, the environment's floats
	type Maps = (cc_gpu::frame::Texture, cc_gpu::frame::FloatTexture);
	thread_local! {
		static MAPS: std::cell::RefCell<Vec<(String, std::rc::Rc<Maps>)>> = const { std::cell::RefCell::new(Vec::new()) };
	}
	let hdr = |id: &str| -> Option<std::rc::Rc<Maps>> {
		MAPS.with(|c| {
			if let Some((_, m)) = c.borrow().iter().find(|(k, _)| k == id) {
				return Some(m.clone());
			}
			let map = cc_gpu::hdr::builtin_map(id).ok()?.0;
			let m = std::rc::Rc::new((cc_gpu::hdr::map_rgba8_texture(&map), cc_gpu::hdr::map_float_texture(&map)));
			c.borrow_mut().push((id.to_string(), m.clone()));
			Some(m)
		})
	};
	match (&a.background, perspective) {
		(Backdrop::Gradient(_), true) => {
			let look = cc_gpu::lights::stage_look(stage.get("lighting"), stage.get("keyLight"), show.light_theme, show.grid);
			let sky = look.get("sky").and_then(Value::as_str).unwrap_or("#232428").to_string();
			let top = look.get("skyTop").and_then(Value::as_str).unwrap_or(&sky).to_string();
			list.textures.push(gradient_texture(&sky, &top));
			list.look.background = f::Background::Texture { texture: f::TextureId(list.textures.len() as u32 - 1), equirect: true };
		}
		(Backdrop::Hdr(id), true) => {
			if let Some(m) = hdr(id) {
				list.textures.push(m.0.clone());
				list.look.background = f::Background::Texture { texture: f::TextureId(list.textures.len() as u32 - 1), equirect: true };
			}
		}
		(Backdrop::Color(c), true) => list.look.background = f::Background::Color([c[0] as f32, c[1] as f32, c[2] as f32]),
		(_, false) => list.look.background = f::Background::Color(a.flat.map(|x| x as f32)),
	}
	// `scene.fog = new THREE.Fog(flat, near, far)`: the flat colour is the backdrop's horizon when an HDR map is the sky
	if let Some(f::Fog::Linear { color, .. }) = &mut list.look.fog {
		*color = a.flat.map(|x| x as f32);
	}
	list.look.exposure = a.exposure as f32;
	list.look.environment_intensity = a.environment_intensity as f32;
	list.ext.background_intensity = Some(a.background_intensity as f32);
	list.ext.background_rotation = Some([0.0, a.rotation_y as f32, 0.0]);
	list.ext.environment_rotation = Some([0.0, a.rotation_y as f32, 0.0]);
	if let Some(id) = a.environment.as_ref().and_then(Value::as_str) {
		if let Some(m) = hdr(id) {
			list.ext.environment_source = Some(m.1.clone());
		}
	}
	// no built-in map: the look's own environment (stage-environment.js environmentSpec, stage-sky.jsx), when it has
	// one; its intensity and turn are the atmosphere's (set above)
	if list.ext.environment_source.is_none() {
		if let Some(e) = cc_gpu::pmrem::stage_environment(stage, show.light_theme, show.grid) {
			list.ext.environment_source = Some(e.source);
		}
	}
}

/// page.js DRAW's items, lights, background and fog of a draw (materials as their type names only).
pub fn summary(draw: &SceneDraw) -> Value {
	let items = draw
		.info
		.iter()
		.zip(&draw.list.items)
		.map(|(i, item)| {
			Value::obj(vec![
				("kind", Value::str(i.kind.clone())),
				("name", Value::str(i.name.clone())),
				("layers", Value::Num(i.layers as f64)),
				("owner", i.owner.clone()),
				("world", Value::Arr(i.world.iter().map(|v| Value::Num(*v)).collect())),
				("geometry", i.geometry.clone()),
				("materials", Value::Arr(i.material_types.iter().map(|m| Value::obj(vec![("type", Value::str(m.clone()))])).collect())),
				("castShadow", Value::Bool(item.cast_shadow)),
				("receiveShadow", Value::Bool(item.receive_shadow)),
				("renderOrder", Value::Num(item.render_order as f64)),
				("instances", i.instances.map_or(Value::Null, |n| Value::Num(n as f64))),
			])
		})
		.collect();
	Value::obj(vec![("background", draw.background.clone()), ("fog", draw.fog.clone()), ("items", Value::Arr(items)), ("lights", Value::Arr(draw.lights.clone()))])
}
