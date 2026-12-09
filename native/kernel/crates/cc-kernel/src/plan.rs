//! Where the plan looks: the footprint the kernel's plan was fitted to, kept when the plan moved from the CPU box
//! renderer (crate cc-render, deleted) to the Studio's picture drawn from above on the GPU (lane plan-picture). The
//! same records as before set the frame, so a plan of a document frames the same floor it framed: the measured set
//! (each interpreted object's boxes, a sculpt a human project reads by its bounding box), each shown box person,
//! everything a route or a carry moves at the frame, and the rig figures' part boxes at the frame.

use cc_doc::model::{Document, Form};
use cc_doc::KernelResult;
use cc_measure::body::{PartSolid, World};
use cc_measure::geom::SolidBox;
use cc_measure::path;
use cc_measure::set::Set;

/// The boxes the plan is fitted to at `frame` (cc-render's `scene_at`, without the colours).
fn boxes_at(doc: &Document, frame: u32) -> KernelResult<Vec<(String, SolidBox)>> {
	// a box project's rig rows are carried, not read (CONTRACT.md 2): its set is round 1's
	let world = if doc.form() == Form::Human { Some(World::of(doc)?) } else { None };
	// an object a take moves stands where the take puts it at this frame, and is left out on a frame it hides it
	let mut out: Vec<(String, SolidBox)> = match &world {
		Some(world) => world.set_at(frame).boxes.iter().map(|b| (b.id.clone(), b.solid.clone())).collect(),
		None => Set::of(doc).boxes.iter().map(|b| (b.id.clone(), b.solid.clone())).collect(),
	};
	for c in doc.characters().into_iter().filter(|c| c.is_box_person() && !c.hidden) {
		let place = path::root_path(&c, frame as f64);
		if let Some(solid) = path::person_solid(&place, path::scale_of(&c)) {
			out.push((c.id.clone(), solid));
		}
	}
	for b in cc_measure::travel::boxes_at(doc, frame as f64) {
		out.push((b.id.clone(), b.solid));
	}
	for (id, carry) in cc_measure::travel::riders_at(doc, frame as f64) {
		for d in out.iter_mut().filter(|d| d.0 == id) {
			if let Some(solid) = cc_measure::travel::carried_solid(&d.1, &carry) {
				d.1 = solid;
			}
		}
	}
	if let Some(world) = &world {
		for body in &world.bodies {
			// a body the kernel does not read is in notMeasured; its figure is drawn but does not set the frame
			let Ok(parts) = cc_body::boxes_at(doc, body, frame) else { continue };
			for p in parts {
				let part = cc_body::PartBox { name: p.name.clone(), joint: 0, centre: p.centre, quat: p.quat, half: p.half };
				if let Some(solid) = PartSolid::of(&part).solid() {
					out.push((body.id.clone(), solid));
				}
			}
		}
	}
	Ok(out)
}

/// The plan's frame at `frame` for a `width x height` picture: `[centre x, centre z, half width, half height]` in metres
/// on the floor. The boxes' footprint with a 10 % margin on each side, at least 2 m across, fitted to the picture
/// (cc-render's `plan_fit`): +x to the right, +z toward the bottom. With nothing to fit, 4 m around the origin.
pub fn plan_frame(doc: &Document, frame: u32, width: u32, height: u32) -> KernelResult<[f64; 4]> {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for (_, solid) in boxes_at(doc, frame)? {
		let (a, b) = solid.aabb();
		for k in 0..3 {
			lo[k] = lo[k].min(a[k]);
			hi[k] = hi[k].max(b[k]);
		}
	}
	if !lo[0].is_finite() {
		lo = [-2.0, 0.0, -2.0];
		hi = [2.0, 0.0, 2.0];
	}
	let (cx, cz) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
	let (sx, sz) = ((hi[0] - lo[0]).max(2.0) * 1.2, (hi[2] - lo[2]).max(2.0) * 1.2);
	let per = (sx / width as f64).max(sz / height as f64);
	Ok([cx, cz, per * width as f64 / 2.0, per * height as f64 / 2.0])
}
