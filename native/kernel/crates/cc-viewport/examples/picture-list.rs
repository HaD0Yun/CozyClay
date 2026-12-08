//! The picture chain's draw list against the JS's own draw of the same capture read by cc-gpu (`from_trace`): what
//! the binding gives the device (the look, the lights, the drawn items), field by field, so a frame's difference to
//! the JS can be told apart: the device drawing the same list differently, or the list itself.
//!
//!   cargo run -j 2 --release -p cc-viewport --example picture-list -- <picture corpus> <js run> [<out json>]
//!
//! Numbers by PORT-FULL.md line 1 (relative 1e-5) widened to 1e-4 for f32 fields. Prints, per field, how many
//! captures differ, and writes per capture the fields that differ.
use cc_doc::json::{self, Value};
use cc_gpu::frame::*;
use cc_viewport::picture::{picture_draw, Picture, View};
use std::collections::BTreeMap;
use std::path::Path;

fn close(a: f32, b: f32) -> bool {
	(a - b).abs() <= 1e-4 * 1f32.max(a.abs()).max(b.abs())
}
fn close3(a: [f32; 3], b: [f32; 3]) -> bool {
	(0..3).all(|k| close(a[k], b[k]))
}

fn light_key(l: &Light) -> (String, [f32; 3], f32, [f32; 3], bool) {
	match l {
		Light::Ambient { color, intensity } => ("ambient".into(), *color, *intensity, [0.0; 3], false),
		Light::Hemisphere { sky, intensity, .. } => ("hemisphere".into(), *sky, *intensity, [0.0; 3], false),
		Light::Directional { color, intensity, position, shadow, .. } => ("directional".into(), *color, *intensity, *position, shadow.is_some()),
		Light::Point { color, intensity, position, shadow, .. } => ("point".into(), *color, *intensity, *position, shadow.is_some()),
		Light::Spot { color, intensity, position, shadow, .. } => ("spot".into(), *color, *intensity, *position, shadow.is_some()),
		#[allow(unreachable_patterns)]
		_ => ("other".into(), [0.0; 3], 0.0, [0.0; 3], false),
	}
}

