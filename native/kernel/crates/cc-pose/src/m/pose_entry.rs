//! Port of `src/pose-entry.js` (67 lines at 7ce50923), lane pose-ghosts: what a click on the Pose tab does when no
//! posable character is active (enter, select the one rigged character, add the default figure, or refuse with a
//! reason and a control to point at), and the hook's pending-entry logic.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal, Thrown};

/// The page's language for `ko()` (locale.js): fixed for the page's life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
	En,
	Ko,
	Zh,
}

/// locale.js `ko(en, ko, zh)` with the three texts given.
pub fn ko(lang: Lang, en: &str, ko_text: &str, zh_text: &str) -> String {
	match lang {
		Lang::En => en,
		Lang::Ko => ko_text,
		Lang::Zh => zh_text,
	}
	.to_string()
}

/// scenes.js NEW_CHARACTER_MODEL: the figure a Pose click adds to an empty stage.
pub const NEW_CHARACTER_MODEL: &str = "x-bot-tpose";
/// scenes.js PROXY_FIGURE_MODEL: the capsule (box person) figure, which has no rig.
pub const PROXY_FIGURE_MODEL: &str = "proxy-figure";
/// How long a pointed-at control pulses (ms).
pub const POINT_MS: f64 = 1600.0;
/// The controls a refusal points at: `add` (the viewport's Add button), `characters` (the Outliner's character rows).
pub const POINT_TARGETS: [(&str, &str); 2] = [("add", "[data-testid='viewport-add']"), ("characters", ".hierarchy-row[data-kind='character']")];
/// The class a pointed-at control carries for POINT_MS.
pub const POINT_CLASS: &str = "pose-point";

