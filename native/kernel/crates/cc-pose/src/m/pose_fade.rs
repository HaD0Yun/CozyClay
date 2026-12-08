//! Port of `src/pose-fade.js` (88 lines at 7ce50923), lane pose-ghosts: Pose mode's working fade of the other objects
//! (their materials drawn see-through, the objects unpickable), the stored fade level, the authored opacity a scene
//! report reads, and the lift for image captures.
//!
//! The JS keeps the original material fields and the saved raycast methods in WeakMaps keyed by material and mesh;
//! here `PoseFade` holds them keyed by the caller's material and node ids.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use std::collections::HashMap;

pub const POSE_FADE_DEFAULT: f64 = 0.2;
pub const POSE_FADE_STORAGE_KEY: &str = "cozyclay.poseObjectOpacity";

/// JS `Number(text)` of a stored string: trimmed; empty is 0; decimal, `Infinity`, or `0x`/`0o`/`0b` integers;
/// anything else NaN.
pub fn js_number(text: &str) -> f64 {
	// StrWhiteSpaceChar: Unicode White_Space but U+0085, plus U+FEFF
	let s = text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}');
	if s.is_empty() {
		return 0.0;
	}
	for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
		if let Some(d) = s.strip_prefix(prefix) {
			return if !d.is_empty() && d.chars().all(|c| c.is_digit(radix)) { d.chars().fold(0.0, |a, c| a * radix as f64 + c.to_digit(radix).unwrap() as f64) } else { f64::NAN };
		}
	}
	let body = s.strip_prefix(['+', '-']).unwrap_or(s);
	if body == "Infinity" {
		return if s.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
	}
	// a JS numeric literal: digits, one dot, an exponent; Rust's parser also takes "inf", "nan" and the like
	let ok = !body.is_empty() && body.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')) && body.chars().any(|c| c.is_ascii_digit());
	if !ok {
		return f64::NAN;
	}
	s.parse::<f64>().unwrap_or(f64::NAN)
}

/// `readPoseFadeOpacity` typed: the stored text (None: nothing stored, or no storage) as a fade level in 0..1, the
/// default when absent or not a finite number.
pub fn read_fade_opacity(stored: Option<&str>) -> f64 {
	let Some(text) = stored else { return POSE_FADE_DEFAULT };
	let value = js_number(text);
	if !value.is_finite() {
		POSE_FADE_DEFAULT
	} else {
		// Math.min(1, Math.max(0, value)): -0 reads as 0
		if value <= 0.0 {
			0.0
		} else {
			value.min(1.0)
		}
	}
}

/// `readPoseFadeOpacity` (pose-fade.js). The storage is the page's: a traced call with none given read the page's
/// localStorage, which the trace does not record; an object with `getItem` is not readable here either. Both read
/// as nothing stored.
pub fn read_pose_fade_opacity(storage: &TVal) -> f64 {
	match storage {
		TVal::Str(s) => read_fade_opacity(Some(s)),
		_ => read_fade_opacity(None),
	}
}

/// `writePoseFadeOpacity` typed: the key and the text to store (`String(value)`).
pub fn fade_storage_entry(value: f64) -> (&'static str, String) {
	(POSE_FADE_STORAGE_KEY, super::pose_gizmo::js_string(value))
}

/// `writePoseFadeOpacity` (pose-fade.js): the page stores the entry; answers undefined.
pub fn write_pose_fade_opacity(value: &TVal, _storage: &TVal) -> TVal {
	let _ = fade_storage_entry(value.num());
	TVal::Undef
}

/// The fields of a material the fade changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeFields {
	pub transparent: bool,
	pub opacity: f64,
	pub depth_write: bool,
}

/// A material as the fade sees it: an id (the same id for a material shared by several meshes), its fields, and
/// `needsUpdate` (set when a field changed: the draw recompiles it).
#[derive(Clone, Debug, PartialEq)]
pub struct FadeMaterial {
	pub id: u64,
	pub fields: FadeFields,
	pub needs_update: bool,
}

/// A node of an object's tree: an id, whether it is a mesh, its materials, whether rays pick it, and its children.
#[derive(Clone, Debug, PartialEq)]
pub struct FadeNode {
	pub id: u64,
	pub mesh: bool,
	pub materials: Vec<FadeMaterial>,
	/// Whether a ray picks this node (`raycast` not the no-op).
	pub pickable: bool,
	/// Whether the node had its own `raycast` method (not the prototype's) before the fade replaced it.
	pub own_raycast: bool,
	pub children: Vec<FadeNode>,
}

