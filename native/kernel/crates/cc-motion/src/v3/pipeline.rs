//! Port of `src/motion3/pipeline.js` (160 lines). One compile as motion.compile runs it: frames "auto" resolves, open
//! parameters are searched (search.rs), unnamed checks get their index as a name, skills expand, the spec is validated
//! strictly (leniently for a saved take compiled again), the compiler bakes and auto-fixes the frames, QA measures them
//! with a cause and a hint per issue group against the agent's own spec, the style quantities are measured, and the
//! timeline and the requested probes read the result. prepareSpec (correct.js) first corrects slips with one reading;
//! liftRequest takes what the agent obviously meant; relaxSpec fixes mechanical slips in the expanded spec before
//! validation; the answer lists each fix in notes. The calls into the compiler, QA, skills and correct.js are the
//! other lanes' (`Lanes`).
use super::edit_lanes::{CompiledOut, Ctx, Lanes};
use super::edit_vals::{arr, get, list, obj, s, spread, text, truthy, with, without};
use super::poses::expand_poses;
use super::probes::run_probes;
use super::repair::HasQa;
use super::search::{find_params, search_params};
use super::timeline::timeline_of;
use super::walk_plan::{apply_walk_plans, plan_walks, Plan};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

/// `compileSpec`'s answer: { out, qa, observations, spec (frames and open values filled in), expanded, used, fixed,
/// search, timeline, probes?, notes?, ms }. `frames_auto` is spec-store.js's mark (markFramesAuto) on `spec`.
pub struct CompileResult<O> {
	pub out: O,
	pub qa: Value,
	pub observations: Value,
	pub spec: Value,
	pub expanded: Value,
	pub used: Value,
	pub fixed: Value,
	pub search: Value,
	pub timeline: Value,
	pub probes: Option<Value>,
	pub notes: Vec<String>,
	pub ms: Value,
	pub frames_auto: bool,
}

impl<O> HasQa for CompileResult<O> {
	fn qa(&self) -> &Value {
		&self.qa
	}
	fn qa_mut(&mut self) -> &mut Value {
		&mut self.qa
	}
}

/// compileSpec's options: checks replaces every check for a re-measure; lenient ignores unknown fields (a saved take);
/// probes are measured (with spec.probes, liftRequest).
#[derive(Clone, Debug, Default)]
pub struct CompileOpts {
	pub checks: Option<Value>,
	pub lenient: bool,
	pub probes: Option<Value>,
}

/// A spec after retime: frame-range checks follow the keys they were written against.
fn warp_checks<L: Lanes>(l: &L, out: &L::Out, spec: &Value) -> Value {
	let mut c = get(spec, "checks").clone();
	if c.is_null() {
		c = Value::Obj(Vec::new());
	}
	let w = |r: &Value| match r {
		Value::Arr(a) => {
			let m = |x: &Value| Value::Num(crate::math::round(out.time_map(x.as_f64().unwrap_or(f64::NAN)).unwrap_or(f64::NAN)));
			list(vec![m(a.first().unwrap_or(&Value::Null)), m(a.get(1).unwrap_or(&Value::Null))])
		}
		x => x.clone(),
	};
	let _ = l;
	for name in ["contacts", "orient", "below"] {
		if let Some(Value::Arr(list_)) = c.get_mut(name) {
			for k in list_.iter_mut() {
				if let Some(when) = k.get("when").cloned() {
					k.set("when", w(&when));
				}
			}
		}
	}
	if let Some(Value::Arr(list_)) = c.get_mut("clearance") {
		for k in list_.iter_mut() {
			if let Some(fr) = k.get("frames").cloned() {
				k.set("frames", w(&fr));
			}
		}
	}
	with(spec, "checks", c)
}

/// `liftRequest(spec, probes)`: spec.probes join the request's probes after them and leave the spec; bare
/// goals[].moved ids get their object: prefix. The spec comes back unchanged when nothing changes.
pub fn lift_request<L: Lanes>(l: &L, spec: &Value, probes: Option<&Value>) -> (Value, Option<Value>) {
	if !matches!(spec, Value::Obj(_)) {
		return (spec.clone(), probes.cloned());
	}
	let goals = l.canonical_goals(get(spec, "goals"));
	if spec.get("probes").is_none() && goals.is_none() {
		return (spec.clone(), probes.cloned());
	}
	let in_spec = spec.get("probes").cloned();
	let rest = without(spec, "probes");
	let lifted = match (in_spec, probes) {
		(None, p) => p.cloned(),
		(Some(i), Some(p)) => {
			let mut all = arr(p).to_vec();
			match i {
				Value::Arr(a) => all.extend(a),
				x => all.push(x),
			}
			Some(list(all))
		}
		(Some(i), None) => Some(i),
	};
	(match goals {
		Some(g) => with(&rest, "goals", g),
		None => rest,
	}, lifted)
}

