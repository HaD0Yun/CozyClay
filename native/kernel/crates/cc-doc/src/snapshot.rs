//! Copy-on-write snapshots of a whole document and the changes between two of them (CONTRACT.md 7.2, 12).
//!
//! A snapshot keeps the active scene's record lists (objects, cast, shots, the kernel block's names) as lists of
//! shared records, and the rest of the document as one shared value. A snapshot made from a document shares every
//! record (and the rest) that is equal to the one in the snapshot before it, so a history of many revisions costs
//! one pointer per unchanged record per revision, and only the changed records are new.

use std::sync::Arc;

use crate::json::Value;
use crate::model::Document;
use crate::ops::Collection;
use crate::store::Change;

/// The record lists a snapshot keeps record by record, as (path inside the active scene, collection).
const LISTS: [(&[&str], Option<Collection>); 4] = [
	(&["objects"], Some(Collection::Objects)),
	(&["stage", "characters"], Some(Collection::Characters)),
	(&["shotDocument", "shots"], Some(Collection::Shots)),
	(&["stage", "kernel", "names"], None),
];

type Records = Arc<Vec<Arc<Value>>>;

/// One document, shared where it equals the snapshot it was made after.
#[derive(Clone, Debug)]
pub struct Snap {
	/// The document with the record lists taken out (an empty list stands in their place).
	rest: Arc<Value>,
	/// The record lists; `None` where the document has no list at that path.
	lists: [Option<Records>; 4],
	/// The index of the active scene the lists were taken from.
	scene: Option<usize>,
}

fn path_mut<'a>(v: &'a mut Value, path: &[&str]) -> Option<&'a mut Value> {
	let mut at = v;
	for key in path {
		at = at.get_mut(key)?;
	}
	Some(at)
}

fn record_id(v: &Value) -> Option<&str> {
	v.get("id").and_then(Value::as_str).or_else(|| v.get("name").and_then(Value::as_str))
}

impl Snap {
	/// A snapshot of `doc`, sharing with `prev` every record and the rest where they are equal.
	pub fn of(doc: &Document, prev: Option<&Snap>) -> Snap {
		let scene = doc.active_scene_index();
		let mut rest = doc.root.clone();
		let mut lists: [Option<Records>; 4] = [None, None, None, None];
		if let Some(at) = scene {
			if let Some(scene_value) = rest.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut).and_then(|l| l.get_mut(at)) {
				for (i, (path, _)) in LISTS.iter().enumerate() {
					if let Some(Value::Arr(items)) = path_mut(scene_value, path) {
						let items = std::mem::take(items);
						let before = prev.filter(|p| p.scene == scene).and_then(|p| p.lists[i].as_ref());
						let shared: Vec<Arc<Value>> = items
							.into_iter()
							.enumerate()
							.map(|(k, item)| {
								if let Some(old) = before {
									// the same place first (most records stay where they were), then by id
									if let Some(same) = old.get(k).filter(|o| ***o == item) {
										return same.clone();
									}
									if let Some(id) = record_id(&item) {
										if let Some(same) = old.iter().find(|o| record_id(o) == Some(id) && ***o == item) {
											return same.clone();
										}
									}
								}
								Arc::new(item)
							})
							.collect();
						let all_same = before.map(|old| old.len() == shared.len() && old.iter().zip(shared.iter()).all(|(a, b)| Arc::ptr_eq(a, b))).unwrap_or(false);
						lists[i] = Some(if all_same { before.cloned().unwrap_or_default() } else { Arc::new(shared) });
					}
				}
			}
		}
		let rest = match prev {
			Some(p) if *p.rest == rest => p.rest.clone(),
			_ => Arc::new(rest),
		};
		Snap { rest, lists, scene }
	}

	/// The document this snapshot holds.
	pub fn document(&self) -> Document {
		let mut root = (*self.rest).clone();
		if let Some(at) = self.scene {
			if let Some(scene_value) = root.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut).and_then(|l| l.get_mut(at)) {
				for (i, (path, _)) in LISTS.iter().enumerate() {
					if let (Some(list), Some(slot)) = (&self.lists[i], path_mut(scene_value, path)) {
						*slot = Value::Arr(list.iter().map(|r| (**r).clone()).collect());
					}
				}
			}
		}
		Document { root }
	}

	/// Whether two snapshots hold the same document.
	pub fn same(&self, other: &Snap) -> bool {
		if self.scene != other.scene || !(Arc::ptr_eq(&self.rest, &other.rest) || self.rest == other.rest) {
			return false;
		}
		self.lists.iter().zip(other.lists.iter()).all(|(a, b)| match (a, b) {
			(None, None) => true,
			(Some(a), Some(b)) => Arc::ptr_eq(a, b) || (a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| Arc::ptr_eq(x, y) || x == y)),
			_ => false,
		})
	}

	/// Bytes this snapshot holds that `other` does not share with it (records and rest not shared), as JSON text:
	/// what one more snapshot costs on top of the one before it.
	pub fn unshared_bytes(&self, other: &Snap) -> usize {
		let mut bytes = if Arc::ptr_eq(&self.rest, &other.rest) { 0 } else { self.rest.to_json().len() };
		for (a, b) in self.lists.iter().zip(other.lists.iter()) {
			if let Some(a) = a {
				for r in a.iter() {
					let shared = b.as_ref().map(|b| b.iter().any(|o| Arc::ptr_eq(o, r))).unwrap_or(false);
					if !shared {
						bytes += r.to_json().len();
					}
				}
				bytes += a.len() * std::mem::size_of::<Arc<Value>>();
			}
		}
		bytes
	}
}

