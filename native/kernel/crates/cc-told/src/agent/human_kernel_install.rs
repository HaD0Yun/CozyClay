//! bin/agent/human-kernel-install.mjs (235 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_human_kernel_install
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): kernelEditor.
#![allow(unused_variables, clippy::all)]
use crate::records::{codec, literal, object_made, rigs, scene_form, scene_objects as so, scenes, take_source};
use crate::studio::attach::same_key;
use crate::studio::gaps::contact_gaps_with;
use crate::studio::scene::jsx::*;
use crate::studio::scene::local;
use crate::types::Drawn;
use cc_motion::math::{cos, sin, sqrt};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// What the motion's run reads from and writes to the Studio: the page's describe and contact_gaps, and the editor
/// actions (an action refused: Err with its code and words).
pub trait Hub {
	fn describe(&mut self, args: &JsVal) -> Result<JsVal, JsErr>;
	fn contact_gaps(&mut self, args: &JsVal) -> Result<JsVal, JsErr>;
	fn invoke(&mut self, action: &str, args: &JsVal) -> Result<JsVal, JsErr>;
}

fn refused(code: &str, m: impl Into<String>) -> JsErr {
	JsErr::coded(code, m)
}
/// The active scene of a document as `doc` answers it.
pub fn active_scene(doc: &JsVal) -> JsVal {
	let all = arr(doc.get("scenes").get("scenes"));
	all.iter().find(|sc| same_key(sc.get("id"), doc.get("scenes").get("activeSceneId"))).or(all.first()).cloned().unwrap_or(NULL)
}

/// drawnParts(row): the drawn parts of a shown sculpt (as describe { parts: true } tells them), or null.
pub fn drawn_parts_of(row: &JsVal, drawn: &dyn Drawn) -> JsVal {
	if row.get("renderer").str() != Some("sculpt") || truthy(row.get("hidden")) || !is_arr(row.get("recipe").get("parts")) || arr(row.get("recipe").get("parts")).is_empty() {
		return NULL;
	}
	match drawn.parts(row) {
		Some(p) if is_arr(&p) && !arr(&p).is_empty() => p,
		_ => NULL,
	}
}
/// `drawnParts(row, S)` (S: three.js and the shape maker; here the Drawn seam: drawn_parts_of).
pub fn drawn_parts(row: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	Err(thrown("drawnParts measures the Studio's meshes: call drawn_parts_of with a Drawn"))
}

