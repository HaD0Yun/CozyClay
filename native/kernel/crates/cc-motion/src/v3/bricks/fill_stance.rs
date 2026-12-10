//! Port of src/motion3/bricks/fill-stance.js: the standing foot of a step stays put inside a fill. A foot keyed at the
//! same spot and heading at both ends of a gap is the author's support for that gap: its ankle and angles run straight
//! between the gap's two ends. The foot the author moves keeps the model's path and lift, but turns the short way
//! between the two ends, and its toe-down stops at MAX_PITCH.
use super::{get, gn, hypot, kf, kset, lerp, num, put, vec3, Ch, Dense};
use cc_doc::math;
use cc_doc::Value;

const NEAR: f64 = 0.01;
const TURN: f64 = 1.0;
const MAX_PITCH: f64 = 40.0;

fn ease(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

/// `keyed(authored, f, ch)`: the last authored key at frame f that sets ch, its value.
fn keyed<'a>(authored: &'a [Value], f: f64, ch: &str) -> Option<&'a Value> {
	authored.iter().filter(|k| kf(k) == f && kset(k, ch).is_some()).last().and_then(|k| kset(k, ch))
}

/// `holdStance(dense, fa, fb, authored)`: dense the fill's rows for frames fa..fb; changed in place.
pub fn hold_stance(dense: &mut Dense, fa: f64, fb: f64, authored: &[Value]) {
	let rows = &mut dense.rows;
	if rows.is_empty() {
		return;
	}
	let last = rows.len() - 1;
	let u_of = |i: usize| if last > 0 { i as f64 / last as f64 } else { 0.0 };
	for k in ["l", "r"] {
		let (a, b) = (keyed(authored, fa, &format!("foot_{k}")), keyed(authored, fb, &format!("foot_{k}")));
		let yaw_of = |f: f64| keyed(authored, f, &format!("fyaw_{k}")).filter(|v| !matches!(v, Value::Null)).map(num).unwrap_or(0.0);
		let still = matches!((a, b), (Some(Value::Arr(_)), Some(Value::Arr(_)))) && {
			let (a, b) = (vec3(a.unwrap()), vec3(b.unwrap()));
			hypot(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]]) <= NEAR
		} && (yaw_of(fa) - yaw_of(fb)).abs() <= TURN;
		if !still {
			let (y, p) = (format!("fyaw_{k}"), format!("fpitch_{k}"));
			let (s, e) = (gn(&rows[0], &y), gn(&rows[last], &y));
			if let (Some(s), Some(e)) = (s.filter(|x| x.is_finite()), e.filter(|x| x.is_finite())) {
				let d = e - s - 360.0 * math::round((e - s) / 360.0);
				for (i, row) in rows.iter_mut().enumerate() {
					put(row, &y, Ch::Num(s + d * ease(u_of(i))));
				}
			}
			for row in rows.iter_mut() {
				if gn(row, &p).is_some_and(|x| x > MAX_PITCH) {
					put(row, &p, Ch::Num(MAX_PITCH));
				}
			}
			continue;
		}
		for ch in [format!("foot_{k}"), format!("fyaw_{k}"), format!("fpitch_{k}")] {
			let (Some(s), Some(e)) = (get(&rows[0], &ch).cloned(), get(&rows[last], &ch).cloned()) else { continue };
			for (i, row) in rows.iter_mut().enumerate() {
				put(row, &ch, lerp(&s, &e, u_of(i)));
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn row(foot: [f64; 3], yaw: f64, pitch: f64) -> super::super::Channels {
		vec![("foot_l".into(), Ch::Vec(foot)), ("fyaw_l".into(), Ch::Num(yaw)), ("fpitch_l".into(), Ch::Num(pitch))]
	}

	#[test]
	fn a_planted_foot_runs_straight_and_a_moving_one_turns_the_short_way() {
		let authored = parse(r#"[{"f":0,"set":{"foot_l":[0,0.087,0],"fyaw_l":10}},{"f":4,"set":{"foot_l":[0,0.087,0.005],"fyaw_l":10.5}}]"#).unwrap();
		let mut dense = Dense { rows: (0..5).map(|i| row([0.0, 0.1 + i as f64 * 0.1, 0.0], 0.0, 0.0)).collect(), holds: None };
		dense.rows[4] = row([0.0, 0.087, 0.005], 10.0, 50.0);
		hold_stance(&mut dense, 0.0, 4.0, authored.as_arr().unwrap());
		let foot = super::super::gv(&dense.rows[2], "foot_l").unwrap();
		assert!((foot[1] - 0.0935).abs() < 1e-12 && (foot[2] - 0.0025).abs() < 1e-12, "{foot:?}");
		assert_eq!(gn(&dense.rows[2], "fpitch_l"), Some(25.0));
		// the author moves the foot: the heading eases the short way round, the pitch stops at 40
		let moving = parse(r#"[{"f":0,"set":{"foot_l":[0,0.087,0]}},{"f":4,"set":{"foot_l":[0.5,0.087,0]}}]"#).unwrap();
		let mut dense = Dense { rows: (0..5).map(|_| row([0.0, 0.1, 0.0], 170.0, 0.0)).collect(), holds: None };
		dense.rows[4] = row([0.5, 0.1, 0.0], -170.0, 60.0);
		hold_stance(&mut dense, 0.0, 4.0, moving.as_arr().unwrap());
		assert_eq!(gn(&dense.rows[2], "fyaw_l"), Some(180.0));
		assert_eq!(gn(&dense.rows[4], "fyaw_l"), Some(190.0));
		assert_eq!(gn(&dense.rows[4], "fpitch_l"), Some(40.0));
	}
}