fn compare(mine: &DrawList, js: &DrawList) -> Vec<String> {
	let mut why = Vec::new();
	let (a, b) = (&mine.look, &js.look);
	if !close(a.exposure, b.exposure) {
		why.push(format!("exposure {} vs {}", a.exposure, b.exposure));
	}
	if format!("{:?}", a.tone_mapping) != format!("{:?}", b.tone_mapping) {
		why.push(format!("tone {:?} vs {:?}", a.tone_mapping, b.tone_mapping));
	}
	if !close(a.environment_intensity, b.environment_intensity) {
		why.push("environment intensity".into());
	}
	match (&a.fog, &b.fog) {
		(Some(Fog::Linear { color: c1, near: n1, far: f1 }), Some(Fog::Linear { color: c2, near: n2, far: f2 })) => {
			if !close3(*c1, *c2) {
				why.push("fog colour".into());
			}
			if !close(*n1, *n2) || !close(*f1, *f2) {
				why.push(format!("fog range {n1}-{f1} vs {n2}-{f2}"));
			}
		}
		(None, None) => {}
		(x, y) => why.push(format!("fog {} vs {}", x.is_some(), y.is_some())),
	}
	match (&a.background, &b.background) {
		(Background::Color(x), Background::Color(y)) => {
			if !close3(*x, *y) {
				why.push("background colour".into());
			}
		}
		(Background::Texture { .. }, Background::Texture { .. }) => {}
		(x, y) => why.push(format!("background kind {:?} vs {:?}", std::mem::discriminant(x), std::mem::discriminant(y))),
	}
	let passes = |l: &Look| l.passes.iter().map(|p| p.program.clone()).collect::<Vec<_>>().join(",");
	if passes(a) != passes(b) {
		why.push(format!("passes [{}] vs [{}]", passes(a), passes(b)));
	}
	if mine.ext.environment_source.is_some() != js.ext.environment_source.is_some() {
		why.push("environment source".into());
	}
	// lights as a set (three sums them in any order): sorted by kind, position and colour
	let sorted = |l: &DrawList| {
		let mut k: Vec<_> = l.lights.iter().map(light_key).collect();
		k.sort_by(|a, b| format!("{} {:?} {:?}", a.0, a.3, a.1).cmp(&format!("{} {:?} {:?}", b.0, b.3, b.1)));
		k
	};
	let (la, lb) = (sorted(mine), sorted(js));
	if la.len() != lb.len() {
		why.push(format!("lights {} vs {}", la.len(), lb.len()));
	} else {
		for (i, (x, y)) in la.iter().zip(&lb).enumerate() {
			if x.0 != y.0 {
				why.push(format!("light {i} kind"));
			} else {
				if !close3(x.1, y.1) || !close(x.2, y.2) {
					why.push(format!("light {i} {} colour or intensity", x.0));
				}
				if !close3(x.3, y.3) {
					why.push(format!("light {i} {} position", x.0));
				}
				if x.4 != y.4 {
					why.push(format!("light {i} {} shadow {} vs {}", x.0, x.4, y.4));
				}
			}
		}
	}
	let shown = |l: &DrawList| l.items.iter().filter(|i| i.visible && i.layer != Layer::ViewOnly).count();
	if shown(mine) != shown(js) {
		why.push(format!("items {} vs {}", shown(mine), shown(js)));
	}
	why
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (corpus, js) = (&args[0], Path::new(&args[1]));
	cc_viewport::list::bind();
	let plan = json::parse(&std::fs::read_to_string(format!("{corpus}/plan.json")).unwrap()).unwrap();
	let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
	let (mut cases, mut same) = (0, 0);
	let mut rows = Vec::new();
	for d in plan.get("docs").and_then(Value::as_arr).unwrap() {
		let id = d.get("id").and_then(Value::as_str).unwrap();
		let Ok(text) = std::fs::read_to_string(format!("{corpus}/docs/{id}.json")) else { continue };
		let doc = json::parse(&text).unwrap();
		let finish = d.get("finish").and_then(Value::as_str).unwrap().to_string();
		let mut finishes = vec![finish.clone()];
		if d.get("off").and_then(Value::as_bool) == Some(true) && finish == "toon" {
			finishes.push("off".into());
		}
		for fin in &finishes {
			for f in d.get("frames").and_then(Value::as_arr).unwrap() {
				let frame = f.as_f64().unwrap() as u32;
				let name = format!("{fin}-f{frame}");
				let Ok(cap) = cc_gpu::trace::Capture::load(js, id, &name) else { continue };
				let Ok((jl, _)) = cc_gpu::from_trace::draw_list(&cap) else { continue };
				cases += 1;
				let pic = |view| Picture { frame, view, width: 1920, height: 1080, toon: fin != "off" };
				let mine = picture_draw(&doc, &pic(View::Shot(None))).or_else(|_| picture_draw(&doc, &pic(View::Timeline)));
				if std::env::var("PICTURE_LIST_SHOW").ok().as_deref() == Some(format!("{id}/{name}").as_str()) {
					if let Ok((ml, _)) = &mine {
						for (who, l) in [("mine", ml), ("js", &jl)] {
							println!("{who} look {:?} exposure {} fog {:?} env {}", l.look.tone_mapping, l.look.exposure, l.look.fog, l.look.environment_intensity);
							let shown: Vec<_> = l.items.iter().filter(|i| i.visible && i.layer != Layer::ViewOnly).collect();
							println!("{who} items {} cast {} receive {} instances {}", shown.len(), shown.iter().filter(|i| i.cast_shadow).count(), shown.iter().filter(|i| i.receive_shadow).count(), l.ext.instances.len());
							for li in &l.lights {
								println!("  {who} {:?}", light_key(li));
							}
							let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
							for it in l.items.iter().filter(|i| i.visible && i.layer != Layer::ViewOnly) {
								let m = &l.meshes[it.mesh.0 as usize];
								let mat = it.materials.first().map(|m| match &l.materials[m.0 as usize] { Material::Program { program, .. } => program.clone(), other => format!("{:?}", std::mem::discriminant(other)) }).unwrap_or_default();
								*kinds.entry(format!("{:?} v{} {}", m.topology, m.positions.len(), mat)).or_default() += 1;
							}
							for (k, n) in kinds {
								println!("  {who} item {n} x {k}");
							}
						}
					}
				}
				let why = match mine {
					Ok((ml, _)) => compare(&ml, &jl),
					Err(e) => vec![format!("refused: {}", e.message())],
				};
				if why.is_empty() {
					same += 1;
				}
				for w in &why {
					// the kind: the words before the numbers
					let kind: String = w.split(|c: char| c.is_ascii_digit() || c == '[').next().unwrap_or(w).trim().to_string();
					*kinds.entry(kind).or_default() += 1;
				}
				rows.push(Value::obj(vec![("case", Value::str(format!("{id}/{name}"))), ("why", Value::Arr(why.into_iter().map(Value::Str).collect()))]));
			}
		}
	}
	println!("picture-list: {cases} captures, list the same as the JS draw's in {same}");
	for (k, n) in &kinds {
		println!("  {k}: {n}");
	}
	if let Some(out) = args.get(2) {
		std::fs::write(out, Value::Arr(rows).to_json()).unwrap();
	}
}