fn scene_of(root: &Value, at: Option<usize>) -> Option<&Value> {
	root.path(&["scenes", "scenes"])?.as_arr()?.get(at?)
}

/// The fields of `b` that differ from `a` (an object each), or `None` when a field was removed or the order of
/// fields changed (the follower then takes the whole document).
fn field_changes(a: Option<&Value>, b: Option<&Value>, skip: &[&str]) -> Option<Value> {
	let empty = Value::Obj(vec![]);
	let (a, b) = (a.unwrap_or(&empty), b.unwrap_or(&empty));
	let (fa, fb) = (a.as_obj()?, b.as_obj()?);
	for (k, _) in fa {
		if !skip.contains(&k.as_str()) && b.get(k).is_none() {
			return None;
		}
	}
	let mut out = Vec::new();
	for (k, v) in fb {
		if skip.contains(&k.as_str()) {
			continue;
		}
		if a.get(k) != Some(v) {
			out.push((k.clone(), v.clone()));
		}
	}
	Some(Value::Obj(out))
}

/// The changes that turn the document of `a` into the document of `b`, in an order a follower applies one by one;
/// `None` when they cannot be told as changes (another scene active, a scene-level field or another scene
/// changed, a removed or reordered envelope field): the follower then replaces its whole copy.
pub fn diff(a: &Snap, b: &Snap) -> Option<Vec<Change>> {
	if a.scene != b.scene || a.scene.is_none() {
		return if a.same(b) { Some(vec![]) } else { None };
	}
	let mut out = Vec::new();
	if !Arc::ptr_eq(&a.rest, &b.rest) && a.rest != b.rest {
		// project fields other than scenes
		let project = field_changes(Some(&a.rest), Some(&b.rest), &["scenes"])?;
		// the scene list's own fields and the other scenes must be the same
		let (sa, sb) = (a.rest.get("scenes")?, b.rest.get("scenes")?);
		if field_changes(Some(sa), Some(sb), &["scenes"])?.as_obj().map(|f| !f.is_empty()).unwrap_or(true) {
			return None;
		}
		let (la, lb) = (sa.get("scenes")?.as_arr()?, sb.get("scenes")?.as_arr()?);
		if la.len() != lb.len() {
			return None;
		}
		for (i, (x, y)) in la.iter().zip(lb.iter()).enumerate() {
			if Some(i) != a.scene && x != y {
				return None;
			}
		}
		let (ca, cb) = (scene_of(&a.rest, a.scene)?, scene_of(&b.rest, b.scene)?);
		if field_changes(Some(ca), Some(cb), &["stage", "shotDocument", "objects"])?.as_obj().map(|f| !f.is_empty()).unwrap_or(true) {
			return None;
		}
		// a shot document made or removed is told whole
		let (da, db) = (ca.get("shotDocument"), cb.get("shotDocument"));
		let null_a = da.map(Value::is_null).unwrap_or(true);
		let null_b = db.map(Value::is_null).unwrap_or(true);
		if null_b && !null_a {
			return None;
		}
		let shot_fields = field_changes(da.filter(|d| !d.is_null()), db.filter(|d| !d.is_null()), &["shots"])?;
		if shot_fields.as_obj().map(|f| !f.is_empty()).unwrap_or(false) {
			out.push(Change::ShotDocument { fields: shot_fields });
		}
		let stage_fields = field_changes(ca.get("stage"), cb.get("stage"), &["characters", "kernel"])?;
		let mut stage = stage_fields.as_obj().map(|f| f.to_vec()).unwrap_or_default();
		// the kernel block (its names list is a record list; the rest of it is told whole when anything changed)
		let (ka, kb) = (ca.path(&["stage", "kernel"]), cb.path(&["stage", "kernel"]));
		if ka != kb || !lists_same(&a.lists[3], &b.lists[3]) {
			match kb {
				Some(k) => {
					let mut whole = k.clone();
					if let Some(names) = &b.lists[3] {
						whole.set("names", Value::Arr(names.iter().map(|r| (**r).clone()).collect()));
					}
					stage.push(("kernel".to_string(), whole));
				}
				None => return None,
			}
		}
		if !stage.is_empty() {
			out.push(Change::Stage { fields: Value::Obj(stage) });
		}
		records(&a.lists[0], &b.lists[0], Collection::Objects, &mut out)?;
		records(&a.lists[1], &b.lists[1], Collection::Characters, &mut out)?;
		records(&a.lists[2], &b.lists[2], Collection::Shots, &mut out)?;
		if project.as_obj().map(|f| !f.is_empty()).unwrap_or(false) {
			out.push(Change::Project { fields: project });
		}
	} else {
		if !lists_same(&a.lists[3], &b.lists[3]) {
			let ca = scene_of(&a.rest, a.scene)?;
			let mut whole = ca.path(&["stage", "kernel"])?.clone();
			if let Some(names) = &b.lists[3] {
				whole.set("names", Value::Arr(names.iter().map(|r| (**r).clone()).collect()));
			}
			out.push(Change::Stage { fields: Value::obj(vec![("kernel", whole)]) });
		}
		records(&a.lists[0], &b.lists[0], Collection::Objects, &mut out)?;
		records(&a.lists[1], &b.lists[1], Collection::Characters, &mut out)?;
		records(&a.lists[2], &b.lists[2], Collection::Shots, &mut out)?;
	}
	Some(out)
}

