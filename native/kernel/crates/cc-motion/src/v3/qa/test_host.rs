//! A small compile result for the unit tests: a point "prop:ball" that moves along x one centimetre a frame, the
//! frames' poses empty, one box in the scene.
use super::explain::Ctx;
use super::host::*;
use cc_doc::Value;

pub struct Stub {
	pub frames: Vec<Frame>,
	pub f0: i64,
	pub spec: Value,
	pub scene: Value,
	pub objs: Vec<(String, ObjBox)>,
	pub sk: Skeleton,
}

impl Stub {
	pub fn new(n: usize, f0: i64, spec: &str) -> Stub {
		Stub { frames: vec![Frame::default(); n], f0, spec: cc_doc::json::parse(spec).unwrap(), scene: Value::Obj(Vec::new()), objs: Vec::new(), sk: Skeleton::default() }
	}
}

impl Out for Stub {
	fn frames(&self) -> &[Frame] {
		&self.frames
	}
	fn f0(&self) -> i64 {
		self.f0
	}
	fn fps(&self) -> Option<f64> {
		Some(24.0)
	}
	fn frame_count(&self) -> i64 {
		self.frames.len() as i64 + self.f0
	}
	fn sk(&self) -> &Skeleton {
		&self.sk
	}
	fn spec(&self) -> &Value {
		&self.spec
	}
	fn scene(&self) -> &Value {
		&self.scene
	}
	fn objects_at(&self, _: usize) -> Vec<(String, ObjBox)> {
		self.objs.clone()
	}
	fn time_map(&self, t: f64) -> f64 {
		t
	}
	fn hold_entry(&self, _: &str) -> Option<Value> {
		None
	}
	fn baked(&self, _: &str) -> Option<&[Value]> {
		None
	}
	fn keys(&self) -> &[Value] {
		&[]
	}
	fn flight_runs(&self) -> Vec<(i64, i64)> {
		Vec::new()
	}
	fn flight_pop(&self, _: &str) -> Option<Issue> {
		None
	}
	fn fixed(&self) -> &Value {
		&NULL
	}
	fn socket_rim(&self, _: &str) -> bool {
		false
	}
	fn ref_point(&self, f: i64, r: &str) -> Option<V3> {
		let i = f - self.f0;
		(i >= 0 && (i as usize) < self.frames.len()).then_some(())?;
		match r {
			"prop:ball" => Some([0.01 * f as f64, 1.0, 0.0]),
			"world:origin" => Some([0.0, 0.0, 0.0]),
			_ => None,
		}
	}
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64> {
		Some(dist(self.ref_point(f, a)?, self.ref_point(f, b)?))
	}
	fn opening_of(&self, _: &[Value]) -> V3 {
		unimplemented!()
	}
	fn parts_of(&self, _: &Value, id: &str) -> Vec<String> {
		vec![id.to_string()]
	}
	fn object_boxes_at(&self, _: &str, _: i64) -> Option<Vec<ObjBox>> {
		None
	}
	fn hand_of(&self, _: &str, _: i64) -> Option<String> {
		None
	}
	fn mover_of(&self, id: &str) -> String {
		id.into()
	}
	fn span_of(&self, _: &Value) -> (f64, f64) {
		unimplemented!()
	}
	fn object_pose_at(&self, _: &str, _: i64) -> Value {
		unimplemented!()
	}
	fn shape_kind(&self, _: &Value) -> String {
		"box".into()
	}
	fn normal_at(&self, _: &Value, _: V3) -> V3 {
		unimplemented!()
	}
	fn closest_point(&self, _: &Value, _: V3) -> V3 {
		unimplemented!()
	}
	fn capsule_depth(&self, _: &Value, _: V3, _: V3, _: f64) -> f64 {
		unimplemented!()
	}
	fn signed_distance(&self, _: &Value, _: V3) -> f64 {
		unimplemented!()
	}
	fn gap_under(&self, _: &[String], _: &[V3], _: i64) -> f64 {
		unimplemented!()
	}
	fn bottom_points(&self, _: &Value, _: V3) -> Vec<V3> {
		unimplemented!()
	}
	fn seats_in_hand(&self, _: &Value, _: &Value, _: &str) -> bool {
		false
	}
	fn is_carried(&self, o: &Value) -> bool {
		s(get(o, "prop")).is_some()
	}
	fn is_follow(&self, _: &Value) -> bool {
		false
	}
	fn moves_record(&self, _: &Value) -> bool {
		false
	}
	fn keyed_entries(&self, _: &Value) -> Vec<(String, Value)> {
		Vec::new()
	}
	fn resolve_anchor(&self, _: &str, _: &Pose, _: &Value, _: &Value) -> Result<V3, String> {
		Err("none".into())
	}
	fn object_frame(&self, _: &Value, _: &str, _: &Frame, _: &str) -> M3 {
		unimplemented!()
	}
	fn solve_frame(&self, _: &Value, _: i64) -> Pose {
		unimplemented!()
	}
	fn channels_at(&self, _: i64) -> Value {
		unimplemented!()
	}
	fn tilt_frame(&self, _: f64, _: f64, _: f64) -> Option<M3> {
		None
	}
	fn wrist(&self, _: &mut Pose, _: &str, _: f64, _: f64) {}
	fn walk_spans(&self, _: &[Value]) -> Vec<(f64, f64)> {
		Vec::new()
	}
	fn limb_depth(&self, _: &Pose, _: usize) -> LimbHit {
		LimbHit::default()
	}
	fn body_normal(&self, _: &Pose, _: V3, _: usize) -> Option<V3> {
		None
	}
	fn pop_checks(&self, _: &Value, _: &mut Push) {}
	fn float_checks(&self, _: &Value) -> Vec<Issue> {
		Vec::new()
	}
	fn air_runs(&self, _: &Value) -> Vec<(usize, usize)> {
		Vec::new()
	}
	fn missing_fall(&self, _: i64, _: i64) -> f64 {
		0.0
	}
	fn float_limit(&self) -> f64 {
		0.25
	}
	fn active(&self, _: usize, _: &Value) -> bool {
		true
	}
	fn contact_gap(&self, _: usize, _: &Value) -> Option<f64> {
		None
	}
	fn momentum_of(&self, _: usize, _: f64) -> Option<Momentum> {
		None
	}
	fn person_capsules(&self, _: &Value, _: i64) -> Vec<(String, V3, V3, f64)> {
		Vec::new()
	}
	fn knee_why(&self, prefix: &str, _: &Value) -> String {
		prefix.into()
	}
	fn knee_fold_hint(&self, _: &Ctx, _: &str, _: i64, _: &str, _: &Value) -> Option<Hint> {
		None
	}
	fn self_note(&self, _: &Ctx, _: &Value, _: Option<&str>) -> String {
		String::new()
	}
	fn sibling_hint(&self, _: &str, _: &Ctx, _: &Value) -> Option<Option<Hint>> {
		None
	}
	fn attach_patches(&self, groups: Vec<Value>, _: Vec<Option<Value>>, _: &Ctx, _: Option<&Value>) -> Vec<Value> {
		groups
	}
}

