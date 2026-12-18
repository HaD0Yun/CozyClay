//! Cases from the JS's own behaviour (the functions of src/motion/physics-*.js and studio-agent-motion.js on inputs
//! whose answer the formula gives).
use super::*;

fn point(floor: f64, position: V3) -> SitePoint {
	SitePoint { position, rotation: [0.0, 0.0, 0.0, 1.0], floor, vertices: 10.0, point: [position[0], floor, position[2]], patch: Vec::new() }
}

fn standing(frames: usize, slide_per_frame: f64) -> Vec<Sample> {
	(0..frames)
		.map(|f| {
			let x = f as f64 * slide_per_frame;
			Sample {
				support: vec![("leftFoot", point(0.0, [x, 0.08, 0.1])), ("rightFoot", point(0.0, [x, 0.08, -0.1]))],
				toes: vec![("leftFoot", [x, 0.02, 0.1]), ("rightFoot", [x, 0.02, -0.1])],
				knees: [170.0, 170.0],
				ground: vec![("leftFoot", 0.0), ("rightFoot", 0.0)],
				root: [x, 1.0, 0.0],
				com: Some([x, 1.0, 0.0]),
				dynamics: None,
			}
		})
		.collect()
}

/// derivative(): the local quadratic fit gives a parabola's slope and curvature exactly.
#[test]
fn derivative_of_a_parabola() {
	let fps = 24.0;
	let values: Vec<f64> = (0..20).map(|i| {
		let t = i as f64 / fps;
		3.0 * t * t + 2.0 * t + 1.0
	}).collect();
	let at = 10.0 / fps;
	assert!((derivative(&values, 10, fps, 2) - 6.0).abs() < 1e-6);
	assert!((derivative(&values, 10, fps, 1) - (6.0 * at + 2.0)).abs() < 1e-6);
	// one-sided at the clip's start
	assert!((derivative(&values, 0, fps, 2) - 6.0).abs() < 1e-6);
	// fewer than three points: 0
	assert_eq!(derivative(&values[..2], 0, fps, 1), 0.0);
}

/// quantile(): the finite values sorted, the floor index; none: 0.
#[test]
fn quantiles() {
	assert_eq!(quantile(&[3.0, f64::NAN, 1.0, 2.0], 0.5), 2.0);
	assert_eq!(quantile(&[5.0, 4.0, 3.0, 2.0, 1.0], 0.08), 1.0);
	assert_eq!(quantile(&[], 0.5), 0.0);
}

/// supportIntervals(): two feet still on the floor over the clip make one span each; a slide past the pull limit is
/// refused as a moving contact.
#[test]
fn contact_spans() {
	let still = standing(12, 0.0);
	let spans = support_intervals(&still, 24.0, &[], 0.0, None);
	assert_eq!(spans.spans.len(), 2);
	assert_eq!(spans.spans[0].id, "leftFoot:0");
	assert_eq!((spans.spans[0].start, spans.spans[0].end), (0, 11));
	assert_eq!(spans.masks[5].len(), 2);
	let metrics = physics_metrics(&still, &spans, 24.0, 0.0);
	assert_eq!(metrics.slide, 0.0);
	assert_eq!(metrics.penetration, 0.0);
	assert!(metrics.surface_measured);
	// 2 cm a frame: the speed test refuses every frame (0.48 m/s over 0.16), no span
	let sliding = standing(12, 0.02);
	assert!(support_intervals(&sliding, 24.0, &[], 0.0, None).spans.is_empty());
}

/// physicsMetrics(): a foot 1 cm under the floor is a 1 cm penetration; a planted override makes a manual span.
#[test]
fn penetration_and_overrides() {
	let mut rows = standing(6, 0.0);
	rows[3].support[0].1.floor = -0.01;
	let plant = [ContactOverride { site: "leftHand".into(), start: 0, end: 1, plant: true }];
	let spans = support_intervals(&rows, 24.0, &plant, 0.0, None);
	let metrics = physics_metrics(&rows, &spans, 24.0, 0.0);
	assert!((metrics.penetration - 0.01).abs() < 1e-12);
	assert_eq!(metrics.penetration_frame, 3);
}

/// solveSupportForces(): a body standing over its two feet needs no residual; with no patch the whole weight is left.
#[test]
fn support_forces() {
	let rows = standing(1, 0.0);
	let demand = Demand { force: [0.0, 1.0, 0.0], moment: [0.0; 3], acceleration: [0.0; 3], velocity: [0.0; 3], complete: true };
	let patches: Vec<(&str, &SitePoint)> = rows[0].support.iter().map(|(k, p)| (*k, p)).collect();
	let fit = solve_support_forces(&rows[0], &demand, &patches, 0.6, 96);
	assert!(fit.force_residual < 1e-3, "{fit:?}");
	assert_eq!(fit.loads.len(), 2);
	let none = solve_support_forces(&rows[0], &demand, &[], 0.6, 96);
	assert!((none.force_residual - 1.0).abs() < 1e-12);
}

/// createGroundSampler(): the highest top under the point not above maxY, else the floor.
#[test]
fn ground() {
	let objects = vec![Value::obj(vec![("id", Value::str("box")), ("renderer", Value::str("cube")), ("x", Value::Num(0.0)), ("z", Value::Num(0.0)), ("footprint", Value::obj(vec![("width", Value::Num(1.0)), ("depth", Value::Num(1.0))])), ("height", Value::Num(0.5))])];
	let g = Ground::new(&objects, 0.0, &[]);
	assert_eq!(g.at(0.2, 0.2, f64::INFINITY), 0.5);
	assert_eq!(g.at(0.2, 0.2, 0.4), 0.0);
	assert_eq!(g.at(2.0, 0.0, f64::INFINITY), 0.0);
}

