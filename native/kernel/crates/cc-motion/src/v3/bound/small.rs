//! The small seam traits, implemented for their real types here: qa/seam_b `Sk` for qa/host's skeleton, fix/ext
//! `QaView` for runMotionQa's answer (qa/index.rs QaResult), edit_lanes `ArmLandscape` for arm-orient.js landscape's
//! answer (compiler/arm_orient.rs Landscape).
use super::super::compiler::arm_orient::Landscape;
use super::super::compiler::math::V3;
use super::super::edit_lanes::ArmLandscape;
use super::super::fix::ext::{QaGroup, QaView};
use super::super::qa::com::SEGMENT_FRACTIONS;
use super::super::qa::host::Skeleton as QaSkeleton;
use super::super::qa::index::QaResult;
use super::super::qa::seam_b::{Sk, M3};
use crate::js::JsVal;

impl Sk for QaSkeleton {
	fn index(&self, name: &str) -> Option<usize> {
		self.i(name)
	}
	fn parent(&self, b: usize) -> Option<usize> {
		match self.parent.get(b) {
			Some(&p) if p >= 0 => Some(p as usize),
			_ => None,
		}
	}
	fn names_len(&self) -> usize {
		self.names.len()
	}
	fn rest_world_pos(&self, b: usize) -> V3 {
		self.rest_world_pos[b]
	}
	fn rest_world_rot(&self, b: usize) -> M3 {
		self.rest_world_rot[b]
	}
	fn segment_fractions(&self) -> Vec<(String, String, String, f64)> {
		SEGMENT_FRACTIONS.iter().map(|(id, a, b, m)| (id.to_string(), a.to_string(), b.to_string(), *m)).collect()
	}
}

impl QaView for QaResult {
	fn groups(&self) -> Vec<QaGroup> {
		self.groups.iter().map(|g| QaGroup { kind: g.kind.clone(), subject: g.subject.clone(), severity: g.severity }).collect()
	}
	/// qa.goals ?? []: [name, ok] of each result.
	fn goals(&self) -> Vec<(String, bool)> {
		let Some(JsVal::Arr(rows)) = &self.goals else { return Vec::new() };
		rows.iter().map(|r| (r.get("name").str().unwrap_or_default().to_string(), r.get("ok").bool().unwrap_or(false))).collect()
	}
}

impl ArmLandscape for Landscape {
	fn at(&self, th: f64) -> (V3, V3, f64) {
		let p = Landscape::at(self, th);
		(p.pv, p.elbow, p.cost)
	}
	fn miss(&self) -> f64 {
		self.miss
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::bound::conv::qa_skeleton;
	use crate::v3::compiler::skeleton::{create_skeleton_text, shipped_rig};

	#[test]
	fn the_qa_skeleton_reads_as_sk() {
		let sk = qa_skeleton(&create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap());
		let hips = sk.index("Hips").unwrap();
		assert_eq!(Sk::parent(&sk, hips), None);
		let spine = sk.index("Spine").unwrap();
		assert_eq!(Sk::parent(&sk, spine), Some(hips));
		assert_eq!(sk.segment_fractions().len(), SEGMENT_FRACTIONS.len());
	}
}