#[cfg(test)]
mod tests {
	use super::super::explain::explain_groups;
	use super::super::goals::{goal_checks, goal_window, Window};
	use super::*;

	#[test]
	fn goals_on_a_moving_point() {
		// frames 10..19; the ball is at x = f / 100
		let out = Stub::new(10, 10, "{}");
		let goals: Vec<Value> = cc_doc::json::parse(
			r#"[{"name":"near","near":["prop:ball","world:origin"],"at":[10,19],"tol":0.15},
			    {"name":"far","near":["prop:ball","world:origin"],"at":[10,19],"tol":1.2,"mode":"any"},
			    {"name":"after","speed":"prop:ball","by":0.1,"at":[10,19],"after":"far"},
			    {"name":"waits","near":["prop:ball","world:origin"],"at":[10,19],"after":"nobody"}]"#,
		)
		.unwrap()
		.as_arr()
		.unwrap()
		.to_vec();
		let (issues, results) = goal_checks(&out, &goals);
		// near: |(0.01 f, 1, 0)| <= 0.15 never holds (>= 1); every frame fails, the worst at f19
		assert_eq!(results[0].ok, false);
		assert_eq!(results[0].at, Some(19));
		assert_eq!(results[0].value, Some(1.018));
		assert_eq!(issues.iter().filter(|i| i.msg.starts_with("near:")).count(), 10);
		assert_eq!(issues[0].msg, "near: 1.005 m at f10 (needs <= 0.15)");
		assert_eq!(issues[0].frame, 0);
		assert_eq!(issues[0].value, 0.855);
		// far holds first at f10, so "after" measures f11..f19 at 0.24 m/s
		assert_eq!(results[1].ok, true);
		assert_eq!(goal_window(&out, &goals, 2), Window::Span(11, 19));
		assert_eq!(results[2].ok, true);
		assert_eq!(results[2].value, Some(0.24));
		assert_eq!(results[3].value, None);
		let last = issues.last().unwrap();
		assert_eq!(last.msg, "waits: after \"nobody\" names no other goal");
		assert_eq!(last.value, 0.01);
		assert_eq!(results[3].to_value().to_json(), r#"{"name":"waits","kind":"near","ok":false,"value":null,"at":null,"need":0.05}"#);
	}

	#[test]
	fn explain_keeps_going_past_a_kind_without_hints() {
		let out = Stub::new(3, 0, "{}");
		let groups = vec![cc_doc::json::parse(r#"{"kind":"KEY","subject":"x"}"#).unwrap()];
		let got = explain_groups(&out.sk, &out, &out.spec, groups.clone(), 16, None);
		assert_eq!(got, groups);
	}
}
