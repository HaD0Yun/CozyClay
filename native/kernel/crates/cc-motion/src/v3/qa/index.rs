//! qa/index.js. Motion QA entry: general checks on every take, the checks the spec declares, the objects it moves
//! (object-checks.js), gravity and spin in and around the air runs (flight-checks.js: DROP, SPIN), the other people in
//! the scene (people-checks.js, PERSON), its goals (goals.js) and the style checks it opted into by naming their limit
//! (style.js; otherwise style is measured, not judged: observeMotion). Groups are ranked by severity.js. total counts
//! frame-level issues (a goal held on "all" frames adds one per failing frame); problems counts the groups, which is
//! what a person reads (src/qa-label.js). qa.warnings (arm-checks.js) reads an awkward working arm and never fails a
//! take.
use super::key_reach::key_reach_issues;
use super::object_checks::object_checks;
use super::people_checks::people_checks;
use super::seam_b::{num, obj, spread, Group, Issue, JsVal, Out, Sk};
use super::severity::{group_key, low_is_bad, rank_groups};
use super::spec_checks::spec_checks;
use super::style::{air_runs, float_checks, style_checks};
use super::wrist_checks::wrist_issues;

/// runMotionQa's answer: { ok, total, problems, goals?, groups, warnings? }.
#[derive(Clone, Debug, Default)]
pub struct QaResult {
	pub ok: bool,
	pub total: usize,
	pub problems: usize,
	/// goals.js results, there when spec.goals is
	pub goals: Option<JsVal>,
	pub groups: Vec<Group>,
	pub warnings: Vec<JsVal>,
}
impl QaResult {
	pub fn to_js(&self) -> JsVal {
		let mut o: Vec<(String, JsVal)> = vec![
			("ok".into(), JsVal::Bool(self.ok)),
			("total".into(), num(self.total as f64)),
			("problems".into(), num(self.problems as f64)),
		];
		if let Some(g) = &self.goals {
			o.push(("goals".into(), g.clone()));
		}
		o.push(("groups".into(), JsVal::array(self.groups.iter().map(Group::to_js).collect())));
		if !self.warnings.is_empty() {
			o.push(("warnings".into(), JsVal::array(self.warnings.clone())));
		}
		JsVal::object(o)
	}
}

/// Group issues by kind + subject (severity.js groupKey); each group reports count, worst value and frame range.
fn summarize_issues(issues: &[Issue]) -> Vec<Group> {
	let mut groups: Vec<(String, Group)> = Vec::new();
	for i in issues {
		let key = group_key(&i.kind, &i.msg);
		let at = match groups.iter().position(|(k, _)| *k == key) {
			Some(at) => at,
			None => {
				groups.push((key, Group { kind: i.kind.clone(), subject: i.msg.clone(), count: 0.0, worst: i.value, worst_frame: i.frame, first: i.frame, last: i.frame, limit: i.limit, ..Group::default() }));
				groups.len() - 1
			}
		};
		let g = &mut groups[at].1;
		g.count += 1.0;
		g.first = g.first.min(i.frame);
		g.last = g.last.max(i.frame);
		let worse = if low_is_bad(&i.kind) { i.value < g.worst } else { i.value > g.worst };
		if worse {
			g.worst = i.value;
			g.worst_frame = i.frame;
			g.subject = i.msg.clone();
		}
	}
	rank_groups(groups.into_iter().map(|(_, g)| g).collect())
}

/// runMotionQa's options: explain (default true) adds cause + hint (and patch, qa/patch.js) to the top groups
/// (explain.js); user_spec is the spec as the agent sent it, which patches address.
#[derive(Clone, Debug)]
pub struct QaOpts {
	pub explain: bool,
	pub user_spec: Option<JsVal>,
}
impl Default for QaOpts {
	fn default() -> Self {
		QaOpts { explain: true, user_spec: None }
	}
}

/// Frames are absolute even when the compile was windowed (out.f0). qa.goals is there when spec.goals is.
pub fn run_motion_qa(sk: &dyn Sk, out: &dyn Out, spec: &JsVal, opts: &QaOpts) -> QaResult {
	let checks = if spec.get("checks").is_nullish() { obj(vec![]) } else { spec.get("checks").clone() };
	let goal_list = if spec.get("goals").is_nullish() { JsVal::array(vec![]) } else { spec.get("goals").clone() };
	let (goal_issues, goal_results) = out.goal_checks(&goal_list);
	let runs = air_runs(out, checks.get("supports"), true);
	// the ballistic fix's push-off and impact are contacts, not pops; a pop keyed there stays (flight-checks.js contactPops)
	let general_opts = obj(vec![("allow", checks.get("allow").clone()), ("limits", checks.get("limits").clone()), ("mouthPoints", checks.get("mouthPoints").clone())]);
	let general: Vec<Issue> = out.general_checks(sk, &general_opts).into_iter().filter_map(|i| out.contact_pop(i)).collect();
	let limits = spread(&out.qa_limits(), checks.get("limits"));
	let mut issues: Vec<Issue> = general;
	issues.extend(spec_checks(out, &checks));
	issues.extend(object_checks(sk, out, spec));
	issues.extend(out.grasp_checks(sk));
	issues.extend(out.finger_checks(sk));
	issues.extend(out.load_checks(sk));
	issues.extend(float_checks(out, &runs));
	issues.extend(out.flight_checks(&checks, &runs));
	issues.extend(style_checks(sk, out, &checks, &limits));
	issues.extend(wrist_issues(sk, out));
	issues.extend(people_checks(sk, out, &checks));
	issues.extend(out.held_drift_issues(sk));
	issues.extend(key_reach_issues(sk, out, spec));
	issues.extend(goal_issues);
	let f0 = out.f0();
	if f0 != 0 {
		for i in issues.iter_mut() {
			i.frame += f0;
		}
	}
	let mut groups = summarize_issues(&issues);
	if opts.explain {
		out.explain_groups(sk, spec, &mut groups, opts.user_spec.as_ref());
	}
	let warnings = out.arm_warnings(sk);
	QaResult {
		ok: issues.is_empty(),
		total: issues.len(),
		problems: groups.len(),
		goals: if super::seam_b::truthy(spec.get("goals")) { Some(goal_results) } else { None },
		groups,
		warnings,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn summarize() {
		let issues = vec![
			Issue::new("REACH", "cup: 6.2 cm off its keys".into(), 10, 0.062, 0.01),
			Issue::new("REACH", "cup: 8.0 cm off its keys".into(), 12, 0.08, 0.01),
			Issue::new("ORIENT", "sip: cos 0.30".into(), 5, 0.3, 0.64),
			Issue::new("ORIENT", "sip: cos 0.10".into(), 4, 0.1, 0.64),
		];
		let g = summarize_issues(&issues);
		assert_eq!(g.len(), 2);
		let reach = g.iter().find(|g| g.kind == "REACH").unwrap();
		assert_eq!((reach.count, reach.worst, reach.worst_frame, reach.first, reach.last), (2.0, 0.08, 12, 10, 12));
		assert_eq!(reach.subject, "cup: 8.0 cm off its keys");
		let orient = g.iter().find(|g| g.kind == "ORIENT").unwrap();
		assert_eq!((orient.worst, orient.worst_frame, orient.first), (0.1, 4, 4));
		// REACH: 2 x (1 + min(3, 0.07 / 0.01)) = 8; ORIENT: 2 x (1 + 0.54 / 0.64) = 3.69
		assert_eq!(g[0].kind, "REACH");
		assert_eq!(g[1].severity, Some(3.69));
	}
}