/// The fade's memory across calls (the JS module's WeakMaps and its suspend flag).
#[derive(Clone, Debug, Default)]
pub struct PoseFade {
	originals: HashMap<u64, FadeFields>,
	authored: HashMap<u64, f64>,
	/// meshes whose own raycast was saved (true) or that used the prototype's (false)
	saved_raycasts: HashMap<u64, bool>,
	suspended: bool,
}

impl PoseFade {
	/// `authoredOpacity(material)`: the opacity a faded material was authored with (its own times its object's,
	/// without the working fade), else its opacity as drawn.
	pub fn authored_opacity(&self, material: &FadeMaterial) -> f64 {
		self.authored.get(&material.id).copied().unwrap_or(material.fields.opacity)
	}

	/// `withPoseFadeLifted(sync, draw)`: runs `draw` with the working fade lifted; `sync` re-applies the fade to every
	/// object before and after.
	pub fn with_lifted<R>(&mut self, mut sync: impl FnMut(&mut PoseFade), draw: impl FnOnce(&mut PoseFade) -> R) -> R {
		self.suspended = true;
		sync(self);
		let out = draw(self);
		self.suspended = false;
		sync(self);
		out
	}

	/// `applyPoseFade(root, fade, own)`: `fade` is Pose mode's working fade (None: off; a faded object also stops
	/// catching clicks), `own` the object's authored opacity (1 = solid).
	pub fn apply(&mut self, root: &mut FadeNode, fade: Option<f64>, own: f64) {
		let working = match fade {
			_ if self.suspended => 1.0,
			None => 1.0,
			Some(f) if f >= 1.0 => 1.0,
			Some(f) => f,
		};
		let opacity = working * own;
		let faded = opacity < 1.0;
		let unpickable = working < 1.0;
		self.visit(root, faded, opacity, own, unpickable);
	}

	fn visit(&mut self, node: &mut FadeNode, faded: bool, opacity: f64, own: f64, unpickable: bool) {
		if node.mesh {
			for m in node.materials.iter_mut() {
				if faded {
					let original = *self.originals.entry(m.id).or_insert(m.fields);
					self.authored.insert(m.id, original.opacity * own);
					let target = original.opacity * opacity;
					if m.fields.opacity != target || !m.fields.transparent || m.fields.depth_write {
						m.fields = FadeFields { transparent: true, opacity: target, depth_write: false };
						m.needs_update = true;
					}
				} else if let Some(original) = self.originals.remove(&m.id) {
					m.fields = original;
					self.authored.remove(&m.id);
					m.needs_update = true;
				}
			}
			if unpickable && node.pickable {
				self.saved_raycasts.insert(node.id, node.own_raycast);
				node.pickable = false;
			} else if !unpickable && !node.pickable && self.saved_raycasts.contains_key(&node.id) {
				// nothing saved means the prototype's method was in use: drop the own property
				let own_method = self.saved_raycasts.remove(&node.id).unwrap_or(false);
				node.own_raycast = own_method;
				node.pickable = true;
			}
		}
		for c in node.children.iter_mut() {
			self.visit(c, faded, opacity, own, unpickable);
		}
	}
}

/// A traced object tree as fade nodes. The trace records no material, so each mesh carries one solid material of
/// its own; ids are the trace's node ids.
fn fade_node_of(v: &TVal) -> Option<FadeNode> {
	let TVal::Node(n) = v else { return None };
	let mesh = matches!(n.kind.as_str(), "Mesh" | "SkinnedMesh" | "InstancedMesh");
	Some(FadeNode {
		id: n.id as u64,
		mesh,
		materials: if mesh { vec![FadeMaterial { id: n.id as u64, fields: FadeFields { transparent: false, opacity: 1.0, depth_write: true }, needs_update: false }] } else { Vec::new() },
		pickable: true,
		own_raycast: false,
		children: n.children.iter().filter_map(fade_node_of).collect(),
	})
}

/// `applyPoseFade` (pose-fade.js) on a traced object: the fade runs on the tree (materials and raycast are not in
/// the trace's node record, so the traced arguments are left as they came); answers undefined.
pub fn apply_pose_fade(root: &TVal, fade: &TVal, own: f64) -> TVal {
	if let Some(mut node) = fade_node_of(root) {
		let fade = match fade {
			TVal::Num(f) => Some(*f),
			_ => None,
		};
		PoseFade::default().apply(&mut node, fade, if own.is_nan() { 1.0 } else { own });
	}
	TVal::Undef
}

/// `authoredOpacity` (pose-fade.js) of a traced material, outside any fade: its opacity.
pub fn authored_opacity(material: &TVal) -> TVal {
	material.get("opacity").clone()
}

