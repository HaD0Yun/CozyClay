//! Port of `src/plan-navigation.js` (275 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! `WORLD.position` (world-scale.js, the scene lane's) is passed in as `world_position`: the module reads it at load
//! for its zoom floor and its centre clamp. `usePlanNavigation` is ported as `PlanNavigation`: its refs are fields,
//! each listener a method, the host's rect and classes an input (`PlanHost`); `publish` hands back what the JS
//! writes (the plan camera's view, the zoom it reports and whether the layout keeps it).

use super::object_patch::to_fixed_text;
use cc_doc::math;

/// Half the plan's height at zoom 1, in metres.
pub const PLAN_EXTENT: f64 = 12.4;
const ZOOM_MAX: f64 = 4.0;
const WHEEL_RATE: f64 = 1.0015;
/// Metres around the content when the view frames it.
const FRAME_MARGIN: f64 = 2.0;

/// The Top-View's view: a centre on the floor and a zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanView {
	pub x: f64,
	pub z: f64,
	pub zoom: f64,
}

/// `ZOOM_MIN`: zoomed all the way out the plan holds the whole floor and a margin.
pub fn zoom_min(world_position: f64) -> f64 {
	PLAN_EXTENT / (world_position * 1.1)
}

/// `clampZoom(zoom)` (a zoom that is not finite is 1).
pub fn clamp_zoom(zoom: f64, world_position: f64) -> f64 {
	ZOOM_MAX.min(zoom_min(world_position).max(if zoom.is_finite() { zoom } else { 1.0 }))
}

/// `clampCentre(value)`.
fn clamp_centre(value: f64, world_position: f64) -> f64 {
	(-world_position).max(world_position.min(value))
}

/// `x.toPrecision(digits)` read back as a number (`Number(...)`): the exact decimal value of the double rounded to
/// `digits` significant digits, a tie going to the larger magnitude. For a finite, non-zero `x`.
pub fn to_precision(x: f64, digits: usize) -> f64 {
	if !x.is_finite() || x == 0.0 {
		return x;
	}
	let exact = format!("{:.1100}", x.abs());
	let all: Vec<u8> = exact.bytes().filter(|b| *b != b'.').collect();
	let dot = exact.find('.').unwrap() as i64;
	let first = all.iter().position(|b| *b != b'0').unwrap();
	// the decimal exponent of the first significant digit
	let mut e = dot - 1 - first as i64;
	let mut kept: Vec<u8> = all[first..first + digits].to_vec();
	if all[first + digits] >= b'5' {
		let mut i = kept.len();
		loop {
			if i == 0 {
				kept.insert(0, b'1');
				kept.pop();
				e += 1;
				break;
			}
			i -= 1;
			if kept[i] == b'9' {
				kept[i] = b'0';
			} else {
				kept[i] += 1;
				break;
			}
		}
	}
	let text = format!("{}e{}", std::str::from_utf8(&kept).unwrap(), e - digits as i64 + 1);
	let v: f64 = text.parse().unwrap();
	if x < 0.0 {
		-v
	} else {
		v
	}
}

/// `roundZoom(zoom)`: three significant digits for the stored zoom (the tag's readout).
pub fn round_zoom(zoom: f64, world_position: f64) -> f64 {
	to_precision(clamp_zoom(zoom, world_position), 3)
}

/// `planZoomLabel(zoom)`: two decimals as before, two significant digits below 0.1.
pub fn plan_zoom_label(zoom: f64) -> String {
	if zoom >= 0.1 {
		// `.replace(/\.?0+$/, "")`
		let text = to_fixed_text(zoom, 2);
		let trimmed = text.trim_end_matches('0');
		if trimmed.len() == text.len() {
			return text;
		}
		return trimmed.strip_suffix('.').unwrap_or(trimmed).to_string();
	}
	// `String(Number(zoom.toPrecision(2)))`; a zoom below 0.1 here is no smaller than the zoom floor, so no exponent
	format!("{}", to_precision(zoom, 2))
}

/// The orthographic plan camera's frustum and centre after `applyPlanView(camera, view, aspect)` (the camera's other
/// fields stay as they were; the caller updates its projection and world matrices from these).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanFrustum {
	pub top: f64,
	pub bottom: f64,
	pub left: f64,
	pub right: f64,
	pub x: f64,
	pub z: f64,
}