/// `compileSpec(sent, { sk, scene }, opts)`.
pub fn compile_spec<L: Lanes>(l: &L, sent: &Value, sk: &Skeleton, scene: &Value, opts: &CompileOpts) -> Result<CompileResult<L::Out>, String> {
	let mut notes: Vec<String> = Vec::new();
	let mut refusals: Vec<String> = Vec::new();
	// keys that name a pose (poses.rs)
	let sent = expand_poses(sent, Some(sk))?;
	// tempo hints, @names, frames left out, root [x, z] and look keys (auto-spec.js)
	let sent = l.auto_spec(&sent, sk);
	let run = (|| {
		let prepared = if opts.lenient { sent.clone() } else { l.prepare_spec(&sent, sk, scene, &mut notes, &mut refusals)? };
		compile_prepared(l, &prepared, sk, scene, opts, &mut notes, &mut refusals)
	})();
	run.map_err(|mut message| {
		const HEAD: &str = "MOTION_SPEC_INVALID: ";
		// a walk prepareSpec refused is listed with whatever refused the spec first
		if !refusals.is_empty() && message.starts_with("MOTION_SPEC_INVALID") && !message.contains(&refusals[0]) {
			if let Some(rest) = message.strip_prefix(HEAD) {
				message = format!("{HEAD}{}\n{rest}", refusals.join("\n"));
			}
		}
		// a refusal says what was corrected first, so the paths it names read right
		if !notes.is_empty() && message.starts_with("MOTION_SPEC_INVALID") {
			message += &format!("\n(adjusted before these checks: {})", notes.join("; "));
		}
		message
	})
}

