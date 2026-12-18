//! The finish's surface layer: the toon light steps and the plain look.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-finish-surface.js 165 (the chunk patch: COZY_BANDS, lamp stock, shadow cut, noise off, glass, fill; applySurfaceLook)`
//!
//! Measured by: the defines of every material in the dumps (materials[*].defines), and pictures.
//!
//! The JS patches three's shader chunks once and switches the patch per material by defines. Here the defines of a
//! material are [`surface_of`]; the lit program (lit.rs) reads them from the material params `p11..p13`
//! ([`SurfaceSet::params`]); the patched pieces of the chunks are [`WGSL`], called by lit.rs where three's chunks
//! have them. The shadow chunk's patch (cut, noise off, kernel 1..2 texels) lives in the shadow lookup
//! (picture-light's `shadow::WGSL`), which lit.rs calls with the bands flag.
use crate::measure::CaseResult;
use crate::trace::MaterialRec;
use cc_doc::json::Value;

/// What `applySurfaceLook(scene, surface)` sets on one material: its defines (name, the JS string value, "" for a
/// flag) in the JS order, the `userData.cozySurface` stamp, and the glass pane's state as uniforms (`transmission`,
/// `transparent`, `opacity`, `depthWrite`, each one number) when the look turns a pane plain or gives it back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceSet {
	pub defines: Vec<(String, String)>,
	pub stamp: String,
	pub uniforms: Vec<(String, Vec<f64>)>,
}

/// stage-finish-surface.js SURFACE_KEYS.
pub const SURFACE_KEYS: [&str; 9] = ["COZY_PLAIN", "COZY_BANDS", "COZY_BANDS_LEVEL", "COZY_FILL", "COZY_POOL", "COZY_POOL_AT", "COZY_POOL_SOFT", "COZY_REACH", "COZY_LAMP_STOCK"];
/// dualview.jsx POSER_LAYER and GIZMO_LAYER: editor furniture that never takes the look.
pub const POSER_LAYER: u32 = 4;
pub const GIZMO_LAYER: u32 = 5;

/// `glsl(value)`: an integer as "N.0", else JS's `String(value)`.
pub fn glsl(value: f64) -> String {
	if value.fract() == 0.0 && value.is_finite() {
		format!("{}.0", value as i64)
	} else {
		cc_doc::json::fmt_number(value)
	}
}