/// `applyPlanView(camera, view, aspect)`.
pub fn apply_plan_view(view: &PlanView, aspect: f64, world_position: f64) -> PlanFrustum {
	let extent = PLAN_EXTENT / clamp_zoom(view.zoom, world_position);
	PlanFrustum { top: extent, bottom: -extent, left: -extent * aspect, right: extent * aspect, x: view.x, z: view.z }
}

/// A footprint the board's content covers: `{ x, z, yaw, width, depth }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanBox {
	pub x: f64,
	pub z: f64,
	/// `box.yaw ?? 0` is read by the caller: None is 0.
	pub yaw: Option<f64>,
	pub width: f64,
	pub depth: f64,
}

/// `{ minX, maxX, minZ, maxZ }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
	pub min_x: f64,
	pub max_x: f64,
	pub min_z: f64,
	pub max_z: f64,
}

/// `planContentBounds({ points, boxes })`: the floor box the content covers, or None. A point is `(x, z)`; a
/// missing point (`null` in the list) is left out by the caller.
pub fn plan_content_bounds(points: &[(f64, f64)], boxes: &[PlanBox]) -> Option<Bounds> {
	let (mut min_x, mut max_x, mut min_z, mut max_z) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	let mut add = |x: f64, z: f64| {
		if !x.is_finite() || !z.is_finite() {
			return;
		}
		min_x = min_x.min(x);
		max_x = max_x.max(x);
		min_z = min_z.min(z);
		max_z = max_z.max(z);
	};
	for &(x, z) in points {
		add(x, z);
	}
	for b in boxes {
		let yaw = b.yaw.unwrap_or(0.0);
		let (cos, sin) = (math::cos(yaw), math::sin(yaw));
		for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
			let lx = (u * b.width) / 2.0;
			let lz = (v * b.depth) / 2.0;
			add(b.x + lx * cos + lz * sin, b.z - lx * sin + lz * cos);
		}
	}
	if min_x <= max_x {
		Some(Bounds { min_x, max_x, min_z, max_z })
	} else {
		None
	}
}

/// `travelPoints(ids, frameCount, at, step = 6)`: where bodies are over the timeline, every `step` frames and at the
/// last one; the points `at` answers nothing for are left out.
pub fn travel_points<I: Clone, P>(ids: &[I], frame_count: f64, mut at: impl FnMut(&I, f64) -> Option<P>, step: f64) -> Vec<P> {
	let mut points = Vec::new();
	for id in ids {
		let mut frame = 0.0;
		while frame < frame_count {
			points.push(at(id, frame));
			frame += step;
		}
		points.push(at(id, 0f64.max(frame_count - 1.0)));
	}
	points.into_iter().flatten().collect()
}

/// `openingPlanView(bounds, aspect, zoom)`: the framing the plan opens with.
pub fn opening_plan_view(bounds: Option<&Bounds>, aspect: f64, zoom: f64, world_position: f64) -> PlanView {
	let kept = PlanView { x: 0.0, z: 0.0, zoom: clamp_zoom(zoom, world_position) };
	let Some(b) = bounds else { return kept };
	let half = PLAN_EXTENT / kept.zoom;
	let inside = b.min_x.abs().max(b.max_x.abs()) <= half * aspect && b.min_z.abs().max(b.max_z.abs()) <= half;
	if inside {
		return kept;
	}
	let need_half = ((b.max_z - b.min_z) / 2.0).max((b.max_x - b.min_x) / 2.0 / aspect) + FRAME_MARGIN;
	PlanView {
		x: clamp_centre((b.min_x + b.max_x) / 2.0, world_position),
		z: clamp_centre((b.min_z + b.max_z) / 2.0, world_position),
		zoom: clamp_zoom(kept.zoom.min(PLAN_EXTENT / need_half), world_position),
	}
}

/// `pannedPlanView(view, dx, dy, paneHeight)`: the floor under the pointer follows a movement in CSS pixels.
pub fn panned_plan_view(view: &PlanView, dx: f64, dy: f64, pane_height: f64, world_position: f64) -> PlanView {
	let per_pixel = (2.0 * PLAN_EXTENT) / clamp_zoom(view.zoom, world_position) / 1f64.max(pane_height);
	PlanView { x: clamp_centre(view.x - dx * per_pixel, world_position), z: clamp_centre(view.z - dy * per_pixel, world_position), zoom: view.zoom }
}

