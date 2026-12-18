//! A scene's shot document of version 7 read as the Studio reads it (src/shot-authoring.js
//! readShotAuthoringDocument): a body of version 3 to 7 goes through the same repair as a version 8 body
//! (repairShared, repairShots) and is written back as version 8, its status "migrated". A version 7 body holds no
//! field a version 8 body does not (v7 already dropped the storyboard fields; the rail dolly cap v8 lifted is not
//! copied by repairCamera, so a version 8 body never holds it either). The kernel takes a version 8 body as it is
//! (cc-doc model.rs), so reading version 7 is: the same body, stamped version 8.
//!
//! Versions 1 to 6 are not read here: 1 and 2 build their shots from older camera fields, under 4 the frames are
//! rescaled from a 20 fps clock, and 4 to 6 may still carry the storyboard fields repairShots drops. None is in the
//! corpus; the kernel keeps refusing them with its words.
use crate::json::Value;

/// src/shot-authoring.js SHOT_AUTHORING_VERSION.
pub use crate::model::SHOT_DOCUMENT_VERSION as SHOT_AUTHORING_VERSION;
/// The older body this reader takes.
pub const READ_VERSION: f64 = 7.0;

/// Every scene's shot document of version 7 in the project `root`, read as version 8. Answers how many it read.
pub fn read_version_7(root: &mut Value) -> usize {
	let Some(list) = root.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut) else { return 0 };
	let mut read = 0;
	for scene in list.iter_mut() {
		let Some(doc) = scene.get_mut("shotDocument") else { continue };
		if doc.get("version").and_then(Value::as_f64) == Some(READ_VERSION) && doc.get("shots").and_then(Value::as_arr).is_some() {
			doc.set("version", Value::Num(SHOT_AUTHORING_VERSION));
			read += 1;
		}
	}
	read
}

#[cfg(test)]
mod tests {
	use super::*;

	fn project(version: f64, shots: Value) -> Value {
		crate::json::parse(&format!(r#"{{"scenes":{{"scenes":[{{"id":"a","shotDocument":{{"version":{version},"frameCount":96,"waypoints":[],"shots":{}}}}}]}}}}"#, shots.to_json())).unwrap()
	}

	#[test]
	fn reads_seven_only() {
		let mut v7 = project(7.0, Value::Arr(vec![]));
		assert_eq!(read_version_7(&mut v7), 1);
		assert_eq!(v7.get("scenes").unwrap().get("scenes").unwrap().as_arr().unwrap()[0].get("shotDocument").unwrap().get("version").and_then(Value::as_f64), Some(8.0));
		for v in [6.0, 8.0, 9.0] {
			let mut p = project(v, Value::Arr(vec![]));
			assert_eq!(read_version_7(&mut p), 0);
		}
		// a body without a shot list is corrupt to the Studio: left as it is
		let mut bad = project(7.0, Value::Null);
		assert_eq!(read_version_7(&mut bad), 0);
	}
}
