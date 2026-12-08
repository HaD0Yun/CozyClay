//! The lane's measure (bind-furniture-edit): every show of the bind corpus's furniture reference opened in the
//! session (its setup and state, as `view.open` does) and the furniture this lane draws compared with the JS draw's
//! items of the same kinds, item by item in traverse order: kind, layers, owner marks, world matrix, geometry summary
//! (PORT-FULL.md line 1), materials (type, colour, emissive, opacity, transparent, visible, side, depth test and
//! write), render order.
//!
//!   CC_EDIT_FURNITURE=<bind corpus>/furniture [CC_EDIT_OUT=<file.json>] cargo test -j 2 -p cc-view --lib \
//!     edit_compare -- --nocapture
//!
//! The sculpt parts are the shape group's meshes: without a binder they are stand-ins the ruler's ray passes through;
//! `run` after cc-viewport's `list::bind()` measures with them.
//!
//! Groups (what the JS draw holds of each): `gizmo` = the `gizmoHandleProxy` items and the gizmo's drawn handles
//! (gizmo layer, no owner mark, renderOrder 999); `keyLight` = the `keyLightPick` items, the drop line and the dashed
//! ray; `measure` (the measure show) = the ruler's spheres and line, after the show's two presses replayed.
use super::edit_build::Built;
use crate::handles::viewport_measurement::{on_press, set_tool, Measure};
use crate::oracle::{diff, parse_setup, parse_state, read_json};
use crate::page::session::{view_draw, Studio};
use cc_doc::json::Value;
use std::collections::BTreeMap;

const KEYS: [&str; 7] = ["kind", "layers", "owner", "world", "geometry", "materials", "renderOrder"];
const MAT_KEYS: [&str; 9] = ["type", "color", "emissive", "opacity", "transparent", "visible", "side", "depthTest", "depthWrite"];

fn project(item: &Value) -> Value {
	let mut out = vec![];
	for k in KEYS {
		let v = item.get(k).cloned().unwrap_or(Value::Null);
		let v = if k == "materials" {
			Value::Arr(v.as_arr().unwrap_or(&[]).iter().map(|m| Value::obj(MAT_KEYS.iter().map(|mk| (*mk, m.get(mk).cloned().unwrap_or(Value::Null))).collect())).collect())
		} else {
			v
		};
		out.push((k, v));
	}
	Value::obj(out)
}

fn owner_has(item: &Value, k: &str) -> bool {
	item.get("owner").and_then(|o| o.get(k)).is_some()
}
fn owner_empty(item: &Value) -> bool {
	item.get("owner").and_then(Value::as_obj).map_or(true, |o| o.is_empty())
}
fn num(item: &Value, k: &str) -> f64 {
	item.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn s<'a>(item: &'a Value, path: &[&str]) -> &'a str {
	item.path(path).and_then(Value::as_str).unwrap_or("")
}
fn first_color(item: &Value) -> &str {
	item.get("materials").and_then(Value::as_arr).and_then(|m| m.first()).and_then(|m| m.get("color")).and_then(Value::as_str).unwrap_or("")
}

fn is_gizmo(i: &Value) -> bool {
	owner_has(i, "gizmoHandleProxy") || (num(i, "layers") == 32.0 && num(i, "renderOrder") == 999.0 && owner_empty(i) && s(i, &["kind"]) == "Mesh")
}
fn is_key_light(i: &Value) -> bool {
	owner_has(i, "keyLightPick")
		|| (num(i, "layers") == 32.0 && owner_empty(i) && s(i, &["kind"]) == "LineSegments" && first_color(i) == "f2b544")
		|| (num(i, "layers") == 32.0 && owner_empty(i) && s(i, &["geometry", "type"]) == "LineGeometry" && first_color(i) == "ffb454")
}
fn is_measure(i: &Value) -> bool {
	num(i, "layers") == 32.0 && owner_empty(i) && first_color(i) == "ffbf47" && matches!(s(i, &["geometry", "type"]), "SphereGeometry" | "LineGeometry")
}

#[derive(Default, Debug)]
struct Count {
	shows: u32,
	same: u32,
	drawn: u32,
	causes: BTreeMap<String, u32>,
	first: Vec<String>,
}

