//! The stage's look in a human project's script (language lane `lang-span`; root rules 1, 5: every field is the page's
//! own stage element, under its own name, for any scene):
//!
//! ```text
//! stage(preset=, keep=[...], keyLight=(x, y, z), intensity=, warmth=, color=, sky=, skyTop=, ambient=, hemiSky=,
//!       hemiGround=, fill=, fog=, exposure=, shadowSoftness=, envLight=, ao=, hdr=, hdrRotation=, hdrIntensity=,
//!       hdrBackground=, floor=, environment=, style=, hasEnvSheet=, shotAspect=, cameraPresetId=, sensorId=)
//! ```
//!
//! `preset` (with `keep`) is the page's `stage.applyLighting { preset, keep }`; every other name is a field of the
//! page's `stage.set` / `patch_elements` stage target (`intensity`, `warmth`, `color` and `keyLight`'s place are the
//! key light's), refused at its line outside the page's wire range. One line does the recipe first, then the
//! fields; lines run in the script's order. It is a statement, not a thing: it declares no name, and `inspect`
//! lists the stage as one `stage(...)` line. In a box project it is no word.
//!
//! This module is a child of `run`, so it adds its word to the interpreter without opening its insides.

use cc_doc::Value;

use super::{ng, Ctx, Named};
use crate::parse::Res;
use crate::stage_record::{StageSet, HDR_INTENSITY, HDR_ROTATION, KEY_NUMBERS, LIGHTING_KEEP_PATHS, LIGHTING_NUMBERS, LIGHTING_PRESETS, SENSOR_IDS, SHOT_ASPECTS};
use crate::value::{describe, V};

/// The words a human project's script gains here.
pub(crate) const WORDS: [&str; 1] = ["stage"];

const COLORS_NULLABLE: [&str; 2] = ["sky", "skyTop"];
const COLORS: [&str; 2] = ["hemiSky", "hemiGround"];
const TEXTS: [&str; 2] = ["environment", "style"];
const FLAGS: [&str; 2] = ["floor", "hasEnvSheet"];

fn range(v: f64) -> String {
	cc_doc::json::fmt_number(v)
}