fn compile_prepared<L: Lanes>(l: &L, prepared: &Value, sk: &Skeleton, scene: &Value, opts: &CompileOpts, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Result<CompileResult<L::Out>, String> {
	let (spec, asked) = lift_request(l, prepared, opts.probes.as_ref());
	let t0 = l.now_ms();
	let mut ctx = Ctx { sk, scene, lenient: opts.lenient, problems: std::mem::take(refusals), notes: std::mem::take(notes) };
	let checks = opts.checks.as_ref().map(|c| get(&l.name_checks(&obj(vec![("checks", c.clone())])), "checks").clone());
	let expand = |s: &Value, plans: &[Plan], ctx: &mut Ctx| -> Result<(Value, Value), String> {
		let (exp, used) = l.expand_use(&l.name_checks(&apply_walk_plans(s, plans)), ctx)?;
		let exp = match &checks {
			Some(c) => with(&exp, "checks", c.clone()),
			None => exp,
		};
		let full = l.relax_spec(exp, scene, &mut ctx.notes, sk);
		l.validate_spec(&full, ctx)?;
		Ok((full, used))
	};
	// a walkTo with arrive gets its cadence planned on probe compiles of the walk alone (walk-plan.rs)
	let plans = {
		let ctx_cell = std::cell::RefCell::new(&mut ctx);
		let mut trial = |s: &Value| -> Result<Value, String> {
			let mut c = ctx_cell.borrow_mut();
			let (full, _) = expand(s, &[], &mut c)?;
			let out = l.compile_motion(&spread(&obj(vec![("fps", Value::Num(24.0))]), &full), &mut c, &Value::Obj(Vec::new()))?;
			l.run_motion_qa(sk, &out, &full, &obj(vec![("explain", Value::Bool(false))]))
		};
		plan_walks(l, &spec, sk, scene, &mut trial)
	};
	let auto = get(&spec, "frames").as_str() == Some("auto");
	let framed = if auto && !plans.is_empty() {
		let frames = get(&l.resolve_frames(&apply_walk_plans(&spec, &plans), &mut ctx)?, "frames").clone();
		with(&spec, "frames", frames)
	} else {
		l.resolve_frames(&spec, &mut ctx)?
	};
	let params = find_params(&framed)?;
	let (resolved, search) = if params.is_empty() {
		(framed, Value::Null)
	} else {
		let mut prepare_ctx = Ctx { sk, scene, lenient: ctx.lenient, problems: std::mem::take(&mut ctx.problems), notes: std::mem::take(&mut ctx.notes) };
		let mut search_ctx = Ctx { sk, scene, lenient: ctx.lenient, problems: Vec::new(), notes: Vec::new() };
		let mut prepare = |s: &Value| expand(s, &plans, &mut prepare_ctx).map(|x| x.0);
		let r = search_params(l, &framed, &params, &mut search_ctx, &mut prepare)?;
		ctx.problems = std::mem::take(&mut prepare_ctx.problems);
		ctx.notes = std::mem::take(&mut prepare_ctx.notes);
		ctx.problems.extend(search_ctx.problems);
		ctx.notes.extend(search_ctx.notes);
		r
	};
	// the store keeps the "auto" intent beside the resolved number (spec_store.rs)
	let frames_auto = auto;
	let t1 = l.now_ms();
	let (expanded, used) = expand(&resolved, &plans, &mut ctx)?;
	let with_fps = |s: &Value| spread(&obj(vec![("fps", Value::Num(24.0))]), s);
	// keptRetime: fix.retime is kept only when QA is no worse with it (qa/verdict.js noWorse); else the take compiles
	// without it and fixed.retime says what it did
	let first = l.compile_motion(&with_fps(&expanded), &mut ctx, &Value::Obj(Vec::new()))?;
	let qa_of = |o: &L::Out| -> Result<Value, String> {
		let checked = if o.has_time_map() { warp_checks(l, o, &expanded) } else { expanded.clone() };
		l.run_motion_qa(sk, o, &checked, &obj(vec![("userSpec", resolved.clone())]))
	};
	let qa = qa_of(&first)?;
	let measured = if first.has_time_map() { warp_checks(l, &first, &expanded) } else { expanded.clone() };
	let retime = get(&first.fixed(), "retime").clone();
	let (out, measured, qa) = if !truthy(&retime) {
		(first, measured, qa)
	} else {
		let fix = spread(get(&expanded, "fix"), &obj(vec![("retime", Value::Bool(false))]));
		let mut plain = l.compile_motion(&with_fps(&with(&expanded, "fix", fix)), &mut ctx, &Value::Obj(Vec::new()))?;
		let base = qa_of(&plain)?;
		if l.no_worse(&qa, &base) {
			(first, measured, qa)
		} else {
			let v = l.compare_qa(&qa, &base);
			let n = |x: &Value| text(x);
			let sev = get(&v, "sev");
			let pr = get(&v, "problems");
			let how = format!(
				"{}; not kept: QA was worse with it (summed severity {} -> {}, problems {} -> {}), so the take is compiled without it",
				text(get(&retime, "how")),
				n(super::edit_vals::at(sev, 0)),
				n(super::edit_vals::at(sev, 1)),
				n(super::edit_vals::at(pr, 0)),
				n(super::edit_vals::at(pr, 1))
			);
			let r = spread(&retime, &obj(vec![("kept", Value::Bool(false)), ("how", s(how))]));
			let fixed = with(&plain.fixed(), "retime", r);
			plain.set_fixed(fixed);
			(plain, expanded.clone(), base)
		}
	};
	let compile_ms = crate::math::round(l.now_ms() - t1);
	let t2 = l.now_ms();
	let mut observations = l.observe_motion(sk, &out, get(&measured, "checks"));
	let add = |obs: &mut Value, units: Option<&str>, key: &str, v: Value| {
		if let Some(u) = units {
			let now = text(get(obs, "units"));
			obs.set("units", s(format!("{now}; {u}")));
		}
		obs.set(key, v);
	};
	if let Some(held) = l.held_readings(&out) {
		add(&mut observations, Some(&l.units("held")), "held", held);
	}
	let near = l.observe_near(sk, &out);
	let wrist = l.observe_wrist(sk, &out);
	if let Some(n) = near {
		add(&mut observations, Some(&l.units("near")), "near", n);
	}
	if let Some(w) = wrist {
		add(&mut observations, Some(&l.units("wrist")), "wrist", w);
	}
	if let Some(load) = l.observe_load(sk, &out) {
		add(&mut observations, Some(&l.units("load")), "load", load);
	}
	let life = l.observe_life(sk, &out, get(&resolved, "keys"));
	add(&mut observations, Some(&l.units("life")), "life", life);
	// a walk too short to read is its steps alone, which need no units (the answer budget)
	if let Some(gait) = l.observe_gait(sk, &out, &out.keys()) {
		let units = truthy(get(&gait, "cadence")).then(|| l.units("gait"));
		add(&mut observations, units.as_deref(), "gait", gait);
	}
	// a skill that paced its beats to fit a short span says so where every answer keeps it (C7 tier 1)
	let used_l = arr(&used);
	let paced: Vec<Value> = used_l.iter().filter(|u| truthy(get(u, "paced"))).map(|u| s(format!("{} paced {} to fit f{}..f{}", text(get(u, "skill")), crate::math::to_fixed(get(u, "paced").as_f64().unwrap_or(f64::NAN), 2), text(get(u, "f0")), text(get(u, "end"))))).collect();
	if !paced.is_empty() {
		observations.set("paced", list(paced));
	}
	let cut: Vec<Value> = used_l.iter().filter(|u| truthy(get(u, "cut"))).map(|u| s(format!("{}: {}", text(get(u, "skill")), text(get(u, "cut"))))).collect();
	if !cut.is_empty() {
		observations.set("cut", list(cut));
	}
	let placed: Vec<Value> = used_l
		.iter()
		.filter(|u| truthy(get(u, "placed")))
		.map(|u| {
			let p = get(u, "placed");
			let at: Vec<String> = arr(get(p, "at")).iter().map(text).collect();
			s(format!("{} f{}: {}: at [{}], heading {}", text(get(u, "skill")), text(get(u, "f0")), text(get(p, "why")), at.join(", "), text(get(p, "heading"))))
		})
		.collect();
	if !placed.is_empty() {
		observations.set("placed", list(placed));
	}
	if !plans.is_empty() {
		observations.set("planned", list(plans.iter().map(|p| s(p.note.clone())).collect()));
	}
	if let Some(p) = l.spring_pivots(&out) {
		observations.set("spring", p);
	}
	if let Some(got) = l.observe_asked(&out, &used, get(&resolved, "use"), get(&measured, "checks"), get(&measured, "goals"), get(&qa, "goals")) {
		observations.set("asked", got);
	}
	let timeline = list(timeline_of(l, &out, &used, &expanded));
	let probes = match &asked {
		Some(a) if truthy(a) => Some(run_probes(l, &out, a, &expanded, sk, scene, &mut ctx.notes)?),
		_ => None,
	};
	*refusals = std::mem::take(&mut ctx.problems);
	*notes = std::mem::take(&mut ctx.notes);
	let fixed = out.fixed();
	Ok(CompileResult {
		qa,
		observations,
		spec: resolved,
		expanded,
		used,
		fixed,
		search,
		timeline,
		probes,
		notes: notes.clone(),
		ms: obj(vec![("compile", Value::Num(compile_ms)), ("qa", Value::Num(crate::math::round(l.now_ms() - t2))), ("total", Value::Num(crate::math::round(l.now_ms() - t0)))]),
		frames_auto,
		out,
	})
}

impl<O> CompileResult<O> {
	/// The answer as JSON without `out` (the compile itself stays with the caller): { qa, observations, spec,
	/// expanded, used, fixed, search, timeline, probes?, notes?, ms }.
	pub fn to_value(&self) -> Value {
		let mut f: Vec<(&str, Value)> = vec![
			("qa", self.qa.clone()),
			("observations", self.observations.clone()),
			("spec", self.spec.clone()),
			("expanded", self.expanded.clone()),
			("used", self.used.clone()),
			("fixed", self.fixed.clone()),
			("search", self.search.clone()),
			("timeline", self.timeline.clone()),
		];
		if let Some(p) = &self.probes {
			f.push(("probes", p.clone()));
		}
		if !self.notes.is_empty() {
			f.push(("notes", list(self.notes.iter().map(|n| s(n.clone())).collect())));
		}
		f.push(("ms", self.ms.clone()));
		obj(f)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	use cc_doc::json::parse;

	#[test]
	fn lift_moves_spec_probes_after_the_request() {
		let l = Fake::default();
		let spec = parse(r#"{"frames":10,"probes":[{"position":"joint:Hips"}]}"#).unwrap();
		let req = parse(r#"[{"name":"a","position":"joint:Head"}]"#).unwrap();
		let (s2, p) = lift_request(&l, &spec, Some(&req));
		assert_eq!(s2, parse(r#"{"frames":10}"#).unwrap());
		assert_eq!(p.unwrap(), parse(r#"[{"name":"a","position":"joint:Head"},{"position":"joint:Hips"}]"#).unwrap());
		let plain = parse(r#"{"frames":10}"#).unwrap();
		assert_eq!(lift_request(&l, &plain, None), (plain.clone(), None));
		let one = parse(r#"{"probes":{"position":"joint:Hips"}}"#).unwrap();
		assert_eq!(lift_request(&l, &one, None).1.unwrap(), parse(r#"{"position":"joint:Hips"}"#).unwrap());
	}
}