// ---- the stand-in primitives as three.js builds them (src/props.jsx Primitive: a 0.5 m sphere of 28 x 18 segments, a
// 1 m box, both lifted 0.5 m onto the base pivot), as triangle soups in the object's own frame, its scale applied ----
fn box_triangles() -> Vec<[f32; 9]> {
	let mut verts: Vec<[f32; 3]> = Vec::new();
	let mut idx: Vec<usize> = Vec::new();
	let plane = |verts: &mut Vec<[f32; 3]>, idx: &mut Vec<usize>, u: usize, v: usize, w: usize, udir: f64, vdir: f64, width: f64, height: f64, depth: f64| {
		let base = verts.len();
		let (wh, hh, dh) = (width / 2.0, height / 2.0, depth / 2.0);
		for iy in 0..2 {
			let y = iy as f64 * height - hh;
			for ix in 0..2 {
				let x = ix as f64 * width - wh;
				let mut vec = [0.0f64; 3];
				vec[u] = x * udir;
				vec[v] = y * vdir;
				vec[w] = dh;
				verts.push([vec[0] as f32, vec[1] as f32, vec[2] as f32]);
			}
		}
		let (a_, b_, c_, d_) = (base, base + 2, base + 3, base + 1);
		idx.extend([a_, b_, d_, b_, c_, d_]);
	};
	let (x, y, z) = (0, 1, 2);
	plane(&mut verts, &mut idx, z, y, x, -1.0, -1.0, 1.0, 1.0, 1.0);
	plane(&mut verts, &mut idx, z, y, x, 1.0, -1.0, 1.0, 1.0, -1.0);
	plane(&mut verts, &mut idx, x, z, y, 1.0, 1.0, 1.0, 1.0, 1.0);
	plane(&mut verts, &mut idx, x, z, y, 1.0, -1.0, 1.0, 1.0, -1.0);
	plane(&mut verts, &mut idx, x, y, z, 1.0, -1.0, 1.0, 1.0, 1.0);
	plane(&mut verts, &mut idx, x, y, z, -1.0, -1.0, 1.0, 1.0, -1.0);
	idx.chunks(3).map(|t| { let (p, q, r) = (verts[t[0]], verts[t[1]], verts[t[2]]); [p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]] }).collect()
}
fn sphere_triangles() -> Vec<[f32; 9]> {
	let (radius, ws, hs) = (0.5f64, 28usize, 18usize);
	let pi = std::f64::consts::PI;
	let mut verts: Vec<[f32; 3]> = Vec::new();
	let mut grid: Vec<Vec<usize>> = Vec::new();
	for iy in 0..=hs {
		let v = iy as f64 / hs as f64;
		let theta = v * pi;
		let y = radius * cos(theta);
		let ring = sqrt(radius * radius - y * y);
		let mut row = Vec::new();
		for ix in 0..=ws {
			let u = ix as f64 / ws as f64;
			let phi = u * (pi * 2.0);
			verts.push([(-ring * cos(phi)) as f32, y as f32, (ring * sin(phi)) as f32]);
			row.push(verts.len() - 1);
		}
		grid.push(row);
	}
	let mut idx = Vec::new();
	for iy in 0..hs {
		for ix in 0..ws {
			let (a_, b_, c_, d_) = (grid[iy][ix + 1], grid[iy][ix], grid[iy + 1][ix], grid[iy + 1][ix + 1]);
			if iy != 0 {
				idx.extend([a_, b_, d_]);
			}
			if iy != hs - 1 {
				idx.extend([b_, c_, d_]);
			}
		}
	}
	idx.chunks(3).map(|t| { let (p, q, r) = (verts[t[0]], verts[t[1]], verts[t[2]]); [p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]] }).collect()
}
/// One primitive's soup at scale [sx, sy, sz], lifted 0.5 m: three's applyMatrix4 of the scale-and-lift matrix, stored f32.
fn primitive_soup(tris: &[[f32; 9]], sc: [f64; 3]) -> Vec<f64> {
	let mut out = Vec::with_capacity(tris.len() * 9);
	for t in tris {
		for k in 0..3 {
			let (x, y, z) = (t[k * 3] as f64, t[k * 3 + 1] as f64, t[k * 3 + 2] as f64);
			// m = [sx 0 0 0; 0 sy 0 0.5sy; 0 0 sz 0; 0 0 0 1] (column-major e: 0,1,2,3 | 4..7 | 8..11 | 12..15)
			let e = [sc[0], 0.0, 0.0, 0.0, 0.0, sc[1], 0.0, 0.0, 0.0, 0.0, sc[2], 0.0, 0.0, sc[1] * 0.5, 0.0, 1.0];
			let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
			out.push((((e[0] * x + e[4] * y + e[8] * z + e[12]) * w) as f32) as f64);
			out.push((((e[1] * x + e[5] * y + e[9] * z + e[13]) * w) as f32) as f64);
			out.push((((e[2] * x + e[6] * y + e[10] * z + e[14]) * w) as f32) as f64);
		}
	}
	out
}
/// drawnGroups(objects): the triangle soups the Studio draws of each shown object (a sculpt's from the shape maker
/// through Drawn; a sphere's and a cube's built here), in each object's own frame with its scale. -> [(id, soups)].
pub fn drawn_soups(objects: &[JsVal], drawn: &dyn Drawn) -> Vec<(String, Vec<Vec<f64>>)> {
	let sculpts = drawn.soups(&a(objects.to_vec()));
	let mut out = Vec::new();
	for row in objects {
		let Some(id) = row.get("id").str().filter(|x| !x.is_empty()) else { continue };
		if truthy(row.get("hidden")) {
			continue;
		}
		let sc = [or_n(row.get("scaleX"), 1.0), or_n(row.get("scaleY"), 1.0), or_n(row.get("scaleZ"), 1.0)];
		let soups: Vec<Vec<f64>> = match row.get("renderer").str() {
			Some("sphere") => vec![primitive_soup(&sphere_triangles(), sc)],
			Some("cube") => vec![primitive_soup(&box_triangles(), sc)],
			Some("sculpt") if is_arr(row.get("recipe").get("parts")) && !arr(row.get("recipe").get("parts")).is_empty() => sculpts.iter().find(|(k, _)| k == id).map(|(_, s_)| s_.iter().map(|x| x.iter().map(|v| *v as f64).collect()).collect()).unwrap_or_default(),
			_ => vec![],
		};
		if !soups.is_empty() {
			out.push((id.to_string(), soups));
		}
	}
	out
}
/// `drawnGroups(objects, S)` (the groups of three.js: drawn_soups gives their triangle soups).
pub fn drawn_groups(objects: &JsVal, s_: &JsVal) -> Res<JsVal> {
	Err(thrown("drawnGroups builds three.js groups: call drawn_soups"))
}