fn num(v: Option<&Value>) -> Option<f64> {
	v.and_then(Value::as_f64)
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

/// A material's own (`material.userData`): surfaceFill and surfaceLampStock.
#[derive(Debug, Clone, Copy, Default)]
pub struct Own {
	pub surface_fill: Option<f64>,
	pub surface_lamp_stock: bool,
}

/// `surfaceDefines(surface, own)`, in the JS key order.
pub fn surface_defines(surface: Option<&Value>, own: Own) -> Vec<(String, String)> {
	let Some(s) = surface.filter(|s| !s.is_null()) else { return vec![] };
	if truthy(s.get("plain")) {
		return vec![("COZY_PLAIN".into(), String::new())];
	}
	let Some(b) = s.get("bands").filter(|b| truthy(Some(b))) else { return vec![] };
	let g = |k: &str| num(b.get(k)).map(glsl).unwrap_or_else(|| "undefined".into());
	let mut d = vec![
		("COZY_BANDS".to_string(), String::new()),
		("COZY_BANDS_LEVEL".into(), g("level")),
		("COZY_FILL".into(), own.surface_fill.map(glsl).unwrap_or_else(|| g("fill"))),
		("COZY_POOL".into(), g("pool")),
		("COZY_POOL_AT".into(), g("poolAt")),
		("COZY_POOL_SOFT".into(), g("poolSoft")),
		("COZY_REACH".into(), g("reach")),
	];
	if own.surface_lamp_stock {
		d.push(("COZY_LAMP_STOCK".into(), String::new()));
	}
	d
}

/// `JSON.stringify(defines)`.
pub fn stamp_of(defines: &[(String, String)]) -> String {
	Value::Obj(defines.iter().map(|(k, v)| (k.clone(), Value::Str(v.clone()))).collect()).to_json()
}

/// The surface look's numbers as the lit program reads them (`material.p[11..13]`): p11 bands (0/1), level, fill
/// gain (COZY_FILL_GAIN: the fill under the bands, else 1), pool; p12 poolAt, poolSoft, reach, lamp stock (0/1); p13
/// plain (0/1).
impl SurfaceSet {
	pub fn params(&self) -> [[f32; 4]; 3] {
		let get = |k: &str| self.defines.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
		let f = |k: &str| get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
		let bands = get("COZY_BANDS").is_some();
		[
			[bands as u8 as f32, f("COZY_BANDS_LEVEL"), if bands { f("COZY_FILL") } else { 1.0 }, f("COZY_POOL")],
			[f("COZY_POOL_AT"), f("COZY_POOL_SOFT"), f("COZY_REACH"), get("COZY_LAMP_STOCK").is_some() as u8 as f32],
			[get("COZY_PLAIN").is_some() as u8 as f32, 0.0, 0.0, 0.0],
		]
	}
}

/// The material's state before the look touched it: its own transmission (or the one the pane keeps in
/// `userData.cozyGlass`), and the pane's kept state.
fn glass_before(material: &MaterialRec) -> (f64, Option<Value>) {
	let kept = material.rec.raw.path(&["userData", "cozyGlass"]).filter(|g| !g.is_null()).cloned();
	let t = kept.as_ref().and_then(|g| num(g.get("transmission"))).or_else(|| material.num("transmission")).unwrap_or(0.0);
	(t, kept)
}

/// `surface`: the finish look's `surface` (FINISH_LOOKS.toon.surface, .plain.surface) as JSON; None: the look off.
/// The material is read as it was before this call (its userData, and a pane's kept state in `cozyGlass`).
pub fn surface_of(material: &MaterialRec, surface: Option<&cc_doc::json::Value>) -> SurfaceSet {
	let surface = surface.filter(|s| !s.is_null());
	let ud = material.rec.raw.get("userData");
	let bands = surface.is_some_and(|s| truthy(s.get("bands")));
	let plain = surface.is_some_and(|s| truthy(s.get("plain")));
	let has_own = bands && (ud.and_then(|u| u.get("surfaceFill")).is_some() || truthy(ud.and_then(|u| u.get("surfaceLampStock"))));
	let own = if has_own { Own { surface_fill: num(ud.and_then(|u| u.get("surfaceFill"))), surface_lamp_stock: truthy(ud.and_then(|u| u.get("surfaceLampStock"))) } } else { Own::default() };
	let defines = surface_defines(surface, own);
	let stamp = stamp_of(&defines);
	let mut uniforms = vec![];
	let (transmission, kept) = glass_before(material);
	if (bands || plain) && transmission > 0.0 {
		uniforms = vec![("transmission".into(), vec![0.0]), ("transparent".into(), vec![1.0]), ("opacity".into(), vec![crate::material_look::GLASS_PANE_OPACITY]), ("depthWrite".into(), vec![0.0])];
	} else if !bands && !plain {
		if let Some(g) = kept {
			let b = |k: &str| match g.get(k) {
				Some(Value::Bool(x)) => *x as u8 as f64,
				other => num(other).unwrap_or(0.0),
			};
			uniforms = vec![("transmission".into(), vec![b("transmission")]), ("transparent".into(), vec![b("transparent")]), ("opacity".into(), vec![b("opacity")]), ("depthWrite".into(), vec![b("depthWrite")])];
		}
	}
	SurfaceSet { defines, stamp, uniforms }
}

/// The patched pieces of three's chunks (stage-finish-surface.js), as functions lit.rs calls where the chunk has
/// them. `s0 = material.p[11]`, `s1 = material.p[12]`, `s2 = material.p[13]` ([`SurfaceSet::params`]).
pub const WGSL: &str = r#"
struct CozySurface {
	bands: bool,
	level: f32,
	// COZY_FILL_GAIN: COZY_FILL under the bands, else 1.0
	fill_gain: f32,
	pool: f32,
	pool_at: f32,
	pool_soft: f32,
	reach: f32,
	lamp_stock: bool,
	plain: bool,
}
fn cozy_surface() -> CozySurface {
	let s0 = material.p[11];
	let s1 = material.p[12];
	let s2 = material.p[13];
	var s: CozySurface;
	s.bands = s0.x > 0.5;
	s.level = s0.y;
	s.fill_gain = select(1.0, s0.z, s.bands);
	s.pool = s0.w;
	s.pool_at = s1.x;
	s.pool_soft = s1.y;
	s.reach = s1.z;
	s.lamp_stock = s1.w > 0.5;
	s.plain = s2.x > 0.5;
	return s;
}
// DIRECT_BANDS: one light step per light with a direction; a directional light with none lights every face alike at
// half the step; a material keeping the stock lamp keeps a lamp's stock step (cozyStockLamp)
fn cozy_direct_dot_nl(s: CozySurface, dot_nl_stock: f32, direction: vec3<f32>, stock_lamp: bool) -> f32 {
	var dot_nl = dot_nl_stock;
	if (s.bands && !stock_lamp) {
		dot_nl = s.level * select(smoothstep(0.02, 0.05, dot_nl), 0.5, dot(direction, direction) < 0.5);
	}
	return dot_nl;
}
// FALLOFF_BANDS: a lamp's flat pool (not under COZY_LAMP_STOCK)
fn cozy_distance_falloff(s: CozySurface, distance_falloff: f32, light_distance: f32, cutoff_distance: f32, decay_exponent: f32) -> f32 {
	var f = distance_falloff;
	if (s.bands && !s.lamp_stock) {
		let rim = s.pool * select(s.reach, cutoff_distance, cutoff_distance > 0.0);
		let level = 1.0 / pow(s.pool_at * rim, decay_exponent);
		f = max((1.0 - smoothstep((1.0 - s.pool_soft) * rim, rim, light_distance)) * level, min(f, level));
	}
	return f;
}
// HEMI_BANDS: three flat values (up, sideways, down)
fn cozy_hemi_weight(s: CozySurface, dot_nl: f32) -> f32 {
	var w = 0.5 * dot_nl + 0.5;
	if (s.bands) {
		w = 0.5 * smoothstep(-0.52, -0.48, dot_nl) + 0.5 * smoothstep(0.48, 0.52, dot_nl);
	}
	return w;
}
"#;

// ---------------------------------------------------------------------------------------------------------------
// The check

/// Every lit material (MeshStandardMaterial and MeshPhysicalMaterial) of the first dump of every capture that a node
/// off the editor layers draws: its surface defines and stamp against what [`surface_of`] gives for the capture's
/// finish look, and a glass pane's state. The material record is the state after the look; the state before it is
/// read back from what the look keeps (`cozyGlass`), and its own fill from userData, as the JS reads them.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	let mut out = vec![];
	for (doc, name) in inputs.captures() {
		let case = format!("{doc}/{name}");
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let Some(dump) = cap.dump.as_ref() else { continue };
		let look = dump.scene.get("finishLook").filter(|f| !f.is_null());
		let surface = look.and_then(|l| l.get("surface"));
		let ui = |layers: u32| layers & (1 << GIZMO_LAYER) != 0 || layers & (1 << POSER_LAYER) != 0;
		// pose-fade.js applyPoseFade runs on every render after the look: an object with its own opacity draws its
		// materials at that opacity (transparent, no depth write), a glass pane too
		let document = cap.document(inputs.corpus()).ok();
		let objects: Vec<Value> = document.as_ref().and_then(crate::trace::active_scene).and_then(|s| s.get("objects")).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
		let own_opacity = |owner: &crate::trace::Owner| -> Option<f64> {
			let crate::trace::Owner::Object(id) = owner else { return None };
			objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str())).and_then(|o| num(o.get("opacity"))).filter(|o| *o < 1.0)
		};
		let mut used: Vec<(&str, Option<f64>)> = vec![];
		for n in &dump.nodes {
			if !n.kind.contains("Mesh") || ui(n.layers) {
				continue;
			}
			for m in &n.materials {
				if !used.iter().any(|(u, _)| *u == m.as_str()) {
					used.push((m, own_opacity(&n.owner)));
				}
			}
		}
		let (mut checked, mut first) = (0u32, None::<String>);
		for (uuid, own) in used {
			let Some(mat) = cap.material(uuid) else { continue };
			if !matches!(mat.kind.as_str(), "MeshStandardMaterial" | "MeshPhysicalMaterial") {
				continue;
			}
			checked += 1;
			let set = surface_of(mat, surface);
			let have: Vec<(String, String)> = mat.rec.raw.get("defines").and_then(Value::as_obj).unwrap_or(&[]).iter().filter(|(k, _)| SURFACE_KEYS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_json()))).collect();
			let mut why = None;
			if have != set.defines {
				why = Some(format!("defines: js {have:?}, port {:?}", set.defines));
			} else {
				let stamp = mat.rec.raw.path(&["userData", "cozySurface"]).and_then(Value::as_str).unwrap_or("{}");
				if stamp != set.stamp {
					why = Some(format!("cozySurface: js {stamp}, port {}", set.stamp));
				}
			}
			if why.is_none() {
				for (k, v) in &set.uniforms {
					if k == "transmission" {
						continue; // an accessor three keeps out of the record
					}
					let want = if k == "opacity" { own.unwrap_or(v[0]) } else { v[0] };
					let got = match mat.prop(k) {
						Some(Value::Bool(b)) => Some(*b as u8 as f64),
						other => other.and_then(Value::as_f64),
					};
					if !got.is_some_and(|g| crate::measure::same_num(g, want)) {
						why = Some(format!("{k}: js {got:?}, port {want}"));
						break;
					}
				}
			}
			if let Some(w) = why {
				first.get_or_insert(format!("{} ({}): {w}", mat.uuid, mat.kind));
			}
		}
		if checked == 0 {
			continue;
		}
		let case = format!("{case} ({checked} lit materials)");
		out.push(match first {
			None => CaseResult::same(case),
			Some(w) => CaseResult::differs(case, w),
		});
	}
	out
}
