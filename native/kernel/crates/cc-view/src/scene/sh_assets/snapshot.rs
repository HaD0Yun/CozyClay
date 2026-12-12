//! The desktop stage and the export renderer run on different threads. Pin a
//! frame's model and texture references together, including their slot numbers.
//! An edit on the stage can replace or forget an asset while a movie encodes.
use super::{HashMap, Held, Shared, Texture, Value, HELD, SLOTS};

/// A missing stage or a rejected upload must leave the export to the page.
/// Avoid silently substituting placeholder geometry for an imported object.
pub fn missing_asset(scene: &Value) -> Option<&str> {
	let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or_default();
	let cast = scene.get("stage").and_then(|s| s.get("characters")).and_then(Value::as_arr).unwrap_or_default();
	HELD.with(|held| {
		let held = held.borrow();
		for actor in cast {
			if actor.get("hidden").and_then(Value::as_bool) == Some(true) { continue; }
			let Some(id) = actor.get("rigImport").and_then(|r| r.get("assetId")).and_then(Value::as_str) else { continue };
			// Imported characters use a clay material independent of the file's textures.
			if !matches!(held.get(id), Some(Held::Model { .. })) { return Some(id); }
		}
		objects.iter().find_map(|object| {
			let id = object.get("assetId")?.as_str().filter(|s| !s.is_empty())?;
			let ready = match object.get("renderer")?.as_str()? {
				"mesh" => matches!(held.get(id), Some(Held::Model { textures, .. }) if textures.iter().all(Option::is_some)),
				"cutout" => matches!(held.get(id), Some(Held::Picture(_))),
				_ => true,
			};
			(!ready).then_some(id)
		})
	})
}

#[derive(Default)]
pub struct Snapshot {
	held: HashMap<String, Held>,
	slots: Vec<Option<Shared<Texture>>>,
}

impl Snapshot {
	/// Capture on the render thread, in order with all the stage commands.
	pub fn capture() -> Self {
		Self { held: HELD.with(|h| h.borrow().clone()), slots: SLOTS.with(|s| s.borrow().clone()) }
	}

	fn swap(&mut self) {
		HELD.with(|h| std::mem::swap(&mut *h.borrow_mut(), &mut self.held));
		SLOTS.with(|s| std::mem::swap(&mut *s.borrow_mut(), &mut self.slots));
	}

	/// Install on the export worker for just this request. Drop also restores
	/// the worker's state if a renderer panics or a request returns early.
	pub fn with<R>(mut self, render: impl FnOnce() -> R) -> R {
		struct Restore(Snapshot);
		impl Drop for Restore {
			fn drop(&mut self) {
				self.0.swap();
			}
		}
		self.swap();
		let _restore = Restore(self);
		render()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::scene::sh_assets::{forget, put_model, put_picture, texture};

	#[test]
	fn only_visible_imported_actors_need_their_file_on_the_export_thread() {
		let actor = |hidden| Value::obj(vec![
			("model", Value::str("rig-1970409ac85587ae-auto")), ("hidden", Value::Bool(hidden)),
			("rigImport", Value::obj(vec![("assetId", Value::str("mesh-rig"))])),
		]);
		let scene = move |hidden| Value::obj(vec![("stage", Value::obj(vec![("characters", Value::Arr(vec![actor(hidden)]))]))]);
		let snapshot = Snapshot::default().with(|| {
			assert_eq!(missing_asset(&scene(true)), None);
			assert_eq!(missing_asset(&scene(false)), Some("mesh-rig"));
			put_model("mesh-rig", "model/fbx", include_bytes!("../../../../cc-shape/src/fbx/skin.fbx")).unwrap();
			Snapshot::capture()
		});
		std::thread::spawn(move || snapshot.with(|| {
			assert_eq!(missing_asset(&scene(false)), None);
		})).join().unwrap();
	}

	#[test]
	fn an_export_pins_the_old_mesh_and_picture_until_the_request_ends() {
		let snapshot = Snapshot::default().with(|| {
			put_model("mesh-1", "model/obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
			assert!(put_picture("img-1", 1, 1, &[1, 2, 3, 255]));
			let snapshot = Snapshot::capture();
			assert!(Shared::ptr_eq(snapshot.slots[0].as_ref().unwrap(), &texture(0).unwrap()));
			forget("mesh-1");
			assert!(put_picture("img-1", 1, 1, &[5, 6, 7, 255]));
			assert!(texture(0).is_none());
			snapshot
		});
		std::thread::spawn(move || {
			assert!(put_picture("worker", 1, 1, &[9, 10, 11, 255]));
			snapshot.with(|| {
				assert_eq!(&texture(0).unwrap().rgba, &[1, 2, 3, 255]);
				HELD.with(|held| {
					let h = held.borrow();
					assert!(matches!(h.get("mesh-1"), Some(Held::Model { .. })));
					assert!(matches!(h.get("img-1"), Some(Held::Picture(0))));
					assert!(!h.contains_key("worker"));
				});
			});
			assert_eq!(&texture(0).unwrap().rgba, &[9, 10, 11, 255]);
			HELD.with(|h| assert!(!h.borrow().contains_key("mesh-1")));
		}).join().unwrap();
	}
}
