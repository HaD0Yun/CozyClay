//! The JS original's records of a frame (PORT-PICTURE.md, "The oracle"): what `tools/oracle/picture/run-js.mjs`
//! wrote for one capture, `<run>/<doc>/<name>.scene.json` with its arrays in `<run>/blobs/<sha256>.bin`.
//!
//! A capture holds every render call the page made to draw that frame (`calls`), the scene as three.js was about to
//! draw it at the first scene call (`dumps[0]`, whole), what the later scene calls changed (`dumps[1..]`: the finish's
//! prepass and mark passes), and for traced documents each call's target read back. Map file: lanes read it, never
//! change it (a field a lane needs and this file lacks is read from the raw `Value`, `Rec::raw`).
//!
//! Numbers are as JSON gave them (f64). Matrices are column-major, as three.js `elements`. Colours are three's
//! working (linear) values.
use cc_doc::json::{self, Value};
use std::path::{Path, PathBuf};

pub type M4 = [f64; 16];

/// A typed array kept once by content: `<run>/blobs/<hash>.bin`, `array` the JS constructor name
/// (`Float32Array`, `Uint16Array`, `Uint8Array`, `Uint32Array`, ...), `length` its element count.
#[derive(Debug, Clone, PartialEq)]
pub struct Blob {
	pub hash: String,
	pub array: String,
	pub length: usize,
}

impl Blob {
	pub fn from(v: &Value) -> Option<Blob> {
		Some(Blob { hash: v.get("blob")?.as_str()?.to_string(), array: v.get("array")?.as_str()?.to_string(), length: v.get("length")?.as_f64()? as usize })
	}
	pub fn bytes(&self, run: &Path) -> std::io::Result<Vec<u8>> {
		std::fs::read(run.join("blobs").join(format!("{}.bin", self.hash)))
	}
	/// The elements as f64 whatever the array type (half floats widened as three's `fromHalfFloat`).
	pub fn values(&self, run: &Path) -> std::io::Result<Vec<f64>> {
		let b = self.bytes(run)?;
		let le = |i: usize, n: usize| -> &[u8] { &b[i * n..i * n + n] };
		Ok(match self.array.as_str() {
			"Float32Array" => (0..b.len() / 4).map(|i| f32::from_le_bytes(le(i, 4).try_into().unwrap()) as f64).collect(),
			"Float64Array" => (0..b.len() / 8).map(|i| f64::from_le_bytes(le(i, 8).try_into().unwrap())).collect(),
			"Uint32Array" => (0..b.len() / 4).map(|i| u32::from_le_bytes(le(i, 4).try_into().unwrap()) as f64).collect(),
			"Int32Array" => (0..b.len() / 4).map(|i| i32::from_le_bytes(le(i, 4).try_into().unwrap()) as f64).collect(),
			"Uint16Array" => (0..b.len() / 2).map(|i| u16::from_le_bytes(le(i, 2).try_into().unwrap()) as f64).collect(),
			"Int16Array" => (0..b.len() / 2).map(|i| i16::from_le_bytes(le(i, 2).try_into().unwrap()) as f64).collect(),
			"Int8Array" => b.iter().map(|&x| x as i8 as f64).collect(),
			_ => b.iter().map(|&x| x as f64).collect(),
		})
	}
}

/// IEEE half float to f64 (three's `DataUtils.fromHalfFloat`).
pub fn half_to_f64(h: u16) -> f64 {
	let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
	let e = ((h >> 10) & 0x1f) as i32;
	let m = (h & 0x3ff) as f64;
	if e == 0 {
		s * m * 2f64.powi(-24)
	} else if e == 31 {
		if m == 0.0 {
			s * f64::INFINITY
		} else {
			f64::NAN
		}
	} else {
		s * (1.0 + m / 1024.0) * 2f64.powi(e - 15)
	}
}

/// A record kept as its JSON, with typed getters for the common fields.
#[derive(Debug, Clone)]
pub struct Rec {
	pub raw: Value,
}

impl Rec {
	pub fn num(&self, key: &str) -> Option<f64> {
		self.raw.get(key).and_then(Value::as_f64)
	}
	pub fn str(&self, key: &str) -> Option<&str> {
		self.raw.get(key).and_then(Value::as_str)
	}
	pub fn bool(&self, key: &str) -> Option<bool> {
		self.raw.get(key).and_then(Value::as_bool)
	}
	pub fn get(&self, key: &str) -> Option<&Value> {
		self.raw.get(key)
	}
}