fn compare(js: &[Value], rust: &Built, c: &mut Count, label: &str) {
	if js.is_empty() && rust.items.is_empty() {
		return;
	}
	c.shows += 1;
	if !rust.items.is_empty() {
		c.drawn += 1;
	}
	let cause = if js.len() != rust.items.len() {
		Some(("items.length".to_string(), format!("js {} | rust {}", js.len(), rust.items.len())))
	} else {
		js.iter().zip(&rust.items).enumerate().find_map(|(n, (a, b))| diff(&project(a), &project(b), &format!("item[{n}]"), 1e-5).map(|(p, x, y)| (p, format!("js {x} | rust {y}"))))
	};
	match cause {
		None => c.same += 1,
		Some((path, text)) => {
			let kind: String = path.split('.').skip(1).take(2).collect::<Vec<_>>().join(".");
			let kind = if kind.is_empty() { path.clone() } else { kind.chars().filter(|ch| !ch.is_ascii_digit()).collect() };
			*c.causes.entry(kind).or_insert(0) += 1;
			if std::env::var("CC_EDIT_DEBUG").is_ok() {
				if let (Some(a), Some(b)) = (js.first(), rust.items.first()) {
					println!("    {label} js world {:?}\n    {label} rs world {:?}", a.get("world").map(Value::to_json), b.get("world").map(Value::to_json));
				}
			}
			if c.first.len() < 8 {
				c.first.push(format!("{label}: {path}: {text}"));
			}
		}
	}
}

/// The gizmo shows of tools/oracle/bind/edit-gizmo.mjs (each tool, a handle hovered, a handle pressed): the session
/// seeded with the show's `before` state (else its `state`), its pointer inputs replayed through `Studio::input`,
/// then the gizmo items compared as above.
///
///   CC_EDIT_GIZMO=<edit-gizmo out> cargo test -j 2 -p cc-view --lib edit_gizmo_compare -- --nocapture
#[test]
fn edit_gizmo_compare() {
	let Ok(dir) = std::env::var("CC_EDIT_GIZMO") else {
		eprintln!("edit_gizmo_compare: CC_EDIT_GIZMO not set, nothing checked");
		return;
	};
	run_gizmo(std::path::Path::new(&dir));
}

/// The widened gizmo measure over an edit-gizmo.mjs folder, counted per kind of show (`move`, `rotate-hover`, ...).
pub fn run_gizmo(dir: &std::path::Path) {
	use crate::types::{Button, Input, MouseKind};
	let mut docs: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("done.json").exists()).collect();
	docs.sort();
	let mut counts: BTreeMap<String, Count> = BTreeMap::new();
	let mut shows = 0;
	for doc in &docs {
		let mut files: Vec<_> = std::fs::read_dir(doc).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "json") && !p.ends_with("done.json")).collect();
		files.sort();
		for file in files {
			let show = read_json(&file);
			let setup = parse_setup(show.get("setup").unwrap());
			let seed = show.get("before").filter(|b| !b.is_null()).or(show.get("state")).unwrap();
			let state = parse_state(seed, None);
			let mut studio = Studio::seeded(&setup, &state);
			if std::env::var("CC_EDIT_DEBUG").is_ok() {
				// how far the handles' own points (the pickers' gizmo) stand from the JS page's, in pixels
				let rust = studio.state().handles;
				let js = seed.get("handles").and_then(Value::as_arr).unwrap_or(&[]);
				let far = js.iter().filter_map(|h| {
					let axis = h.get("axis").and_then(Value::as_str)?;
					let r = rust.iter().find(|r| r.axis == axis)?;
					Some((r.x - h.get("x")?.as_f64()?).abs().max((r.y - h.get("y")?.as_f64()?).abs()))
				}).fold(0.0f64, f64::max);
				println!("  handles-off {:.2} px {}", far, file.display());
			}
			for i in show.get("inputs").and_then(Value::as_arr).unwrap_or(&[]) {
				let (x, y) = (i.get("x").and_then(Value::as_f64).unwrap_or(0.0), i.get("y").and_then(Value::as_f64).unwrap_or(0.0));
				let (kind, button, buttons) = match i.get("type").and_then(Value::as_str) {
					Some("mousePressed") => (MouseKind::Pressed, Button::Left, 1),
					Some("mouseReleased") => (MouseKind::Released, Button::Left, 0),
					_ => (MouseKind::Moved, Button::None, 0),
				};
				studio.input(&Input::Mouse { kind, x, y, button, buttons, click_count: if kind == MouseKind::Moved { 0 } else { 1 }, modifiers: 0 });
			}
			studio.settle();
			let name = show.get("show").and_then(Value::as_str).unwrap_or("").split(':').next().unwrap_or("").to_string();
			let items = show.path(&["draw", "items"]).and_then(Value::as_arr).unwrap_or(&[]);
			let label = format!("{}/{}", doc.file_name().unwrap().to_string_lossy(), file.file_name().unwrap().to_string_lossy());
			shows += 1;
			let g = super::build_gizmos(&studio);
			compare(&items.iter().filter(|i| is_gizmo(i)).cloned().collect::<Vec<_>>(), &g, counts.entry(name).or_default(), &label);
		}
	}
	println!("edit_gizmo_compare: {shows} shows");
	for (name, c) in &counts {
		println!("{name}: {} of {} shows the same ({} drawn); differ by {:?}", c.same, c.shows, c.drawn, c.causes);
		for f in &c.first {
			println!("  {f}");
		}
	}
}