/// character-rig.js isImportedModel: `^rig-[0-9a-f]{16}-[a-z0-9-]+$`.
pub fn is_imported_model(model: &str) -> bool {
	let Some(rest) = model.strip_prefix("rig-") else { return false };
	let b = rest.as_bytes();
	if b.len() < 18 || !b[..16].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)) || b[16] != b'-' {
		return false;
	}
	b[17..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// character-kind.js `characterCapabilities(entry).pose`: rigged (not a capsule figure) and not an imported rig.
pub fn can_pose(model: Option<&str>) -> bool {
	let rigged = model != Some(PROXY_FIGURE_MODEL);
	let imported = is_imported_model(model.unwrap_or(""));
	rigged && !imported
}

/// One cast entry as planPoseEntry reads it: its id (a JS value: compared with `===`) and model.
#[derive(Clone, Debug, PartialEq)]
pub struct CastEntry {
	pub id: TVal,
	pub model: Option<String>,
}

/// What a Pose click does.
#[derive(Clone, Debug, PartialEq)]
pub enum PoseEntryPlan {
	/// `{ enter: true }`
	Enter,
	/// `{ selectId }`: select this character and enter once its rig resolves.
	Select(TVal),
	/// `{ add }`: add this model and enter once its rig resolves.
	Add(&'static str),
	/// `{ reason, point }`: refuse, and point at `add` or `characters`.
	Refuse { reason: String, point: &'static str },
}

impl PoseEntryPlan {
	/// `plan.selectId`, None where the JS reads `selectId == null` (no select plan, or one whose id is null or
	/// undefined: a cast entry with no id).
	pub fn select_id(&self) -> Option<&TVal> {
		match self {
			PoseEntryPlan::Select(id) if !id.is_nullish() => Some(id),
			_ => None,
		}
	}
	pub fn to_tval(&self) -> TVal {
		match self {
			PoseEntryPlan::Enter => TVal::Obj(vec![("enter".into(), TVal::Bool(true))]),
			PoseEntryPlan::Select(id) => TVal::Obj(vec![("selectId".into(), id.clone())]),
			PoseEntryPlan::Add(m) => TVal::Obj(vec![("add".into(), TVal::Str(m.to_string()))]),
			PoseEntryPlan::Refuse { reason, point } => TVal::Obj(vec![("reason".into(), TVal::Str(reason.clone())), ("point".into(), TVal::Str(point.to_string()))]),
		}
	}
}

/// `planPoseEntry` typed. `active` is the active character's id (None: no active character); `refusal` the reason
/// Pose mode is refused now (None or empty: it is not). Errs where the JS throws (an active character absent while
/// a rigged entry has no id: `activeChar.id` of null).
pub fn plan_entry(cast: &[CastEntry], active: Option<&TVal>, refusal: Option<&str>, lang: Lang) -> Result<PoseEntryPlan, Thrown> {
	let Some(refusal) = refusal.filter(|r| !r.is_empty()) else { return Ok(PoseEntryPlan::Enter) };
	let rigged: Vec<&CastEntry> = cast.iter().filter(|e| can_pose(e.model.as_deref())).collect();
	// the active character is rigged but its rig is still resolving: wait for it rather than refuse
	let active_id = active.cloned().unwrap_or(TVal::Undef);
	if rigged.iter().any(|e| e.id == active_id) {
		return match active {
			Some(id) => Ok(PoseEntryPlan::Select(id.clone())),
			None => Err(Thrown { name: "TypeError".into(), message: "Cannot read properties of null (reading 'id')".into(), code: None }),
		};
	}
	if rigged.len() == 1 {
		return Ok(PoseEntryPlan::Select(rigged[0].id.clone()));
	}
	if cast.is_empty() {
		return Ok(PoseEntryPlan::Add(NEW_CHARACTER_MODEL));
	}
	// only capsule figures: none of them can be posed, so point at Add instead of at them
	if rigged.is_empty() {
		return Ok(PoseEntryPlan::Refuse { reason: refusal.to_string(), point: "add" });
	}
	Ok(PoseEntryPlan::Refuse { reason: ko(lang, "Select a character to pose first", "먼저 포즈를 잡을 인물을 선택하세요", "请先选择要摆姿势的角色"), point: "characters" })
}

fn cast_of(characters: &TVal) -> Vec<CastEntry> {
	match characters {
		TVal::Arr(list) => list
			.iter()
			.map(|e| CastEntry {
				id: e.get("id").clone(),
				model: match e.get("model") {
					TVal::Str(s) => Some(s.clone()),
					_ => None,
				},
			})
			.collect(),
		_ => Vec::new(),
	}
}

/// `planPoseEntry` (pose-entry.js) on traced values, in English (the language the oracle's page ran in).
pub fn plan_pose_entry(characters: &TVal, active_char: &TVal, refusal: &TVal) -> Res<TVal> {
	let refusal = refusal.truthy().then(|| match refusal {
		TVal::Str(s) => s.clone(),
		other => trace::short(other),
	});
	// `activeChar?.id`: undefined for an object with no id
	let active = (!active_char.is_nullish()).then(|| active_char.get("id").clone());
	let plan = plan_entry(&cast_of(characters), active.as_ref(), refusal.as_deref(), Lang::En)?;
	Ok(plan.to_tval())
}

/// `pointAt` typed: the selector of the controls to pulse for POINT_MS (the page adds POINT_CLASS to each, restarting
/// the pulse on a repeat), or None for an unknown point.
pub fn point_target(point: &str) -> Option<&'static str> {
	POINT_TARGETS.iter().find(|(k, _)| *k == point).map(|(_, s)| *s)
}

/// `pointAt` (pose-entry.js): the DOM work is the page's; the port answers undefined as the JS does.
pub fn point_at(point: &str, _doc: &TVal) -> TVal {
	let _ = point_target(point);
	TVal::Undef
}

/// What the Pose tab's click asks the app to do (`usePoseEntry`'s request()).
#[derive(Clone, Debug, PartialEq)]
pub enum EntryRequest {
	/// call the app's `enter()` and answer its result
	Enter,
	/// add this model (then enter once its rig resolves); handled
	Add(&'static str),
	/// pulse this control; not handled
	Point(Option<&'static str>),
	/// select this character (then enter once its rig resolves); handled
	Select(TVal),
}

/// `usePoseEntry`: the plan for this render, the pending entry across renders, and the click.
#[derive(Clone, Debug, Default)]
pub struct PoseEntry {
	pending: bool,
	/// The refusal and the plan's selectId of the last render (None before the first): the hook's effects run when
	/// they change.
	refusal: Option<Option<String>>,
	select_id: Option<Option<TVal>>,
}

impl PoseEntry {
	/// One render: the plan, and whether `enter()` is due now (a pending click whose refusal has just cleared). A
	/// plan with no character to select cancels the wait (a character removed or swapped while its rig loads).
	pub fn render(&mut self, plan: &PoseEntryPlan, refusal: Option<&str>) -> bool {
		let raw = refusal.map(str::to_string);
		let mut enter_now = false;
		if self.refusal.as_ref() != Some(&raw) {
			self.refusal = Some(raw.clone());
			if self.pending && !raw.as_deref().is_some_and(|r| !r.is_empty()) {
				self.pending = false;
				enter_now = true;
			}
		}
		let select = plan.select_id().cloned();
		if self.select_id.as_ref() != Some(&select) {
			self.select_id = Some(select.clone());
			if select.is_none() {
				self.pending = false;
			}
		}
		enter_now
	}
	/// The click (or the 2 key).
	pub fn request(&mut self, plan: &PoseEntryPlan, can_add: bool) -> EntryRequest {
		match plan {
			PoseEntryPlan::Enter => EntryRequest::Enter,
			PoseEntryPlan::Add(m) if can_add => {
				self.pending = true;
				EntryRequest::Add(m)
			}
			PoseEntryPlan::Select(id) if !id.is_nullish() => {
				self.pending = true;
				EntryRequest::Select(id.clone())
			}
			// `selectId == null`: pointAt(plan.point) with no point, not handled
			PoseEntryPlan::Select(_) => EntryRequest::Point(None),
			PoseEntryPlan::Refuse { point, .. } => EntryRequest::Point(point_target(point)),
			PoseEntryPlan::Add(_) => EntryRequest::Point(None),
		}
	}
	/// `handled`: a click does something now (enters, selects or adds); `blocked`: refused and not handled.
	pub fn handled(plan: &PoseEntryPlan, can_add: bool) -> bool {
		plan.select_id().is_some() || (matches!(plan, PoseEntryPlan::Add(_)) && can_add)
	}
	pub fn blocked(plan: &PoseEntryPlan, refusal: Option<&str>, can_add: bool) -> bool {
		refusal.is_some_and(|r| !r.is_empty()) && !PoseEntry::handled(plan, can_add)
	}
}

/// `usePoseEntry` (pose-entry.js): a React hook; the port is `PoseEntry`. Not called on traced values.
pub fn use_pose_entry(_arg0: &TVal) -> TVal {
	TVal::Undef
}

/// The trace check's resolution of a reference the decoder leaves cut: the hook writes an object met again in the
/// same value as `{"$":"ref","id":k}`, and the decoder (trace.rs, the map's) resolves it only for class instances,
/// maps, sets and nodes. The active character is a plain object of the cast met again, so the adapter finds the raw
/// sample of the call and numbers its values as the hook does (every array and object in order of encoding).
mod raw_refs {
	use crate::trace::{self, Bins, TVal};
	use cc_doc::json::{self, Value};
	use std::sync::OnceLock;

	static SAMPLES: OnceLock<Vec<(Vec<TVal>, Value, Bins)>> = OnceLock::new();

	fn samples(function: &str) -> &'static Vec<(Vec<TVal>, Value, Bins)> {
		SAMPLES.get_or_init(|| {
			let mut out = Vec::new();
			let Some(dir) = std::env::var_os("CC_POSE_TRACES") else { return out };
			let Ok(text) = std::fs::read_to_string(std::path::Path::new(&dir).join(function)) else { return out };
			let Ok(doc) = json::parse(&text) else { return out };
			let bins = || Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
			for s in doc.get("samples").and_then(Value::as_arr).unwrap_or(&[]) {
				let raw = s.get("args").cloned().unwrap_or(Value::Null);
				let b = bins();
				let decoded = match trace::decode(&raw, &b) {
					TVal::Arr(a) => a,
					_ => Vec::new(),
				};
				out.push((decoded, raw, b));
			}
			out
		})
	}

	/// The value numbered `target` in the hook's order of encoding.
	fn numbered<'a>(v: &'a Value, target: i64, next: &mut i64) -> Option<&'a Value> {
		match v {
			Value::Arr(items) => {
				let id = *next;
				*next += 1;
				if id == target {
					return Some(v);
				}
				items.iter().find_map(|x| numbered(x, target, next))
			}
			Value::Obj(fields) => match v.get("$").and_then(Value::as_str) {
				None => {
					let id = *next;
					*next += 1;
					if id == target {
						return Some(v);
					}
					fields.iter().find_map(|(_, x)| numbered(x, target, next))
				}
				Some(tag @ ("obj" | "map" | "set" | "o3")) => {
					let id = v.get("id").and_then(Value::as_f64).map(|x| x as i64).unwrap_or(*next);
					*next = id + 1;
					if id == target {
						return Some(v);
					}
					match tag {
						"obj" => fields.iter().filter(|(k, _)| !matches!(k.as_str(), "$" | "cls" | "id")).find_map(|(_, x)| numbered(x, target, next)),
						"map" => v.get("e").and_then(Value::as_arr).unwrap_or(&[]).iter().find_map(|e| e.as_arr().unwrap_or(&[]).iter().find_map(|x| numbered(x, target, next))),
						"set" => v.get("v").and_then(Value::as_arr).unwrap_or(&[]).iter().find_map(|x| numbered(x, target, next)),
						_ => {
							let skel_bones = v.get("skel").and_then(|s| s.get("bones")).and_then(Value::as_arr).unwrap_or(&[]);
							v.get("ud")
								.and_then(|x| numbered(x, target, next))
								.or_else(|| skel_bones.iter().find_map(|x| numbered(x, target, next)))
								.or_else(|| v.get("children").and_then(Value::as_arr).unwrap_or(&[]).iter().find_map(|x| numbered(x, target, next)))
						}
					}
				}
				_ => None,
			},
			_ => None,
		}
	}

	/// Argument `index` of the recorded call whose arguments are `args`, its references resolved.
	pub fn argument(function: &str, args: &[TVal], index: usize) -> Option<TVal> {
		let (_, raw, bins) = samples(function).iter().find(|(d, _, _)| trace::same(&TVal::Arr(d.clone()), &TVal::Arr(args.to_vec())).is_none())?;
		let arg = raw.as_arr()?.get(index)?;
		let target = match (arg.get("$").and_then(Value::as_str), arg.get("id").and_then(Value::as_f64)) {
			(Some("ref"), Some(id)) => id as i64,
			_ => return None,
		};
		let mut next = 0;
		numbered(raw, target, &mut next).map(|v| trace::decode(v, bins))
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("planPoseEntry", |c: &mut Call| -> Res<TVal> {
		let active = match c.arg(1) {
			TVal::Cut => raw_refs::argument("pose-entry.js/planPoseEntry.json", &c.args, 1).unwrap_or(TVal::Cut),
			v => v.clone(),
		};
		plan_pose_entry(c.arg(0), &active, c.arg(2))
	}),
	("pointAt", |c: &mut Call| -> Res<TVal> { Ok(point_at(trace::string(c.arg(0)), c.arg(1))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	fn e(id: &str, model: &str) -> CastEntry {
		CastEntry { id: TVal::Str(id.into()), model: Some(model.into()) }
	}
	#[test]
	fn plans_follow_the_cast() {
		let r = Some("no rig");
		assert_eq!(plan_entry(&[], None, None, Lang::En).unwrap(), PoseEntryPlan::Enter);
		assert_eq!(plan_entry(&[], None, r, Lang::En).unwrap(), PoseEntryPlan::Add("x-bot-tpose"));
		assert_eq!(plan_entry(&[e("a", "proxy-figure")], None, r, Lang::En).unwrap(), PoseEntryPlan::Refuse { reason: "no rig".into(), point: "add" });
		assert_eq!(plan_entry(&[e("a", "x-bot-tpose"), e("b", "proxy-figure")], None, r, Lang::En).unwrap(), PoseEntryPlan::Select(TVal::Str("a".into())));
		let two = [e("a", "x-bot-tpose"), e("b", "y-bot-tpose")];
		assert_eq!(plan_entry(&two, Some(&TVal::Str("b".into())), r, Lang::En).unwrap(), PoseEntryPlan::Select(TVal::Str("b".into())));
		assert_eq!(plan_entry(&two, None, r, Lang::Ko).unwrap(), PoseEntryPlan::Refuse { reason: "먼저 포즈를 잡을 인물을 선택하세요".into(), point: "characters" });
		// an imported rig cannot be posed
		assert_eq!(plan_entry(&[e("a", "rig-0123456789abcdef-auto")], None, r, Lang::En).unwrap(), PoseEntryPlan::Refuse { reason: "no rig".into(), point: "add" });
	}
	#[test]
	fn a_pending_click_enters_when_the_rig_resolves() {
		let mut entry = PoseEntry::default();
		let plan = PoseEntryPlan::Select(TVal::Str("a".into()));
		assert!(!entry.render(&plan, Some("loading")));
		assert_eq!(entry.request(&plan, true), EntryRequest::Select(TVal::Str("a".into())));
		assert!(entry.render(&PoseEntryPlan::Enter, None));
		assert!(!entry.render(&PoseEntryPlan::Enter, None));
		// a select plan for an entry with no id reads as `selectId == null`: not handled, nothing pending
		let none = PoseEntryPlan::Select(TVal::Undef);
		assert!(!PoseEntry::handled(&none, true));
		assert!(PoseEntry::blocked(&none, Some("loading"), true));
		assert_eq!(entry.request(&none, true), EntryRequest::Point(None));
		assert!(!entry.render(&none, None));
	}
}