pub fn nums(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}
pub fn m4(v: Option<&Value>) -> M4 {
	let n = nums(v);
	let mut m = [0.0; 16];
	for (i, x) in n.iter().take(16).enumerate() {
		m[i] = *x;
	}
	m
}

/// A texture as the page held it: sampler state, transform and its texels (`image.data` / `image.rgba8` / `image.f32`).
#[derive(Debug, Clone)]
pub struct TextureRec {
	pub uuid: String,
	/// three's constructor name: `Texture`, `DataTexture`, `CanvasTexture`, `CubeTexture`, ...
	pub class: String,
	pub rec: Rec,
}

impl TextureRec {
	pub fn from(v: &Value) -> TextureRec {
		TextureRec { uuid: v.get("uuid").and_then(Value::as_str).unwrap_or("").into(), class: v.get("class").and_then(Value::as_str).unwrap_or("").into(), rec: Rec { raw: v.clone() } }
	}
	/// The texels: (width, height, blob) of `image.data`, `image.rgba8` or `image.f32` (rows top down unless the
	/// image says `rowsBottomUp`).
	pub fn texels(&self) -> Option<(u32, u32, Blob)> {
		let img = self.rec.get("image")?;
		let w = img.get("width")?.as_f64()? as u32;
		let h = img.get("height")?.as_f64()? as u32;
		let b = ["data", "rgba8", "f32"].iter().find_map(|k| img.get(k).and_then(Blob::from))?;
		Some((w, h, b))
	}
}

/// One material: three's `type` and its own properties as the page held them (`props`: colour as `{color:[r,g,b]}`,
/// vectors as `{vec:[..]}`, textures as `{texture:{..}}`), the defines the finish's surface look sets, userData, and for
/// a `ShaderMaterial` its uniforms and program text.
#[derive(Debug, Clone)]
pub struct MaterialRec {
	pub uuid: String,
	pub id: u32,
	pub kind: String,
	pub rec: Rec,
}

impl MaterialRec {
	pub fn from(v: &Value) -> MaterialRec {
		MaterialRec {
			uuid: v.get("uuid").and_then(Value::as_str).unwrap_or("").into(),
			id: v.get("id").and_then(Value::as_f64).unwrap_or(0.0) as u32,
			kind: v.get("type").and_then(Value::as_str).unwrap_or("").into(),
			rec: Rec { raw: v.clone() },
		}
	}
	pub fn prop(&self, key: &str) -> Option<&Value> {
		self.rec.raw.path(&["props", key])
	}
	pub fn num(&self, key: &str) -> Option<f64> {
		self.prop(key).and_then(Value::as_f64)
	}
	pub fn bool(&self, key: &str) -> Option<bool> {
		self.prop(key).and_then(Value::as_bool)
	}
	pub fn color(&self, key: &str) -> Option<[f64; 3]> {
		let c = nums(self.prop(key)?.get("color"));
		(c.len() == 3).then(|| [c[0], c[1], c[2]])
	}
	pub fn texture(&self, key: &str) -> Option<TextureRec> {
		self.prop(key)?.get("texture").map(TextureRec::from)
	}
	pub fn define(&self, key: &str) -> Option<&Value> {
		self.rec.raw.path(&["defines", key])
	}
	pub fn uniform(&self, key: &str) -> Option<&Value> {
		self.rec.raw.path(&["uniforms", key])
	}
}

/// One geometry: attributes by name (`position`, `normal`, `uv`, `color`, `skinIndex`, `skinWeight`, ...), the index,
/// material groups `(start, count, material index)` (`count` u32::MAX: to the end) and the draw range (`count` -1: all).
#[derive(Debug, Clone)]
pub struct GeometryRec {
	pub uuid: String,
	pub attributes: Vec<(String, Attribute)>,
	pub index: Option<Blob>,
	pub groups: Vec<(u32, u32, u32)>,
	pub draw_range: (i64, i64),
}

#[derive(Debug, Clone)]
pub struct Attribute {
	pub item_size: u32,
	pub normalized: bool,
	pub count: u32,
	pub instanced: bool,
	pub data: Blob,
}