/// `withPoseFadeLifted` (pose-fade.js) takes two functions; the port is `PoseFade::with_lifted`.
pub fn with_pose_fade_lifted(_sync: &TVal, _draw: &TVal) -> TVal {
	TVal::Undef
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("readPoseFadeOpacity", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(read_pose_fade_opacity(c.arg(0)))) }),
	("applyPoseFade", |c: &mut Call| -> Res<TVal> {
		// `own = 1` when the argument is left out
		let own = match c.arg(2) {
			TVal::Undef => 1.0,
			v => trace::num(v),
		};
		Ok(apply_pose_fade(c.arg(0), c.arg(1), own))
	}),
];

#[cfg(test)]
mod tests {
	use super::*;

	fn mat(id: u64, opacity: f64) -> FadeMaterial {
		FadeMaterial { id, fields: FadeFields { transparent: false, opacity, depth_write: true }, needs_update: false }
	}
	fn tree() -> FadeNode {
		let mesh = |id: u64, mats: Vec<FadeMaterial>| FadeNode { id, mesh: true, materials: mats, pickable: true, own_raycast: false, children: vec![] };
		FadeNode { id: 1, mesh: false, materials: vec![], pickable: true, own_raycast: false, children: vec![mesh(2, vec![mat(10, 1.0)]), mesh(3, vec![mat(11, 0.5)])] }
	}

	#[test]
	fn stored_texts_from_the_js() {
		// CC_POSE_FADE_STRINGS=<fade-strings.json> (rows [text, readPoseFadeOpacity] written by the JS in Node)
		use cc_doc::json;
		let Some(path) = std::env::var_os("CC_POSE_FADE_STRINGS") else { return };
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let rows = doc.as_arr().unwrap();
		let mut differ = Vec::new();
		for row in rows {
			let row = row.as_arr().unwrap();
			let got = read_fade_opacity(row[0].as_str());
			let want = row[1].as_f64().unwrap();
			if got.to_bits() != want.to_bits() {
				differ.push(format!("{:?}: {got} != {want}", row[0].as_str()));
			}
		}
		println!("stored fade texts: {} rows, {} the same", rows.len(), rows.len() - differ.len());
		for d in differ.iter().take(20) {
			println!("  differ: {d}");
		}
		assert!(differ.is_empty());
	}

	#[test]
	fn stored_levels_read_as_the_js_reads_them() {
		assert_eq!(read_fade_opacity(Some("\u{85}0.4")), 0.2);
		assert_eq!(read_fade_opacity(None), 0.2);
		assert_eq!(read_fade_opacity(Some("0.5")), 0.5);
		assert_eq!(read_fade_opacity(Some("")), 0.0);
		assert_eq!(read_fade_opacity(Some(" 2 ")), 1.0);
		assert_eq!(read_fade_opacity(Some("-1")), 0.0);
		assert_eq!(read_fade_opacity(Some("abc")), 0.2);
		assert_eq!(read_fade_opacity(Some("Infinity")), 0.2);
		assert_eq!(read_fade_opacity(Some("0x1")), 1.0);
		assert_eq!(fade_storage_entry(0.35).1, "0.35");
	}

	#[test]
	fn fade_and_restore_are_exact() {
		let mut f = PoseFade::default();
		let mut t = tree();
		f.apply(&mut t, Some(0.2), 1.0);
		assert_eq!(t.children[0].materials[0].fields, FadeFields { transparent: true, opacity: 0.2, depth_write: false });
		assert_eq!(t.children[1].materials[0].fields.opacity, 0.5 * 0.2);
		assert!(!t.children[0].pickable);
		assert_eq!(f.authored_opacity(&t.children[1].materials[0]), 0.5);
		// the same fade again changes nothing
		t.children[0].materials[0].needs_update = false;
		f.apply(&mut t, Some(0.2), 1.0);
		assert!(!t.children[0].materials[0].needs_update);
		f.apply(&mut t, None, 1.0);
		assert_eq!(t.children[0].materials[0].fields, FadeFields { transparent: false, opacity: 1.0, depth_write: true });
		assert_eq!(t.children[1].materials[0].fields.opacity, 0.5);
		assert!(t.children[0].pickable);
		assert_eq!(f.authored_opacity(&t.children[1].materials[0]), 0.5);
	}

	#[test]
	fn an_authored_see_through_object_stays_pickable_without_the_fade() {
		let mut f = PoseFade::default();
		let mut t = tree();
		f.apply(&mut t, None, 0.5);
		assert_eq!(t.children[0].materials[0].fields.opacity, 0.5);
		assert!(t.children[0].pickable);
		let r = f.with_lifted(|_| {}, |f| f.suspended);
		assert!(r);
		assert!(!f.suspended);
	}
}