fn lists_same(a: &Option<Records>, b: &Option<Records>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(a), Some(b)) => Arc::ptr_eq(a, b) || (a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| Arc::ptr_eq(x, y) || x == y)),
		_ => false,
	}
}

fn records(a: &Option<Records>, b: &Option<Records>, collection: Collection, out: &mut Vec<Change>) -> Option<()> {
	if lists_same(a, b) {
		return Some(());
	}
	let empty: Records = Arc::new(vec![]);
	let (la, lb) = (a.as_ref().unwrap_or(&empty), b.as_ref().unwrap_or(&empty));
	let ids_a: Vec<&str> = la.iter().map(|r| r.get("id").and_then(Value::as_str)).collect::<Option<Vec<_>>>()?;
	let ids_b: Vec<&str> = lb.iter().map(|r| r.get("id").and_then(Value::as_str)).collect::<Option<Vec<_>>>()?;
	for (k, id) in ids_a.iter().enumerate() {
		if ids_a[k + 1..].contains(id) {
			return None; // two records with one id: not told by id
		}
	}
	for (k, id) in ids_b.iter().enumerate() {
		if ids_b[k + 1..].contains(id) {
			return None;
		}
	}
	for id in &ids_a {
		if !ids_b.contains(id) {
			out.push(Change::Record { collection, id: id.to_string(), record: None });
		}
	}
	for (r, id) in lb.iter().zip(ids_b.iter()) {
		let before = la.iter().zip(ids_a.iter()).find(|(_, i)| *i == id).map(|(r, _)| r);
		let same = before.map(|o| Arc::ptr_eq(o, r) || **o == **r).unwrap_or(false);
		if !same {
			out.push(Change::Record { collection, id: id.to_string(), record: Some((**r).clone()) });
		}
	}
	if ids_a != ids_b {
		out.push(Change::Order { collection, ids: ids_b.iter().map(|s| s.to_string()).collect() });
	}
	Some(())
}