/// `zoomedPlanView(view, factor, u, v, aspect)`: zoom about a pane point, keeping the floor point there.
pub fn zoomed_plan_view(view: &PlanView, factor: f64, u: f64, v: f64, aspect: f64, world_position: f64) -> PlanView {
	let zoom = clamp_zoom(view.zoom * factor, world_position);
	let before = PLAN_EXTENT / clamp_zoom(view.zoom, world_position);
	let after = PLAN_EXTENT / zoom;
	PlanView { x: clamp_centre(view.x + u * aspect * (before - after), world_position), z: clamp_centre(view.z + v * (before - after), world_position), zoom }
}

/// The Top-View host as the listeners read it: its rect (`getBoundingClientRect`) and its classes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanHost {
	pub left: f64,
	pub top: f64,
	pub width: f64,
	pub height: f64,
	/// `classList.contains("plan")`.
	pub plan: bool,
	/// `classList.contains("collapsed")`.
	pub collapsed: bool,
}

impl PlanHost {
	/// `aspectOf(host)`.
	pub fn aspect(&self) -> f64 {
		if self.width > 1.0 && self.height > 1.0 {
			self.width / self.height
		} else {
			1.0
		}
	}
}

/// What one `publish(next, zoom)` wrote: the view the plan camera now carries (`userData.planView`, applied with the
/// host's aspect), and the zoom reported to `onPlanZoom(stored, kept)` when the change names one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Published {
	pub view: PlanView,
	pub frustum: PlanFrustum,
	/// `(roundZoom(next.zoom), zoom === "kept")`.
	pub reported: Option<(f64, bool)>,
}

/// What a listener did with its event: whether it called `preventDefault` / `stopPropagation`, and what it published.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanEventOut {
	pub prevent_default: bool,
	pub stop_propagation: bool,
	pub published: Option<Published>,
	/// `host.style.cursor` when the listener set it ("grabbing" or "").
	pub cursor: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Pan {
	x: f64,
	y: f64,
	chord: bool,
}

/// How a changed zoom is told: "kept" (the wheel's, the layout keeps it) or "shown" (a framing's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomKind {
	Kept,
	Shown,
}

/// `usePlanNavigation({ hostRef, planCamRef, planZoom, onPlanZoom, content, open })`: the view gestures on the
/// Top-View host. The board's content (for the opening framing) is handed in as bounds where the JS calls
/// `content()`.
#[derive(Debug, Clone)]
pub struct PlanNavigation {
	pub world_position: f64,
	/// `view` ref.
	pub view: PlanView,
	/// `keptZoom` ref: the zoom the layout keeps.
	pub kept_zoom: f64,
	/// `home` ref.
	pub home: Option<PlanView>,
	pan: Option<Pan>,
	hovered: bool,
	stroke: bool,
}

impl PlanNavigation {
	/// The hook's first render with `planZoom` (default 1).
	pub fn new(plan_zoom: f64, world_position: f64) -> Self {
		PlanNavigation { world_position, view: PlanView { x: 0.0, z: 0.0, zoom: clamp_zoom(plan_zoom, world_position) }, kept_zoom: plan_zoom, home: None, pan: None, hovered: false, stroke: false }
	}

	/// `publish(next, zoom)`.
	fn publish(&mut self, next: PlanView, zoom: Option<ZoomKind>, host: &PlanHost) -> Published {
		self.view = next;
		let frustum = apply_plan_view(&next, host.aspect(), self.world_position);
		let reported = zoom.map(|kind| {
			let stored = round_zoom(next.zoom, self.world_position);
			if kind == ZoomKind::Kept {
				self.kept_zoom = stored;
			}
			(stored, kind == ZoomKind::Kept)
		});
		Published { view: next, frustum, reported }
	}

	/// The effect on `planZoom`: a zoom set elsewhere (a restored layout) is the view's zoom too. None when the prop
	/// is this view's echo (the JS then only hands the camera the view it holds).
	pub fn set_plan_zoom(&mut self, plan_zoom: f64, host: &PlanHost) -> Option<Published> {
		if plan_zoom != self.kept_zoom {
			self.kept_zoom = plan_zoom;
			let next = PlanView { zoom: clamp_zoom(plan_zoom, self.world_position), ..self.view };
			return Some(self.publish(next, Some(ZoomKind::Kept), host));
		}
		None
	}

	/// `openingView(host)` with the board's content bounds.
	fn opening_view(&self, bounds: Option<&Bounds>, host: &PlanHost) -> PlanView {
		opening_plan_view(bounds, host.aspect(), self.kept_zoom, self.world_position)
	}

	/// The effect on `open`: each time the Top-View comes up for a drawing it frames what matters.
	pub fn set_open(&mut self, open: bool, bounds: Option<&Bounds>, host: &PlanHost) -> Option<Published> {
		if !open {
			return None;
		}
		let home = self.opening_view(bounds, host);
		self.home = Some(home);
		Some(self.publish(home, Some(ZoomKind::Shown), host))
	}