/// The editor of one ask on a copy of the kernel's scene (kernelEditor).
pub struct Editor<'d> {
	pub document: JsVal,
	pub scene: JsVal,
	pub form: JsVal,
	pub figure: JsVal,
	pub ask_id: String,
	pub who: Vec<String>,
	made: usize,
	pub objects: Vec<JsVal>,
	pub characters: Vec<JsVal>,
	pub frame_count: f64,
	start: (Vec<JsVal>, Vec<JsVal>, f64),
	pub drawn: &'d dyn Drawn,
	/// What a recorder hears: describe { parts: true } answers (each row's parts), and each contact_gaps (args, answer, the soups measured).
	pub on_parts: Option<Box<dyn FnMut(&str, &JsVal) + 'd>>,
	pub on_gaps: Option<Box<dyn FnMut(&JsVal, &JsVal, &[(String, Vec<Vec<f64>>)]) + 'd>>,
}
impl<'d> Editor<'d> {
	/// kernelEditor({ document, ask, figure }).
	pub fn new(document: &JsVal, ask: &JsVal, figure: &JsVal, drawn: &'d dyn Drawn) -> Result<Editor<'d>, JsErr> {
		let scene = active_scene(document);
		if scene.is_nullish() {
			return Err(refused("INVALID_DOCUMENT", "the document has no scene"));
		}
		let form = or(document.get("form"), &s("human")).clone();
		let objects = arr(&json_clone(or(scene.get("objects"), &a(vec![])))).to_vec();
		let characters = arr(&json_clone(or(scene.get("stage").get("characters"), &a(vec![])))).to_vec();
		let frame_count = or_n(scene.get("shotDocument").get("frameCount"), 360.0);
		let who: Vec<String> = if is_arr(ask.get("who")) {
			let mut w: Vec<String> = Vec::new();
			for x in arr(ask.get("who")) {
				let id = if x.str().is_some() { x.clone() } else { x.get("id").clone() };
				if truthy(&id) {
					let k = js_string(&id);
					if !w.contains(&k) {
						w.push(k);
					}
				}
			}
			w
		} else {
			vec![]
		};
		Ok(Editor { document: document.clone(), scene, form, figure: figure.clone(), ask_id: js_string(ask.get("id")), who, made: 0, start: (objects.iter().map(json_clone).collect(), characters.iter().map(json_clone).collect(), frame_count), objects, characters, frame_count, drawn, on_parts: None, on_gaps: None })
	}
	fn fresh(&mut self, kind: &str) -> String {
		self.made += 1;
		format!("{kind}-{}-{}", self.ask_id, self.made)
	}
	fn object(&self, id: &JsVal) -> Result<JsVal, JsErr> {
		self.objects.iter().find(|r| same_key(r.get("id"), id)).cloned().ok_or_else(|| refused("STALE_TARGET", format!("Object {} is not in this scene.", js_string(id))))
	}
	fn character(&self, id: &JsVal) -> Result<JsVal, JsErr> {
		self.characters.iter().find(|r| same_key(r.get("id"), id)).cloned().ok_or_else(|| refused("STALE_TARGET", format!("Character {} is not in this scene.", js_string(id))))
	}
	fn put_character(&mut self, id: &JsVal, next: &dyn Fn(&JsVal) -> JsVal) -> Result<(), JsErr> {
		let mut out = Vec::new();
		for (i, row) in self.characters.iter().enumerate() {
			out.push(if same_key(row.get("id"), id) { scenes::create_character_entry_v(&next(row), i)? } else { row.clone() });
		}
		self.characters = out;
		Ok(())
	}
	/// One editor action -> its receipt; a refusal: Err { code, message }.
	pub fn invoke_action(&mut self, action: &str, args: &JsVal) -> Result<JsVal, JsErr> {
		let receipt = |ids: Vec<JsVal>| o(vec![("affectedIds", a(ids)), ("authored", b(true))]);
		let stamped = |row: JsVal| -> JsVal {
			let own = row.get("made").clone();
			let note = row.get("note").clone();
			let mut rest = row.clone();
			del(&mut rest, "made");
			del(&mut rest, "note");
			let mut ob = Ob::new().spread(&rest).with("made", Ob::new().with("by", s("agent")).spread(&own).done());
			if !matches!(note, JsVal::Undef) {
				ob.set("note", note);
			}
			ob.done()
		};
		let named_patch = |args: &JsVal| { let mut p = Ob::new().spread(&if args.get("placement").is_nullish() { o(vec![]) } else { args.get("placement").clone() }); if !matches!(args.get("name"), JsVal::Undef) { p.set("name", args.get("name").clone()); } p.done() };
		match action {
			"object.sculpt" => {
				if !matches!(args.get("edits"), JsVal::Undef) {
					return Err(refused("UNSUPPORTED", "object.sculpt with edits is not written for the kernel's install"));
				}
				if !matches!(args.get("id"), JsVal::Undef) {
					let target = self.object(args.get("id"))?;
					if target.get("renderer").str() != Some("sculpt") {
						return Err(refused("UNSUPPORTED", format!("object.sculpt on a {} is not written for the kernel's install", js_string(target.get("renderer")))));
					}
					let patch = Ob::new().spread(&named_patch(args)).with("recipe", args.get("recipe").clone()).done();
					self.objects = so::update_scene_object_v(&self.objects, args.get("id"), &patch).map_err(JsErr::from)?;
					return Ok(receipt(vec![args.get("id").clone()]));
				}
				let made_one = so::create_sculpt_object_v(&o(vec![("recipe", args.get("recipe").clone()), ("name", args.get("name").clone())]), &a(self.objects.clone()), args.get("placement")).map_err(JsErr::from)?;
				if !truthy(made_one.get("object")) {
					return Err(refused("INVALID_ARGUMENT", format!("Recipe refused: {}", if made_one.get("error").is_nullish() { "unknown reason".into() } else { js_string(made_one.get("error")) })));
				}
				let id = self.fresh("sculpt");
				let row0 = Ob::new().spread(made_one.get("object")).with("id", s(id.clone())).done();
				let up = so::update_scene_object_v(&[row0], &s(id.clone()), &named_patch(args)).map_err(JsErr::from)?;
				let row = stamped(Ob::new().spread(&up[0]).spread(&object_made::made_args_v(args)).done());
				self.objects.push(row);
				Ok(receipt(vec![s(id)]))
			}
			"object.add" => {
				let made_one = so::create_scene_object_v(args.get("kind"), &a(self.objects.clone()), args.get("placement")).map_err(JsErr::from)?;
				if !truthy(&made_one) {
					return Err(refused("INVALID_ARGUMENT", format!("Unknown object kind: {}", js_string(args.get("kind")))));
				}
				let id = self.fresh("object");
				let row0 = Ob::new().spread(&made_one).with("id", s(id.clone())).done();
				let up = so::update_scene_object_v(&[row0], &s(id.clone()), &named_patch(args)).map_err(JsErr::from)?;
				let row = stamped(Ob::new().spread(&up[0]).spread(&object_made::made_args_v(args)).done());
				self.objects.push(row);
				Ok(receipt(vec![s(id)]))
			}
			"object.update" => {
				self.object(args.get("id"))?;
				self.objects = so::update_scene_object_v(&self.objects, args.get("id"), args.get("patch")).map_err(JsErr::from)?;
				Ok(receipt(vec![args.get("id").clone()]))
			}
			"object.remove" => {
				for id in arr(args.get("ids")) {
					self.object(id)?;
				}
				for id in arr(args.get("ids")) {
					self.objects = so::remove_scene_object_v(&self.objects, id);
				}
				Ok(receipt(arr(args.get("ids")).to_vec()))
			}
			"object.attach" => {
				self.object(args.get("objectId"))?;
				self.character(args.get("characterId"))?;
				let local_ = args.get("local");
				if !truthy(local_) {
					return Err(refused("UNSUPPORTED", "object.attach without a local place needs the page's drawn bone, which the kernel's install has not"));
				}
				let mut placement = Ob::new();
				for key in ["x", "y", "z", "rotX", "rot", "rotZ"] {
					placement.set(key, if is_fin(local_.get(key)) { local_.get(key).clone() } else { n(0.0) });
				}
				let attach = o(vec![("characterId", args.get("characterId").clone()), ("bone", if args.get("bone").is_nullish() { NULL } else { args.get("bone").clone() })]);
				let objs = so::set_scene_object_attach_v(&self.objects, args.get("objectId"), &attach);
				self.objects = so::update_scene_object_v(&objs, args.get("objectId"), &placement.done()).map_err(JsErr::from)?;
				Ok(receipt(vec![args.get("objectId").clone()]))
			}
			"object.detach" => {
				let row = self.object(args.get("objectId"))?;
				if !truthy(row.get("attach")) && !truthy(row.get("parent")) {
					return Err(refused("TARGET_NOT_READY", format!("{} is not attached to a character or in a group.", if truthy(row.get("name")) { js_string(row.get("name")) } else { js_string(args.get("objectId")) })));
				}
				let objs = so::set_scene_object_attach_v(&self.objects, args.get("objectId"), &NULL);
				self.objects = so::set_scene_object_parent_v(&objs, args.get("objectId"), &NULL);
				Ok(receipt(vec![args.get("objectId").clone()]))
			}
			"character.add" => {
				let mut value = Ob::new().spread(args.get("character")).done();
				if !has(&value, "look") {
					set(&mut value, "look", scene_form::look_for_form_v(&self.form));
				}
				if self.characters.iter().any(|r| same_key(r.get("id"), value.get("id"))) {
					return Err(refused("INVALID_ARGUMENT", "Character id already exists."));
				}
				let row = scenes::create_character_entry_v(&value, self.characters.len()).map_err(JsErr::from)?;
				self.characters.push(row);
				let k = js_string(value.get("id"));
				if !self.who.contains(&k) {
					self.who.push(k);
				}
				Ok(receipt(vec![value.get("id").clone()]))
			}
			"character.update" => {
				self.character(args.get("characterId"))?;
				let patch = args.get("patch").clone();
				self.put_character(args.get("characterId"), &|row| Ob::new().spread(row).spread(&patch).done())?;
				Ok(receipt(vec![args.get("characterId").clone()]))
			}
			"character.clearWaypoints" => {
				self.character(args.get("characterId"))?;
				self.put_character(args.get("characterId"), &|row| Ob::new().spread(row).with("layer", Ob::new().spread(row.get("layer")).with("waypoints", a(vec![])).done()).done())?;
				Ok(receipt(vec![args.get("characterId").clone()]))
			}
			"character.remove" => {
				self.character(args.get("characterId"))?;
				let id = args.get("characterId").clone();
				self.characters.retain(|r| !same_key(r.get("id"), &id));
				Ok(receipt(vec![id]))
			}
			"motion.v4.install" => {
				let row = self.character(args.get("characterId"))?;
				let sk = rigs::skeleton_for_v(row.get("model")).map_err(JsErr::from)?;
				let encoded = args.get("raw");
				let of = if is_fin(encoded.get("scale")) { encoded.get("scale").num().unwrap() } else { 1.0 };
				let bs = local::x_body_scale(&row, local::launched().as_deref());
				if (bs - of).abs() > 1e-6 {
					return Err(refused("INVALID_ARGUMENT", format!("the take is of scale {}, the character stands {}", ns(of), ns(bs))));
				}
				if sk.is_nullish() {
					return Err(JsErr::new(format!("Cannot read properties of null (reading 'model')")));
				}
				let raw = codec::decode_raw_track_v(encoded, &sk).map_err(JsErr::from)?;
				let frames = raw.get("frameCount").clone();
				let placement = o(vec![("position", nums(&[or_n(row.get("x"), 0.0), or_n(row.get("y"), 0.0), or_n(row.get("z"), 0.0)])), ("yaw", n(or_n(row.get("rot"), 0.0)))]);
				let mut spec = Ob::new().with("schema", s("cozyclay.motion-spec.v1")).with("fps", n(24.0)).with("frames", frames.clone());
				if truthy(args.get("label")) {
					spec.set("label", args.get("label").clone());
				}
				spec.set("raw", encoded.clone());
				if truthy(args.get("lowvis")) {
					spec.set("lowvis", json_clone(args.get("lowvis")));
				}
				let prompt = if args.get("label").is_nullish() { s("v4 raw take") } else { args.get("label").clone() };
				let take = Ob::new().spread(&literal::placed_take_v(&raw, &placement, &o(vec![("spec", spec.done()), ("prompt", prompt)]))).with("frames", frames.clone()).done();
				let src = take_source::take_source_v(&take, &a(self.objects.clone()));
				let with_id = Ob::new().spread(&src).with("takeId", s(format!("take-{}-{}", self.ask_id, js_string(args.get("characterId"))))).done();
				let saved = take_source::normalize_take_source_v(&with_id).map_err(JsErr::from)?;
				if !truthy(&saved) {
					return Err(refused("INVALID_ARGUMENT", "the take does not normalize as a saved take"));
				}
				self.put_character(args.get("characterId"), &|r| Ob::new().spread(r).with("motionTake", saved.clone()).done())?;
				self.frame_count = max2(self.frame_count, to_number(&frames));
				Ok(receipt(vec![args.get("characterId").clone()]))
			}
			_ => Err(refused("UNSUPPORTED", format!("the editor action {action} is not written for the kernel's install"))),
		}
	}
	/// The page's describe answer from the scene as it is now.
	pub fn describe_now(&mut self, args: &JsVal) -> JsVal {
		let sc = &self.scene;
		let stage = Ob::new().spread(sc.get("stage")).with("characters", a(self.characters.clone())).done();
		let shot = if truthy(sc.get("shotDocument")) { Ob::new().spread(sc.get("shotDocument")).with("frameCount", n(self.frame_count)).done() } else { sc.get("shotDocument").clone() };
		let now = Ob::new().spread(sc).with("objects", a(self.objects.clone())).with("stage", stage).with("shotDocument", shot).done();
		let scenes_: Vec<JsVal> = arr(self.document.get("scenes").get("scenes")).iter().map(|x| if same_key(x.get("id"), sc.get("id")) { now.clone() } else { x.clone() }).collect();
		let who = self.who.clone();
		let mine = |row: &JsVal| row.get("model").str() == Some("x-bot-tpose") && (who.is_empty() || who.iter().any(|w| row.get("id").str() == Some(w.as_str())));
		let objects: Vec<JsVal> = if args.get("parts").bool() == Some(true) {
			self.objects
				.iter()
				.map(|row| {
					let parts = drawn_parts_of(row, self.drawn);
					if truthy(&parts) {
						if let Some(cb) = self.on_parts.as_mut() {
							cb(&js_string(row.get("id")), &parts);
						}
						Ob::new().spread(row).with("parts", parts).done()
					} else {
						row.clone()
					}
				})
				.collect()
		} else {
			self.objects.clone()
		};
		o(vec![
			("document", o(vec![("version", self.document.get("scenes").get("version").clone()), ("activeSceneId", sc.get("id").clone()), ("scenes", a(scenes_))])),
			("sceneName", or(sc.get("name"), &s("")).clone()),
			("figure", self.figure.clone()),
			("characters", a(self.characters.iter().filter(|r| mine(r)).cloned().collect())),
			("objects", a(objects)),
		])
	}
	/// The patch from the kernel's scene to this one.
	pub fn ops(&self) -> JsVal {
		let mut out = Vec::new();
		for (collection, was_rows, now_rows) in [("objects", &self.start.0, &self.objects), ("characters", &self.start.1, &self.characters)] {
			let id_of = |r: &JsVal| r.get("id").clone();
			let was_ids: Vec<JsVal> = dedup_ids(was_rows);
			let now_ids: Vec<JsVal> = dedup_ids(now_rows);
			let get = |rows: &Vec<JsVal>, id: &JsVal| rows.iter().rev().find(|r| same_key(&id_of(r), id)).cloned();
			for id in &was_ids {
				if !now_ids.iter().any(|x| same_key(x, id)) {
					out.push(o(vec![("op", s("remove")), ("in", s(collection)), ("id", id.clone())]));
				}
			}
			for id in &now_ids {
				let Some(old) = was_ids.iter().any(|x| same_key(x, id)).then(|| get(was_rows, id)).flatten() else { continue };
				let row = get(now_rows, id).unwrap();
				let mut fields = Ob::new();
				for (k, v) in entries(&row) {
					if !same_js_json(&v, old.get(&k)) {
						fields.set(&k, v);
					}
				}
				let gone: Vec<String> = keys(&old).into_iter().filter(|k| !has(&row, k)).collect();
				if !fields.0.is_empty() {
					out.push(o(vec![("op", s("set")), ("in", s(collection)), ("id", id.clone()), ("fields", fields.done())]));
				}
				if !gone.is_empty() {
					out.push(o(vec![("op", s("unset")), ("in", s(collection)), ("id", id.clone()), ("keys", strs(&gone))]));
				}
			}
			for id in &now_ids {
				if !was_ids.iter().any(|x| same_key(x, id)) {
					out.push(o(vec![("op", s("add")), ("in", s(collection)), ("record", get(now_rows, id).unwrap()), ("before", NULL)]));
				}
			}
		}
		if self.frame_count > self.start.2 {
			out.push(o(vec![("op", s("timeline")), ("frameCount", n(self.frame_count))]));
		}
		a(out)
	}
	/// The page's contact_gaps query on the scene as it is now.
	pub fn contact_gaps_now(&mut self, args: &JsVal) -> JsVal {
		let soups = drawn_soups(&self.objects, self.drawn);
		let answer = contact_gaps_with(&|id| soups.iter().find(|(k, _)| k == id).map(|(_, x)| x.clone()), args);
		if let Some(cb) = self.on_gaps.as_mut() {
			cb(args, &answer, &soups);
		}
		answer
	}
}
fn dedup_ids(rows: &[JsVal]) -> Vec<JsVal> {
	let mut out: Vec<JsVal> = Vec::new();
	for r in rows {
		let id = r.get("id").clone();
		if !out.iter().any(|x| same_key(x, &id)) {
			out.push(id);
		}
	}
	out
}
/// JSON.stringify(a) === JSON.stringify(b), undefined as undefined.
fn same_js_json(x: &JsVal, y: &JsVal) -> bool {
	match (x, y) {
		(JsVal::Undef, JsVal::Undef) => true,
		(JsVal::Undef, _) | (_, JsVal::Undef) => false,
		_ => same_json(x, y),
	}
}
impl<'d> Hub for Editor<'d> {
	fn describe(&mut self, args: &JsVal) -> Result<JsVal, JsErr> {
		Ok(self.describe_now(args))
	}
	fn contact_gaps(&mut self, args: &JsVal) -> Result<JsVal, JsErr> {
		Ok(self.contact_gaps_now(args))
	}
	fn invoke(&mut self, action: &str, args: &JsVal) -> Result<JsVal, JsErr> {
		self.invoke_action(action, args)
	}
}
/// `kernelEditor({ document, ask, figure })` (async in the JS; the editor is Editor::new).
pub fn kernel_editor(arg0: &JsVal) -> Res<JsVal> {
	Err(thrown("kernelEditor answers an editor: call Editor::new"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![]
}
