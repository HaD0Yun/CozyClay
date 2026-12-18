//! A measurement double for the kernel's own tests (shared by the native tests and the wasm example): plain rules
//! over the document's numbers, no claim to be the measure lane's facts. It lets an eval, an observation, a patch
//! and a journal run end to end while cc-measure is built in its own lane.

use cc_doc::math;
use cc_doc::model::{CharacterRecord, Document, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{KernelResult, Value};
use cc_kernel::Measure;
use cc_measure::{Fact, FactKind, MeasureOptions};

pub struct DoubleProbe;
pub struct DoubleMeasure;

fn top_under(doc: &Document, x: f64, z: f64) -> Option<(f64, String)> {
	let mut best: Option<(f64, String)> = None;
	for o in doc.objects().into_iter().filter(|o| o.interpreted() && !o.hidden) {
		let (w, d) = o.footprint.unwrap_or((0.0, 0.0));
		if (x - o.x).abs() <= w / 2.0 && (z - o.z).abs() <= d / 2.0 {
			let top = o.y + o.height.unwrap_or(0.0);
			if best.as_ref().map(|b| top > b.0).unwrap_or(true) {
				best = Some((top, o.id.clone()));
			}
		}
	}
	best
}

impl SceneProbe for DoubleProbe {
	fn rest_height(&self, doc: &Document, posture: Posture, x: f64, z: f64, _heading: f64, _scale: f64) -> KernelResult<Rest> {
		if posture == Posture::Stand {
			return Ok(Rest { y: 0.0, on: None });
		}
		Ok(match top_under(doc, x, z) {
			Some((top, id)) => Rest { y: math::round_to(top, 2), on: Some(id) },
			None => Rest { y: 0.0, on: None },
		})
	}
	fn placement_at(&self, c: &CharacterRecord, frame: f64) -> KernelResult<Placement> {
		let mut p = Placement { x: c.x, y: c.y, z: c.z, heading: c.rot, posture: c.posture };
		for w in c.waypoints.iter().filter(|w| w.frame <= frame) {
			p = Placement { x: w.x, y: w.y.unwrap_or(0.0), z: w.z, heading: w.heading.unwrap_or(p.heading), posture: w.posture.unwrap_or(p.posture) };
		}
		Ok(p)
	}
	fn person_bounds(&self, c: &CharacterRecord, frame: f64) -> KernelResult<Aabb> {
		let p = self.placement_at(c, frame)?;
		let (lo, hi) = match p.posture {
			Posture::Stand => ([-0.25, 0.0, -0.11], [0.25, 1.7, 0.11]),
			Posture::Sit => ([-0.25, 0.0, -0.11], [0.25, 0.9, 0.11]),
			Posture::Lie => ([-0.25, 0.0, 0.0], [0.25, 0.22, 1.7]),
		};
		let a = math::rad(p.heading);
		let (cos, sin) = (math::cos(a), math::sin(a));
		let mut b = Aabb { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] };
		for lx in [lo[0], hi[0]] {
			for ly in [lo[1], hi[1]] {
				for lz in [lo[2], hi[2]] {
					let (lx, ly, lz) = (lx * c.scale, ly * c.scale, lz * c.scale);
					let w = [p.x + lx * cos + lz * sin, p.y + ly, p.z - lx * sin + lz * cos];
					for i in 0..3 {
						b.min[i] = b.min[i].min(w[i]);
						b.max[i] = b.max[i].max(w[i]);
					}
				}
			}
		}
		Ok(b)
	}
}

impl Measure for DoubleMeasure {
	fn facts(&self, doc: &Document, _options: &MeasureOptions) -> KernelResult<Vec<Fact>> {
		let last = doc.frame_count() - 1;
		let mut out = Vec::new();
		for c in doc.characters().into_iter().filter(|c| c.is_box_person()) {
			let kind = if c.y > 0.0 || !c.waypoints.is_empty() { FactKind::Support } else { FactKind::Clear };
			out.push(Fact { kind, subject: c.id.clone(), frames: (0, last), text: format!("rests at y {} with {} pins", cc_doc::json::fmt_number(c.y), c.waypoints.len()), data: Value::obj(vec![("y", Value::num(c.y))]) });
		}
		for o in doc.objects().into_iter().filter(|o| o.interpreted() && o.y > 0.0) {
			out.push(Fact { kind: FactKind::Parts, subject: o.id.clone(), frames: (0, last), text: format!("lifted {} m", cc_doc::json::fmt_number(o.y)), data: Value::obj(vec![("floating", Value::Arr(vec![])), ("hidden", Value::Arr(vec![])), ("below", Value::Arr(vec![]))]) });
		}
		for s in doc.shots() {
			out.push(Fact { kind: FactKind::Size, subject: s.id.clone(), frames: (s.start_frame as u32, s.end_frame as u32), text: format!("reads as {} keys", s.camera_keys.len()), data: Value::obj(vec![("derivedSize", Value::str("wide shot"))]) });
		}
		for u in doc.uninterpreted() {
			out.push(Fact { kind: FactKind::NotMeasured, subject: u.id, frames: (0, last), text: u.reason, data: Value::Null });
		}
		Ok(out)
	}
}

/// A kernel whose new sessions measure through the double.
pub fn double_kernel() -> cc_kernel::Kernel {
	let mut k = cc_kernel::Kernel::new();
	k.set_measure_factory(|| (Box::new(DoubleMeasure) as Box<dyn Measure>, Box::new(DoubleProbe) as Box<dyn SceneProbe>));
	k
}