	/// The host's capture `pointerdown`.
	pub fn on_down(&mut self, button: i32, alt: bool, client: [f64; 2], host: &PlanHost) -> PlanEventOut {
		let mut out = PlanEventOut::default();
		if !host.plan {
			return out;
		}
		self.stroke = button == 0 && !alt;
		if self.stroke || button > 2 {
			return out;
		}
		out.prevent_default = true;
		out.stop_propagation = true;
		self.pan = Some(Pan { x: client[0], y: client[1], chord: false });
		out.cursor = Some("grabbing");
		out
	}

	/// The window's capture `pointermove`.
	pub fn on_move(&mut self, buttons: i32, client: [f64; 2], host: &PlanHost) -> PlanEventOut {
		let mut out = PlanEventOut::default();
		let chord = self.stroke && (buttons & 6) != 0 && host.plan;
		if self.pan.is_some_and(|p| p.chord) && !chord {
			self.pan = None;
			return out;
		}
		if self.pan.is_none() && !chord {
			return out;
		}
		let pan = self.pan.get_or_insert(Pan { x: client[0], y: client[1], chord: true });
		let dx = client[0] - pan.x;
		let dy = client[1] - pan.y;
		pan.x = client[0];
		pan.y = client[1];
		if dx != 0.0 || dy != 0.0 {
			let next = panned_plan_view(&self.view, dx, dy, host.height, self.world_position);
			out.published = Some(self.publish(next, None, host));
		}
		out
	}

	/// `endPan`: the window's `pointerup`, `pointercancel` and `blur`.
	pub fn end_pan(&mut self) -> PlanEventOut {
		let mut out = PlanEventOut::default();
		self.stroke = false;
		if self.pan.is_none() {
			return out;
		}
		self.pan = None;
		out.cursor = Some("");
		out
	}

	/// The host's `wheel`.
	pub fn on_wheel(&mut self, delta_x: f64, delta_y: f64, client: [f64; 2], host: &PlanHost) -> PlanEventOut {
		let mut out = PlanEventOut { prevent_default: true, ..Default::default() };
		self.hovered = true;
		if delta_x.abs() > delta_y.abs() {
			if host.plan {
				let next = panned_plan_view(&self.view, -delta_x, 0.0, host.height, self.world_position);
				out.published = Some(self.publish(next, None, host));
			}
			return out;
		}
		let u = if host.width > 1.0 { ((client[0] - host.left) / host.width) * 2.0 - 1.0 } else { 0.0 };
		let v = if host.height > 1.0 { ((client[1] - host.top) / host.height) * 2.0 - 1.0 } else { 0.0 };
		let factor = math::pow(WHEEL_RATE, -delta_y);
		let next = if host.plan {
			zoomed_plan_view(&self.view, factor, u, v, host.aspect(), self.world_position)
		} else {
			PlanView { zoom: clamp_zoom(self.view.zoom * factor, self.world_position), ..self.view }
		};
		out.published = Some(self.publish(next, Some(ZoomKind::Kept), host));
		out
	}

	/// The window's capture `keydown`: Home over the Top-View returns to its opening framing. `typing` is
	/// `isTyping(event.target)`.
	pub fn on_key(&mut self, code: &str, typing: bool, bounds: Option<&Bounds>, host: &PlanHost) -> PlanEventOut {
		let mut out = PlanEventOut::default();
		if code != "Home" || typing || !self.hovered || !host.plan || host.collapsed {
			return out;
		}
		out.prevent_default = true;
		out.stop_propagation = true;
		let next = self.home.unwrap_or_else(|| self.opening_view(bounds, host));
		out.published = Some(self.publish(next, Some(ZoomKind::Shown), host));
		out
	}

	/// The host's `pointerenter`.
	pub fn on_enter(&mut self) {
		self.hovered = true;
	}

	/// The host's `pointerleave`.
	pub fn on_leave(&mut self) {
		self.hovered = false;
	}

	/// The host's `contextmenu`: true when it calls `preventDefault`.
	pub fn on_menu(&self, host: &PlanHost) -> bool {
		host.plan
	}

	/// The cleanup when the listeners go (`pan.current = null`).
	pub fn detach(&mut self) {
		self.pan = None;
	}