impl GeometryRec {
	pub fn from(v: &Value) -> GeometryRec {
		let attributes = v
			.get("attributes")
			.and_then(Value::as_obj)
			.map(|o| {
				o.iter()
					.filter_map(|(k, a)| {
						Some((
							k.clone(),
							Attribute {
								item_size: a.get("itemSize")?.as_f64()? as u32,
								normalized: a.get("normalized").and_then(Value::as_bool).unwrap_or(false),
								count: a.get("count")?.as_f64()? as u32,
								instanced: a.get("instanced").and_then(Value::as_bool).unwrap_or(false),
								data: Blob::from(a.get("data")?)?,
							},
						))
					})
					.collect()
			})
			.unwrap_or_default();
		// a group's count of Infinity (to the end) comes as null: u32::MAX
		let at = |x: &Value, i: usize, none: f64| x.as_arr().and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(none);
		let groups = v.get("groups").and_then(Value::as_arr).map(|g| g.iter().map(|x| (at(x, 0, 0.0) as u32, at(x, 1, u32::MAX as f64) as u32, at(x, 2, 0.0) as u32)).collect()).unwrap_or_default();
		let dr = nums(v.get("drawRange"));
		GeometryRec { uuid: v.get("uuid").and_then(Value::as_str).unwrap_or("").into(), attributes, index: v.get("index").and_then(Blob::from), groups, draw_range: (dr.first().copied().unwrap_or(0.0) as i64, dr.get(1).copied().unwrap_or(-1.0) as i64) }
	}
	pub fn attribute(&self, name: &str) -> Option<&Attribute> {
		self.attributes.iter().find(|(k, _)| k == name).map(|(_, a)| a)
	}
}

/// Whose a node is: the scene object (`userData.sceneObjectId`) or character (`userData.characterPick`) of its
/// nearest tagged ancestor, or nothing (the stage, the sky, helpers).
#[derive(Debug, Clone, PartialEq)]
pub enum Owner {
	None,
	Object(String),
	Character(Value),
}

/// One node of the scene graph in traversal order (three's `traverse`): its three `type`, world matrix, flags, and
/// for a drawn node (`shown`: it and every ancestor visible) its geometry and materials by uuid.
#[derive(Debug, Clone)]
pub struct Node {
	pub id: u32,
	pub kind: String,
	pub parent: Option<u32>,
	pub visible: bool,
	pub shown: bool,
	pub layers: u32,
	pub matrix_world: M4,
	pub render_order: f64,
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	pub frustum_culled: bool,
	pub owner: Owner,
	pub geometry: Option<String>,
	pub materials: Vec<String>,
	/// light fields (`color`, `intensity`, `groundColor`, `distance`, `decay`, `angle`, `penumbra`, `target`, `shadow`)
	pub light: Option<Rec>,
	/// skinned mesh: bindMode, bindMatrix, bindMatrixInverse, bones (node ids), boneMatrices (blob)
	pub skin: Option<Rec>,
	pub rec: Rec,
}

impl Node {
	pub fn from(v: &Value) -> Node {
		let owner = match v.get("owner") {
			Some(o) if o.get("object").is_some() => Owner::Object(match o.get("object").unwrap() { Value::Str(s) => s.clone(), x => x.to_json() }),
			Some(o) if o.get("character").is_some() => Owner::Character(o.get("character").unwrap().clone()),
			_ => Owner::None,
		};
		let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
		Node {
			id: v.get("id").and_then(Value::as_f64).unwrap_or(0.0) as u32,
			kind: v.get("type").and_then(Value::as_str).unwrap_or("").into(),
			parent: v.get("parent").and_then(Value::as_f64).map(|x| x as u32),
			visible: b("visible"),
			shown: b("shown"),
			layers: v.get("layers").and_then(Value::as_f64).unwrap_or(1.0) as u32,
			matrix_world: m4(v.get("matrixWorld")),
			render_order: v.get("renderOrder").and_then(Value::as_f64).unwrap_or(0.0),
			cast_shadow: b("castShadow"),
			receive_shadow: b("receiveShadow"),
			frustum_culled: b("frustumCulled"),
			owner,
			geometry: v.get("geometry").and_then(Value::as_str).map(String::from),
			materials: v.get("materials").and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default(),
			light: v.get("light").map(|l| Rec { raw: l.clone() }),
			skin: v.get("skin").map(|s| Rec { raw: s.clone() }),
			rec: Rec { raw: v.clone() },
		}
	}
	pub fn is_drawable(&self) -> bool {
		self.geometry.is_some()
	}
}

