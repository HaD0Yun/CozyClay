//! src/lowvis/pi/outline.mjs (39 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_outline
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::pi::render::{Cam, Cell, Item};
use cc_motion::math::{cos, q_rotate, sin, V3};
use cc_motion::rig::rig;

const CORNERS: [[f64; 3]; 8] = [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]];

/// A world-space line drawn only where nothing nearer is; a line with an end behind the camera is left out.
fn edge(cell: &mut Cell, a: V3, b: V3, color: [f64; 3], width: f64) {
	let (Some(p), Some(q)) = (cell.project(a), cell.project(b)) else { return };
	let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
	let l = hypot(&[dx, dy]);
	if l < 1e-6 || l > 1e5 {
		return;
	}
	let (nx, ny) = (-dy / l * width / 2.0, dx / l * width / 2.0);
	let pts = [[p[0] + nx, p[1] + ny, p[2]], [q[0] + nx, q[1] + ny, q[2]], [q[0] - nx, q[1] - ny, q[2]], [p[0] - nx, p[1] - ny, p[2]]];
	let (w, h) = (cell.w, cell.h);
	let zb = &cell.zb;
	let rgb = &mut cell.rgb;
	let color = color.map(crate::pi::render::u8js);
	crate::pi::render::fill(w, h, &pts, &mut |i, wv| {
		if wv >= zb[i] as f64 * 0.999 {
			crate::pi::render::write_rgb(rgb, i, color);
		}
	});
}
/// propEdges(cell, cam, it, color, width).
pub fn prop_edges_r(cell: &mut Cell, cam: &Cam, it: &Item, color: [f64; 3], width: f64) {
	if it.ball {
		let r = it.size[0] / 2.0;
		let ring = |u: V3, v: V3| -> Vec<V3> {
			(0..32).map(|k| {
				let a = k as f64 / 32.0 * 2.0 * std::f64::consts::PI;
				[0, 1, 2].map(|i| it.c[i] + r * (u[i] * cos(a) + v[i] * sin(a)))
			}).collect()
		};
		for pts in [ring(cam.right, cam.up), ring([1.0, 0.0, 0.0], [0.0, 0.0, 1.0])] {
			for k in 0..pts.len() {
				edge(cell, pts[k], pts[(k + 1) % pts.len()], color, width);
			}
		}
		return;
	}
	let corner: Vec<V3> = CORNERS.iter().map(|k| {
		let w = q_rotate(it.q, [k[0] * it.size[0] / 2.0, k[1] * it.size[1] / 2.0, k[2] * it.size[2] / 2.0]);
		[it.c[0] + w[0], it.c[1] + w[1], it.c[2] + w[2]]
	}).collect();
	for a in 0..8 {
		for b in a + 1..8 {
			if (0..3).filter(|k| CORNERS[a][*k] != CORNERS[b][*k]).count() == 1 {
				edge(cell, corner[a], corner[b], color, width);
			}
		}
	}
}
/// jointPoints(clip, frames, focus): flat xyz.
pub fn joint_points_r(clip: &JsVal, frames: &[f64], focus: &[JsVal]) -> Vec<f64> {
	let mut pts = Vec::new();
	let chars = items(&get(clip, "characters"));
	for e in focus.iter().filter(|e| matches!(e, JsVal::Obj(_) | JsVal::Arr(_) | JsVal::Null)) {
		let (joint, of) = (get(e, "joint"), get(e, "of"));
		let Some(c) = chars.iter().find(|ch| same(&get(ch, "id"), &of)) else { continue };
		let jn = joint.str().and_then(|x| rig().index(x)).map(|x| x as i64).unwrap_or(-1);
		let r = 0.12 * num_or(&get(c, "scale"), 1.0);
		let pos = get(c, "pos");
		for &f in frames {
			let o = (f as i64 * 17 + jn) * 3;
			let g = |i: i64| if i < 0 { f64::NAN } else { at_n(&pos, i as usize) };
			for k in 0..8 {
				pts.push(g(o) + if k & 1 != 0 { r } else { -r });
				pts.push(g(o + 1) + if k & 2 != 0 { r } else { -r });
				pts.push(g(o + 2) + if k & 4 != 0 { r } else { -r });
			}
		}
	}
	pts
}

/// `propEdges(cell, cam, it, color, width)`: drawn on a render cell (render.rs Cell), no JS value form.
pub fn prop_edges(cell: &JsVal, cam: &JsVal, it: &JsVal, color: &JsVal, width: &JsVal) -> Res<JsVal> {
	throw("propEdges draws on a render cell: call prop_edges_r".into())
}

/// `jointPoints(clip, frames, focus)`.
pub fn joint_points(clip: &JsVal, frames: &JsVal, focus: &JsVal) -> Res<JsVal> {
	Ok(nums(&joint_points_r(clip, &items(frames).iter().map(num).collect::<Vec<_>>(), &items(focus))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("jointPoints", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let frames: JsVal = call.arg(1);
			let focus: JsVal = call.arg(2);
			let result_ = joint_points(&clip, &frames, &focus);
			call.done(result_)
		}),
	]
}