	/// The hook's answer `isPanMove(event)`: true when a window pointermove belongs to a pan.
	pub fn is_pan_move(&self, buttons: i32, host: &PlanHost) -> bool {
		self.pan.is_some() || ((buttons & 6) != 0 && host.plan)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::read_json;
	use cc_doc::json::Value;

	#[test]
	fn label_and_precision() {
		assert_eq!(plan_zoom_label(1.0), "1");
		assert_eq!(plan_zoom_label(1.5), "1.5");
		assert_eq!(plan_zoom_label(0.25), "0.25");
		assert_eq!(plan_zoom_label(0.0041), "0.0041");
		assert_eq!(to_precision(0.04696969, 3), 0.047);
		assert_eq!(to_precision(9.996, 3), 10.0);
		assert_eq!(to_precision(123456.0, 2), 120000.0);
	}

	/// Against the JS module run in Node (handles/parity/plan-navigation.mjs), when its output is given:
	/// CC_VIEW_PLAN_REF=<file>.
	#[test]
	fn plan_navigation_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_PLAN_REF") else { return };
		let reference = read_json(std::path::Path::new(&path));
		let wp = reference.get("worldPosition").and_then(Value::as_f64).unwrap();
		let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
		let close = |a: f64, b: f64| a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
		let view_of = |v: &Value| PlanView { x: num(v, "x"), z: num(v, "z"), zoom: num(v, "zoom") };
		let bounds_of = |v: &Value| if v.is_null() { None } else { Some(Bounds { min_x: num(v, "minX"), max_x: num(v, "maxX"), min_z: num(v, "minZ"), max_z: num(v, "maxZ") }) };
		let mut checked = 0;
		for case in reference.get("cases").and_then(Value::as_arr).unwrap() {
			let kind = case.get("kind").and_then(Value::as_str).unwrap();
			let args = case.get("args").unwrap();
			let want = case.get("out").unwrap();
			match kind {
				"label" => assert_eq!(plan_zoom_label(num(args, "zoom")), want.as_str().unwrap(), "{case:?}"),
				"round" => assert_eq!(round_zoom(num(args, "zoom"), wp), want.as_f64().unwrap(), "{case:?}"),
				"bounds" => {
					let points: Vec<(f64, f64)> = args.get("points").and_then(Value::as_arr).unwrap().iter().map(|p| (num(p, "x"), num(p, "z"))).collect();
					let boxes: Vec<PlanBox> = args
						.get("boxes")
						.and_then(Value::as_arr)
						.unwrap()
						.iter()
						.map(|b| PlanBox { x: num(b, "x"), z: num(b, "z"), yaw: b.get("yaw").and_then(Value::as_f64), width: num(b, "width"), depth: num(b, "depth") })
						.collect();
					let got = plan_content_bounds(&points, &boxes);
					let want = bounds_of(want);
					match (got, want) {
						(None, None) => {}
						(Some(g), Some(w)) => assert!(close(g.min_x, w.min_x) && close(g.max_x, w.max_x) && close(g.min_z, w.min_z) && close(g.max_z, w.max_z), "{case:?} {g:?}"),
						_ => panic!("{case:?} {got:?}"),
					}
				}
				"opening" | "panned" | "zoomed" => {
					let got = match kind {
						"opening" => opening_plan_view(bounds_of(args.get("bounds").unwrap()).as_ref(), num(args, "aspect"), num(args, "zoom"), wp),
						"panned" => panned_plan_view(&view_of(args.get("view").unwrap()), num(args, "dx"), num(args, "dy"), num(args, "paneHeight"), wp),
						_ => zoomed_plan_view(&view_of(args.get("view").unwrap()), num(args, "factor"), num(args, "u"), num(args, "v"), num(args, "aspect"), wp),
					};
					let w = view_of(want);
					assert!(close(got.x, w.x) && close(got.z, w.z) && close(got.zoom, w.zoom), "{case:?} {got:?}");
				}
				"travel" => {
					let frame_count = num(args, "frameCount");
					let step = num(args, "step");
					let ids: Vec<f64> = args.get("ids").and_then(Value::as_arr).unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
					// the reference's `at`: frame 7 of id 2 answers nothing, else id * 1000 + frame
					let got = travel_points(&ids, frame_count, |id, f| if *id == 2.0 && f == 7.0 { None } else { Some(id * 1000.0 + f) }, step);
					let want: Vec<f64> = want.as_arr().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
					assert_eq!(got, want, "{case:?}");
				}
				_ => panic!("unknown kind {kind}"),
			}
			checked += 1;
		}
		eprintln!("plan navigation: {checked} cases the same as the JS");
	}
}