/// The scene as three was about to draw it (the first scene call of a capture).
#[derive(Debug, Clone)]
pub struct Dump {
	/// camera: type, matrixWorld, matrixWorldInverse, projectionMatrix, fov, aspect, near, far, zoom, view, layers
	pub camera: Rec,
	/// scene: background, environment, fog, overrideMaterial, finishLook, stageCapture, backgroundIntensity, ...
	pub scene: Rec,
	/// renderer: toneMapping, toneMappingExposure, outputColorSpace, shadowMap {enabled,type}, clearColor, clearAlpha, ...
	pub renderer: Rec,
	/// the target drawn into: width, height, samples, type, colorSpace, xr (three's isXRRenderTarget)
	pub target: Option<Rec>,
	pub nodes: Vec<Node>,
	/// after the call: per light id its shadow matrix, projection and view (`after.shadows`)
	pub after: Option<Rec>,
}

/// A later scene call of the same capture: what it draws differently (nodes as `(id, shown, layers)`).
#[derive(Debug, Clone)]
pub struct PassDump {
	pub camera_layers: u32,
	pub override_material: Option<MaterialRec>,
	pub shown: Vec<(u32, bool, u32)>,
	pub rec: Rec,
}

/// A render call: its target, the override material's type, the camera layers, which dump it made, a full-screen
/// quad's material, and for a traced capture the target read back (`read`) and its depth (`read_depth`).
#[derive(Debug, Clone)]
pub struct Call {
	pub index: u32,
	pub is_scene: bool,
	pub target: Option<Rec>,
	pub override_kind: Option<String>,
	pub dump: Option<usize>,
	pub material: Option<MaterialRec>,
	pub read: Option<ReadBack>,
	pub read_depth: Option<ReadBack>,
	pub rec: Rec,
}

/// A target's pixels: rows bottom up (GL order), RGBA, of the target's type (Uint8Array, Uint16Array half floats,
/// Float32Array).
#[derive(Debug, Clone)]
pub struct ReadBack {
	pub width: u32,
	pub height: u32,
	pub pixels: Blob,
}

impl ReadBack {
	fn from(v: &Value) -> Option<ReadBack> {
		Some(ReadBack { width: v.get("width")?.as_f64()? as u32, height: v.get("height")?.as_f64()? as u32, pixels: Blob::from(v.get("pixels")?)? })
	}
}

/// One capture: a frame of a document drawn in one finish look (`toon`, `plain`, `off`) or one data pass
/// (`depth`, `normal`), and the reference picture beside it (`png`).
#[derive(Debug, Clone)]
pub struct Capture {
	pub run: PathBuf,
	pub doc: String,
	pub name: String,
	pub frame: u32,
	pub finish: Option<String>,
	pub pass: Option<String>,
	/// the figure look the Studio was launched with
	pub look: String,
	pub calls: Vec<Call>,
	pub dump: Option<Dump>,
	pub passes: Vec<PassDump>,
	pub geometries: Vec<(String, GeometryRec)>,
	pub materials: Vec<(String, MaterialRec)>,
	pub png: PathBuf,
}