#[test]
fn edit_compare() {
	let Ok(dir) = std::env::var("CC_EDIT_FURNITURE") else {
		eprintln!("edit_compare: CC_EDIT_FURNITURE not set, nothing checked");
		return;
	};
	run(std::path::Path::new(&dir));
}

/// The measure over a furniture corpus folder: prints the counts (and writes them to `CC_EDIT_OUT` when set).
/// A binder that fills the sculpt meshes (cc-viewport `list::bind`) calls it after binding, so the ruler's rays
/// meet the real surfaces.
pub fn run(dir: &std::path::Path) {
	let dir = dir.to_path_buf();
	let mut docs: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("done.json").exists()).collect();
	docs.sort();
	let (mut gizmo, mut key, mut measure) = (Count::default(), Count::default(), Count::default());
	let mut shows = 0;
	let mut build_time = std::time::Duration::ZERO;
	for doc in &docs {
		let mut files: Vec<_> = std::fs::read_dir(doc).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "json") && !p.ends_with("done.json")).collect();
		files.sort();
		for file in files {
			let show = read_json(&file);
			let setup = parse_setup(show.get("setup").unwrap());
			let state = parse_state(show.get("state").unwrap(), None);
			let studio = Studio::seeded(&setup, &state);
			let items = show.path(&["draw", "items"]).and_then(Value::as_arr).unwrap_or(&[]);
			let label = format!("{}/{}", doc.file_name().unwrap().to_string_lossy(), file.file_name().unwrap().to_string_lossy());
			shows += 1;
			let t0 = std::time::Instant::now();
			let g = super::build_gizmos(&studio);
			let k = super::super::key_light_puck::build_puck(&studio);
			build_time += t0.elapsed();
			compare(&items.iter().filter(|i| is_gizmo(i)).cloned().collect::<Vec<_>>(), &g, &mut gizmo, &label);
			compare(&items.iter().filter(|i| is_key_light(i)).cloned().collect::<Vec<_>>(), &k, &mut key, &label);
			if show.get("show").and_then(Value::as_str) == Some("measure") {
				// furniture.mjs: the tool on, two presses at 40 %, 62 % and 60 %, 66 % of the main pane
				let t0 = std::time::Instant::now();
				let mut m = Measure::default();
				set_tool(&mut m, "measure", true);
				let draw = view_draw(&studio);
				let pane = setup.main_pane;
				for (fx, fy) in [(0.4, 0.62), (0.6, 0.66)] {
					let (x, y) = ((pane[0] + pane[2] * fx).round(), (pane[1] + pane[3] * fy).round());
					on_press(&mut m, &draw, &studio.eye.cam, &setup.canvas, x, y, true);
				}
				let built = super::super::measurement::build_measure(&m, &setup);
				build_time += t0.elapsed();
				compare(&items.iter().filter(|i| is_measure(i)).cloned().collect::<Vec<_>>(), &built, &mut measure, &label);
			}
		}
	}
	println!("edit_compare: {shows} shows, built in {:.1} ms", build_time.as_secs_f64() * 1e3);
	let mut report = vec![];
	for (name, c) in [("gizmo", &gizmo), ("keyLight", &key), ("measure", &measure)] {
		println!("{name}: {} of {} shows the same ({} drawn); differ by {:?}", c.same, c.shows, c.drawn, c.causes);
		for f in &c.first {
			println!("  {f}");
		}
		report.push((name, Value::obj(vec![("shows", Value::Num(c.shows as f64)), ("same", Value::Num(c.same as f64)), ("drawn", Value::Num(c.drawn as f64)), ("causes", Value::obj(c.causes.iter().map(|(k, v)| (k.as_str(), Value::Num(*v as f64))).collect()))])));
	}
	if let Ok(out) = std::env::var("CC_EDIT_OUT") {
		std::fs::write(out, Value::obj(report).to_json()).unwrap();
	}
}