/// Apply changes to a document, as a follower does: a record is replaced where it is or added last, then put in
/// the order an `Order` change names; fields are set (a new field goes last).
pub fn apply(doc: &mut Document, changes: &[Change]) {
	for change in changes {
		match change {
			Change::Project { fields } => {
				for (k, v) in fields.as_obj().unwrap_or(&[]) {
					doc.root.set(k, v.clone());
				}
			}
			Change::Stage { fields } => {
				if let Some(stage) = doc.scene_mut().and_then(|s| s.get_mut("stage")) {
					for (k, v) in fields.as_obj().unwrap_or(&[]) {
						stage.set(k, v.clone());
					}
				}
			}
			Change::ShotDocument { fields } => {
				if let Some(scene) = doc.scene_mut() {
					if scene.get("shotDocument").map(Value::is_null).unwrap_or(true) {
						scene.set("shotDocument", Value::Obj(vec![]));
					}
					if let Some(sd) = scene.get_mut("shotDocument") {
						for (k, v) in fields.as_obj().unwrap_or(&[]) {
							sd.set(k, v.clone());
						}
						if sd.get("shots").is_none() {
							sd.set("shots", Value::Arr(vec![]));
						}
					}
				}
			}
			Change::Record { collection, id, record } => {
				if let Some(list) = list_mut(doc, *collection) {
					let at = list.iter().position(|r| r.get("id").and_then(Value::as_str) == Some(id));
					match (at, record) {
						(Some(i), Some(r)) => list[i] = r.clone(),
						(None, Some(r)) => list.push(r.clone()),
						(Some(i), None) => {
							list.remove(i);
						}
						(None, None) => {}
					}
				}
			}
			Change::Order { collection, ids } => {
				if let Some(list) = list_mut(doc, *collection) {
					let mut taken = std::mem::take(list);
					let mut ordered = Vec::with_capacity(taken.len());
					for id in ids {
						if let Some(i) = taken.iter().position(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
							ordered.push(taken.remove(i));
						}
					}
					ordered.extend(taken);
					*list = ordered;
				}
			}
		}
	}
}

fn list_mut(doc: &mut Document, collection: Collection) -> Option<&mut Vec<Value>> {
	let scene = doc.scene_mut()?;
	let path: &[&str] = match collection {
		Collection::Objects => &["objects"],
		Collection::Characters => &["stage", "characters"],
		Collection::Shots => &["shotDocument", "shots"],
	};
	if collection == Collection::Shots && scene.get("shotDocument").map(Value::is_null).unwrap_or(true) {
		return None;
	}
	path_mut(scene, path).and_then(Value::as_arr_mut)
}

/// A change in its JSON form (CONTRACT.md 7.2).
pub fn change_to_value(change: &Change) -> Value {
	match change {
		Change::Record { collection, id, record } => Value::obj(vec![("in", Value::str(collection.as_str())), ("id", Value::str(id.clone())), ("record", record.clone().unwrap_or(Value::Null))]),
		Change::Order { collection, ids } => Value::obj(vec![("in", Value::str(collection.as_str())), ("order", Value::Arr(ids.iter().map(|i| Value::str(i.clone())).collect()))]),
		Change::Stage { fields } => Value::obj(vec![("in", Value::str("stage")), ("fields", fields.clone())]),
		Change::ShotDocument { fields } => Value::obj(vec![("in", Value::str("shotDocument")), ("fields", fields.clone())]),
		Change::Project { fields } => Value::obj(vec![("in", Value::str("project")), ("fields", fields.clone())]),
	}
}

/// The inverse of `change_to_value`.
pub fn change_from_value(v: &Value) -> Option<Change> {
	let place = v.get("in")?.as_str()?;
	match place {
		"stage" => Some(Change::Stage { fields: v.get("fields")?.clone() }),
		"shotDocument" => Some(Change::ShotDocument { fields: v.get("fields")?.clone() }),
		"project" => Some(Change::Project { fields: v.get("fields")?.clone() }),
		_ => {
			let collection = Collection::parse(place)?;
			if let Some(order) = v.get("order") {
				return Some(Change::Order { collection, ids: order.as_arr()?.iter().map(|i| i.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()? });
			}
			let record = v.get("record")?;
			Some(Change::Record { collection, id: v.get("id")?.as_str()?.to_string(), record: if record.is_null() { None } else { Some(record.clone()) } })
		}
	}
}

/// The changes from `a` to `b` checked by applying them: `None` unless applying them to `a`'s document gives
/// exactly `b`'s (fields and their order), so a journal replays byte for byte.
pub fn exact_diff(a: &Snap, b: &Snap) -> Option<Vec<Change>> {
	let changes = diff(a, b)?;
	let mut doc = a.document();
	apply(&mut doc, &changes);
	if doc == b.document() {
		Some(changes)
	} else {
		None
	}
}