/// The whole check on the block figure: a still take answers a receipt over its frames, refusals keep the JS's words.
#[test]
fn verify_a_still_take() {
	let frames = 8;
	let take = Value::obj(vec![
		("frames", Value::Num(frames as f64)),
		("frameCount", Value::Num(frames as f64)),
		("schema", Value::str("cozyclay.take.v3")),
		("bones", Value::Arr(vec![Value::str("Hips")])),
		("rot", Value::Arr((0..frames).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).map(Value::Num).collect())),
		("hips", Value::Arr((0..frames).flat_map(|_| [0.0, 1.0, 0.0]).map(Value::Num).collect())),
	]);
	let character = Value::obj(vec![("id", Value::str("c1")), ("model", Value::str("x-bot-tpose")), ("x", Value::Num(0.0)), ("z", Value::Num(0.0)), ("rot", Value::Num(0.0))]);
	let params = |motion: Value, range: Value| {
		Value::obj(vec![
			("id", Value::str("v1")),
			("characterId", Value::str("c1")),
			("look", Value::str("block")),
			("playhead", Value::Num(0.0)),
			("frameCount", Value::Num(frames as f64)),
			("physicsRevision", Value::Num(0.0)),
			("floor", Value::obj(vec![("model", Value::str("flat")), ("y", Value::Num(0.0))])),
			("range", range),
			("objects", Value::Arr(Vec::new())),
			("cast", Value::Arr(vec![Value::obj(vec![("character", character.clone()), ("motion", motion)])])),
		])
	};
	let answer = verify_installed_take(&params(take.clone(), Value::Null)).unwrap();
	// the bind pose's own overlaps are calibrated out (rest pair overlaps); the skin under both feet is read
	assert_eq!(answer.get("supportedCollisionFrames"), Some(&Value::Num(0.0)));
	assert_eq!(answer.get("surfaceMeasured"), Some(&Value::Bool(true)));
	assert_eq!(answer.get("evaluatedFrames"), Some(&Value::Num(frames as f64)));
	assert_eq!(answer.get("profile"), Some(&Value::str("studio-motion-v1")));
	assert_eq!(answer.get("characterId"), Some(&Value::str("c1")));
	let refused = verify_installed_take(&params(Value::Null, Value::Null)).unwrap_err();
	assert_eq!((refused.code, refused.message.as_str()), ("TARGET_NOT_READY", "The character has no installed take."));
	let range = Value::obj(vec![("startFrame", Value::Num(9.0))]);
	assert_eq!(verify_installed_take(&params(take, range)).unwrap_err().code, "INVALID_RANGE");
}

/// frameJumps: a hips pop out and back over one frame is told on both frames (size d / 2), the first one the largest.
#[test]
fn hips_pop_is_a_frame_jump() {
	let frames = 10;
	let hips: Vec<Value> = (0..frames).flat_map(|f| [if f == 4 { 0.3 } else { 0.0 }, 1.0, 0.0]).map(Value::Num).collect();
	let take = Value::obj(vec![
		("frames", Value::Num(frames as f64)),
		("frameCount", Value::Num(frames as f64)),
		("schema", Value::str("cozyclay.take.v3")),
		("bones", Value::Arr(vec![Value::str("Hips")])),
		("rot", Value::Arr((0..frames).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).map(Value::Num).collect())),
		("hips", Value::Arr(hips)),
	]);
	// a cast row as the page keeps it (a row without rot stands at a turn that is no number, as in the page)
	let character = Value::obj(vec![("id", Value::str("c1")), ("model", Value::str("x-bot-tpose")), ("x", Value::Num(0.0)), ("z", Value::Num(0.0)), ("rot", Value::Num(0.0))]);
	let params = Value::obj(vec![
		("characterId", Value::str("c1")),
		("physicsRevision", Value::Num(3.0)),
		("floor", Value::obj(vec![("model", Value::str("flat")), ("y", Value::Num(0.0))])),
		("cast", Value::Arr(vec![Value::obj(vec![("character", character), ("motion", take)])])),
	]);
	let answer = verify_installed_take(&params).unwrap();
	let jumps = answer.get("frameJumps").and_then(Value::as_arr).expect("a jump row");
	assert_eq!(jumps.len(), 1);
	assert_eq!(jumps[0].get("id"), Some(&Value::str("c1")));
	assert_eq!(jumps[0].get("frame"), Some(&Value::Num(4.0)));
	assert_eq!(jumps[0].get("frames"), Some(&Value::Num(2.0)));
	assert_eq!(answer.get("physicsRevision"), Some(&Value::Num(3.0)));
}

/// An Empty (no footprint) is no blocker and no ground.
#[test]
fn empty_records() {
	let empty = Value::obj(vec![("id", Value::str("e")), ("renderer", Value::str("empty")), ("footprint", Value::obj(vec![("width", Value::Num(0.0)), ("depth", Value::Num(0.0))])), ("height", Value::Num(0.0))]);
	assert!(crate::collisions::collision_blockers(&[], "c1", &[], std::slice::from_ref(&empty)).is_empty());
	assert!(!is_collidable(&empty));
	assert_eq!(Ground::new(std::slice::from_ref(&empty), 0.0, &[]).at(0.0, 0.0, f64::INFINITY), 0.0);
}