impl Ctx<'_> {
	pub(super) fn stage_word(&mut self, pos: Vec<V>, named: Named) -> Res<V> {
		let mut keys: Vec<&str> = vec!["preset", "keep", "keyLight", "color", "colour", "hdr", "hdrRotation", "hdrIntensity", "hdrBackground", "shotAspect", "cameraPresetId", "sensorId"];
		keys.extend(["intensity", "warmth"]);
		keys.extend(LIGHTING_NUMBERS.iter().map(|(k, _, _)| *k));
		keys.extend(COLORS_NULLABLE);
		keys.extend(COLORS);
		keys.extend(TEXTS);
		keys.extend(FLAGS);
		self.allowed(&named, &keys, "stage")?;
		if !pos.is_empty() {
			return Err(self.err("stage() takes its fields by name: stage(preset=\"night\", fog=0.3)"));
		}
		if named.is_empty() {
			return Err(self.err("stage() needs at least one field"));
		}
		let flag = |this: &Self, v: &V, what: &str| -> Res<bool> {
			match v.num() {
				Some(n) if n == 0.0 || n == 1.0 => Ok(n == 1.0),
				_ => Err(this.err(format!("the stage's {what} is true or false, not {}", describe(v)))),
			}
		};
		// the recipe
		let preset = ng(&named, "preset");
		let keep = ng(&named, "keep");
		let recipe = if preset.is_undef() {
			if !keep.is_undef() {
				return Err(self.err("keep= goes with preset=: the recipe's fields it holds back"));
			}
			None
		} else {
			let name = match preset.text().map(|t| t.trim().to_lowercase()) {
				Some(p) if LIGHTING_PRESETS.contains(&p.as_str()) => p,
				_ => return Err(self.err(format!("the stage's preset is one of {}, not {}", LIGHTING_PRESETS.join(", "), describe(&preset)))),
			};
			let mut kept: Vec<String> = Vec::new();
			if !keep.is_undef() {
				let items: Vec<V> = match keep.list() {
					Some(l) => l.to_vec(),
					None => vec![keep.clone()],
				};
				for item in items {
					match item.text() {
						Some(t) if LIGHTING_KEEP_PATHS.contains(&t) && !kept.iter().any(|k| k == t) => kept.push(t.to_string()),
						_ => return Err(self.err(format!("keep= names the recipe's fields to hold back, each once: {}; not {}", LIGHTING_KEEP_PATHS.join(", "), describe(&item)))),
					}
				}
			}
			Some((name, kept))
		};
		// the set, in the page's nested form and the element table's order
		let mut key: Vec<(String, Value)> = Vec::new();
		let place = ng(&named, "keyLight");
		if !place.is_undef() {
			let p = self.vec_of(&place, &[3], "the key light's place keyLight=(x, y, z)")?;
			for (i, (axis, min, max)) in KEY_NUMBERS.iter().take(3).enumerate() {
				if !(*min..=*max).contains(&p[i]) {
					return Err(self.err(format!("the key light's {axis} is {} to {}, not {}", range(*min), range(*max), range(p[i]))));
				}
				key.push((axis.to_string(), Value::num(p[i])));
			}
		}
		for (axis, min, max) in KEY_NUMBERS.iter().skip(3) {
			let v = ng(&named, axis);
			if v.is_undef() {
				continue;
			}
			let n = self.num(&v, axis)?;
			if !(*min..=*max).contains(&n) {
				return Err(self.err(format!("the key light's {axis} is {} to {}, not {}", range(*min), range(*max), range(n))));
			}
			key.push((axis.to_string(), Value::num(n)));
		}
		let mut set: Vec<(String, Value)> = Vec::new();
		let text_of = |this: &Self, v: &V, what: &str| -> Res<String> {
			match v.text() {
				Some(t) if t.chars().count() <= 240 => Ok(t.to_string()),
				_ => Err(this.err(format!("the stage's {what} is a text of at most 240 characters, not {}", describe(v)))),
			}
		};
		for k in TEXTS {
			let v = ng(&named, k);
			if !v.is_undef() {
				set.push((k.into(), Value::str(text_of(self, &v, k)?)));
			}
		}
		for k in FLAGS {
			let v = ng(&named, k);
			if !v.is_undef() {
				set.push((k.into(), Value::Bool(flag(self, &v, k)?)));
			}
		}
		let aspect = ng(&named, "shotAspect");
		if !aspect.is_undef() {
			match aspect.text() {
				Some(t) if SHOT_ASPECTS.contains(&t) => set.push(("shotAspect".into(), Value::str(t))),
				_ => return Err(self.err(format!("the stage's shotAspect is one of {}, not {}", SHOT_ASPECTS.join(", "), describe(&aspect)))),
			}
		}
		let preset_id = ng(&named, "cameraPresetId");
		if !preset_id.is_undef() {
			match &preset_id {
				V::Null => set.push(("cameraPresetId".into(), Value::Null)),
				v => match v.text() {
					Some(t) if is_id(t) => set.push(("cameraPresetId".into(), Value::str(t))),
					_ => return Err(self.err(format!("the stage's cameraPresetId is an id (letters, digits, . _ : -) or None, not {}", describe(v)))),
				},
			}
		}
		let sensor = ng(&named, "sensorId");
		if !sensor.is_undef() {
			match sensor.text() {
				Some(t) if SENSOR_IDS.contains(&t) => set.push(("sensorId".into(), Value::str(t))),
				_ => return Err(self.err(format!("the stage's sensorId is one of {}, not {}", SENSOR_IDS.join(", "), describe(&sensor)))),
			}
		}
		let color = super::named_get(&named, "color").or(super::named_get(&named, "colour")).cloned().unwrap_or(V::Undef);
		if !color.is_undef() {
			key.push(("color".into(), self.color_of(&color)?.map(Value::str).unwrap_or(Value::Null)));
		}
		if !key.is_empty() {
			set.insert(0, ("keyLight".into(), Value::Obj(key)));
		}
		let mut lighting: Vec<(String, Value)> = Vec::new();
		for k in COLORS_NULLABLE {
			let v = ng(&named, k);
			if !v.is_undef() {
				lighting.push((k.into(), self.color_of(&v)?.map(Value::str).unwrap_or(Value::Null)));
			}
		}
		for k in ["ambient"].into_iter().chain(COLORS).chain(["fill", "fog", "exposure", "shadowSoftness", "envLight", "ao"]) {
			let v = ng(&named, k);
			if v.is_undef() {
				continue;
			}
			if COLORS.contains(&k) {
				match self.color_of(&v)? {
					Some(c) => lighting.push((k.into(), Value::str(c))),
					None => return Err(self.err(format!("the stage's {k} is a colour, not None"))),
				}
				continue;
			}
			let (_, min, max) = LIGHTING_NUMBERS.iter().find(|(key, _, _)| *key == k).copied().unwrap_or((k, 0.0, 0.0));
			let n = self.num(&v, k)?;
			if !(min..=max).contains(&n) {
				return Err(self.err(format!("the stage's {k} is {} to {}, not {}", range(min), range(max), range(n))));
			}
			lighting.push((k.into(), Value::num(n)));
		}
		let hdr = ng(&named, "hdr");
		if !hdr.is_undef() {
			match &hdr {
				V::Null => lighting.push(("hdr".into(), Value::Null)),
				// any id goes on the wire; the stage keeps a built-in or a stored file's id (the eval says when not)
				v => match v.text() {
					Some(t) if is_id(t) => lighting.push(("hdr".into(), Value::str(t))),
					_ => return Err(self.err(format!("the stage's hdr is an id ({} or a stored file's hdr-<32 hex>) or None; not {}", crate::stage_record::HDR_BUILTINS.join(", "), describe(v)))),
				},
			}
		}
		for (k, (min, max)) in [("hdrRotation", HDR_ROTATION), ("hdrIntensity", HDR_INTENSITY)] {
			let v = ng(&named, k);
			if v.is_undef() {
				continue;
			}
			let n = self.num(&v, k)?;
			if !(min..=max).contains(&n) {
				return Err(self.err(format!("the stage's {k} is {} to {}, not {}", range(min), range(max), range(n))));
			}
			lighting.push((k.into(), Value::num(n)));
		}
		let bg = ng(&named, "hdrBackground");
		if !bg.is_undef() {
			lighting.push(("hdrBackground".into(), Value::Bool(flag(self, &bg, "hdrBackground")?)));
		}
		if !lighting.is_empty() {
			set.push(("lighting".into(), Value::Obj(lighting)));
		}
		self.run.stage.push(StageSet { preset: recipe, set: Value::Obj(set), line: self.line });
		Ok(V::Null)
	}
}

/// The wire's id pattern `^[A-Za-z0-9][A-Za-z0-9._:-]*$`, at most 120 characters.
fn is_id(t: &str) -> bool {
	let mut chars = t.chars();
	matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric()) && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-')) && t.len() <= 120
}
