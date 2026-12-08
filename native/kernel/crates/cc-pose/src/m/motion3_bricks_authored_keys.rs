//! Port of `src/motion3/bricks/authored-keys.js` (38 lines at 7ce50923), lane pose-take: Pose-mode keys -> the
//! authored motion spec motion.fill fills. A keyed frame is a compiler frame state { P, R } placed at its placement
//! key; its channels come from the same two conversions the fill uses (reverse: X Bot frame -> SOMA pose, forward: SOMA
//! joints -> channels). A gap longer than one model call (46 frames) gets one more authored key at its middle, again
//! until every gap fits.
use super::motion3_bricks_forward::{channels_tval, frame_channels, round_channels, Ch, Channels};
use super::motion3_bricks_reverse::{index_of, soma_pose, state_of};
use super::motion3_bricks_soma::m3::{add, apply, mul, ry, M, V};
use super::motion3_bricks_soma::to_cozy_point;
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use cc_doc::math;

const FILL_GAP_MAX: f64 = 46.0;

/// `placeState(s, { x, z, rot })`: a frame state in the character's space, placed at { x, z, rot }.
pub fn place_state(p: &[V], r: &[M], x: f64, z: f64, rot: f64) -> (Vec<V>, Vec<M>) {
	let y = ry(rot);
	(p.iter().map(|q| add(apply(&y, *q), [x, 0.0, z])).collect(), r.iter().map(|m| mul(&y, m)).collect())
}

/// `authoredChannels(sk, s)`: one placed frame state -> the channels of an authored key (whole body; hands on IK).
/// None where the JS throws (a bone the skeleton has not).
pub fn authored_channels(index: &dyn Fn(&str) -> Option<usize>, p: &[V], r: &[M]) -> Option<Channels> {
	let pose = soma_pose(index, p, r)?;
	let points: Vec<V> = pose.p.into_iter().map(to_cozy_point).collect();
	let mut ch = round_channels(&frame_channels(&points));
	ch.push(("armw_l".into(), Ch::Num(1.0)));
	ch.push(("armw_r".into(), Ch::Num(1.0)));
	Some(ch)
}

/// `authoredFrames(keyed)`: the keyed frames plus the middles a long gap needs.
pub fn authored_frames(keyed: &[f64]) -> Vec<f64> {
	let mut out: Vec<f64> = Vec::new();
	for k in keyed {
		if !out.iter().any(|x| x == k || (x.is_nan() && k.is_nan())) {
			out.push(*k);
		}
	}
	out.sort_by(|a, b| (a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut i = 1;
	while i < out.len() {
		if out[i] - out[i - 1] <= FILL_GAP_MAX {
			i += 1;
			continue;
		}
		let mid = math::round((out[i - 1] + out[i]) / 2.0);
		out.insert(i, mid);
	}
	out
}

/// `authoredSpec(frames, keys, label)`: frames the timeline length; keys [{ f, set }] in frame order.
pub fn authored_spec(frames: f64, keys: &[(TVal, TVal)], label: &str) -> TVal {
	js::obj(vec![
		("schema", TVal::Str("cozyclay.motion-spec.v1".into())),
		("fps", TVal::Num(24.0)),
		("frames", TVal::Num(frames)),
		("label", TVal::Str(label.into())),
		("flow", TVal::Bool(false)),
		("keys", TVal::Arr(keys.iter().map(|(f, set)| js::obj(vec![("f", f.clone()), ("set", set.clone())])).collect())),
	])
}
pub const AUTHORED_LABEL: &str = "pose keys (MotionBricks fill)";

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("authoredChannels", |c: &mut Call| -> Res<TVal> {
		let (p, r) = state_of(c.arg(1));
		authored_channels(&index_of(c.arg(0)), &p, &r).map(|ch| channels_tval(&ch)).ok_or_else(|| js::type_error("Cannot read properties of undefined"))
	}),
	("authoredFrames", |c: &mut Call| -> Res<TVal> {
		let keyed: Vec<f64> = js::arr(c.arg(0)).iter().map(TVal::num).collect();
		Ok(TVal::Arr(authored_frames(&keyed).into_iter().map(TVal::Num).collect()))
	}),
	("authoredSpec", |c: &mut Call| -> Res<TVal> {
		let keys: Vec<(TVal, TVal)> = js::arr(c.arg(1)).iter().map(|k| (k.get("f").clone(), k.get("set").clone())).collect();
		let label = if *c.arg(2) == TVal::Undef { AUTHORED_LABEL.to_string() } else { js::text(c.arg(2)) };
		Ok(authored_spec(trace::num(c.arg(0)), &keys, &label))
	}),
];