impl Capture {
	pub fn load(run: &Path, doc: &str, name: &str) -> Result<Capture, String> {
		let path = run.join(doc).join(format!("{name}.scene.json"));
		let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
		let v = json::parse(&text).map_err(|e| format!("{}: {}", path.display(), e.message))?;
		let calls = v
			.get("calls")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.map(|c| Call {
				index: c.get("call").and_then(Value::as_f64).unwrap_or(0.0) as u32,
				is_scene: c.get("isScene").and_then(Value::as_bool).unwrap_or(false),
				target: c.get("target").filter(|t| !t.is_null()).map(|t| Rec { raw: t.clone() }),
				override_kind: c.get("override").and_then(Value::as_str).map(String::from),
				dump: c.get("dump").and_then(Value::as_f64).map(|x| x as usize),
				material: c.get("material").map(MaterialRec::from),
				read: c.get("read").and_then(ReadBack::from),
				read_depth: c.get("readDepth").and_then(ReadBack::from),
				rec: Rec { raw: c.clone() },
			})
			.collect();
		let dumps = v.get("dumps").and_then(Value::as_arr).unwrap_or(&[]);
		let dump = dumps.first().map(|d| Dump {
			camera: Rec { raw: d.get("camera").cloned().unwrap_or(Value::Null) },
			scene: Rec { raw: d.get("scene").cloned().unwrap_or(Value::Null) },
			renderer: Rec { raw: d.get("renderer").cloned().unwrap_or(Value::Null) },
			target: d.get("target").filter(|t| !t.is_null()).map(|t| Rec { raw: t.clone() }),
			nodes: d.get("nodes").and_then(Value::as_arr).unwrap_or(&[]).iter().map(Node::from).collect(),
			after: d.get("after").map(|a| Rec { raw: a.clone() }),
		});
		let passes = dumps
			.iter()
			.skip(1)
			.map(|d| PassDump {
				camera_layers: d.get("cameraLayers").and_then(Value::as_f64).unwrap_or(0.0) as u32,
				override_material: d.get("override").filter(|o| !o.is_null()).map(MaterialRec::from),
				shown: d.get("nodes").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|n| { let x = nums(Some(n)); (x[0] as u32, x[1] != 0.0, x[2] as u32) }).collect(),
				rec: Rec { raw: d.clone() },
			})
			.collect();
		let map = |key: &str| v.get(key).and_then(Value::as_obj).map(|o| o.to_vec()).unwrap_or_default();
		Ok(Capture {
			run: run.to_path_buf(),
			doc: doc.into(),
			name: name.into(),
			frame: v.get("frame").and_then(Value::as_f64).unwrap_or(0.0) as u32,
			finish: v.get("finish").and_then(Value::as_str).map(String::from),
			pass: v.get("pass").and_then(Value::as_str).map(String::from),
			look: v.get("look").and_then(Value::as_str).unwrap_or("").into(),
			calls,
			dump,
			passes,
			geometries: map("geometries").iter().map(|(k, g)| (k.clone(), GeometryRec::from(g))).collect(),
			materials: map("materials").iter().map(|(k, m)| (k.clone(), MaterialRec::from(m))).collect(),
			png: run.join(doc).join(format!("{name}.png")),
		})
	}
	pub fn geometry(&self, uuid: &str) -> Option<&GeometryRec> {
		self.geometries.iter().find(|(k, _)| k == uuid).map(|(_, g)| g)
	}
	pub fn material(&self, uuid: &str) -> Option<&MaterialRec> {
		self.materials.iter().find(|(k, _)| k == uuid).map(|(_, m)| m)
	}
	/// The document the capture drew (the corpus's masked project file), parsed.
	pub fn document(&self, corpus: &Path) -> Result<Value, String> {
		let p = corpus.join("docs").join(format!("{}.json", self.doc));
		let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
		json::parse(&text).map_err(|e| e.message)
	}
}

/// Every capture of a run, in a fixed order: `(doc, name)` for each `<doc>/<name>.scene.json`.
pub fn captures(run: &Path) -> Vec<(String, String)> {
	let mut out = Vec::new();
	let Ok(docs) = std::fs::read_dir(run) else { return out };
	for d in docs.flatten() {
		if !d.path().is_dir() || d.file_name() == "blobs" {
			continue;
		}
		let doc = d.file_name().to_string_lossy().to_string();
		for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
			let n = f.file_name().to_string_lossy().to_string();
			if let Some(name) = n.strip_suffix(".scene.json") {
				out.push((doc.clone(), name.to_string()));
			}
		}
	}
	out.sort();
	out
}

/// The active scene of a project document (`scenes.activeSceneId`, else the first).
pub fn active_scene(doc: &Value) -> Option<&Value> {
	let all = doc.path(&["scenes", "scenes"])?.as_arr()?;
	let active = doc.path(&["scenes", "activeSceneId"]).and_then(Value::as_str);
	all.iter().find(|s| s.get("id").and_then(Value::as_str) == active).or_else(|| all.first())
}
