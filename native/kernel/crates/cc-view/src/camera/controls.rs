//! Port of `src/controls.jsx` (384 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! `FlyControls` is a React component that installs canvas and window listeners and a `useFrame`; here it is the
//! state those listeners keep (`EditorEye`, `Gesture`) and one function per listener. Pointer lock is never granted
//! headless (the oracle's page and this port), so moves use client deltas, as the JS does while a lock is pending.

use super::fly_speed::step_fly_speed;
use super::nav_signal::announce_nav;
use super::three_math::{clamp, js_max, Euler, EulerOrder, Matrix4, Quaternion, Spherical, Vector3};
use super::{CameraCtx, Claim, EditorEye};
use crate::types::{Button, CamState, Input, KeyKind, MouseKind};
use cc_doc::math;

pub const MOVE_SPEED: f64 = 2.6;
pub const CRANE_SPEED: f64 = 1.3;
pub const LOOK_SENS: f64 = 0.0032;
pub const ORBIT_SENS: f64 = 0.006;
pub const PAN_SENS: f64 = 0.0022;
pub const DOLLY_STEP: f64 = 0.0016;
pub const PITCH_LIMIT: f64 = (85.0 * math::PI) / 180.0;
pub const BOOST: f64 = 2.6;
pub const MIN_ORBIT_RADIUS: f64 = 0.6;

/// JS `forwardFrom(yaw, pitch)`: the unit forward vector of a YXZ-ordered camera.
pub fn forward_from(yaw: f64, pitch: f64) -> Vector3 {
	Vector3::new(-math::sin(yaw) * math::cos(pitch), math::sin(pitch), -math::cos(yaw) * math::cos(pitch))
}

/// JS `aimAt(position, target)`: `(yaw, pitch)` that point a camera at `target`.
pub fn aim_at(position: Vector3, target: Vector3) -> (f64, f64) {
	let dx = target.x - position.x;
	let dy = target.y - position.y;
	let dz = target.z - position.z;
	(math::atan2(-dx, -dz), math::atan2(dy, js_max(math::hypot(dx, dz), 1e-6)))
}

/// The kind of a held navigation (FlyControls `gesture.current`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureKind {
	Fly,
	Pan,
	Orbit,
}

/// FlyControls' `gesture.current`: `{ kind, pointerId, button, x, y, pivot, changed }`.
#[derive(Debug, Clone, PartialEq)]
pub struct Gesture {
	pub kind: GestureKind,
	pub button: Button,
	pub x: f64,
	pub y: f64,
	pub pivot: Option<Vector3>,
	pub changed: bool,
}

/// `camera.rotation.order = "YXZ"; camera.rotation.set(x, y, z)`: the quaternion follows the Euler, and the world
/// matrix is what the next render's `updateMatrixWorld` gives (the camera's parent, the scene, is the identity).
pub fn set_rotation(cam: &mut CamState, x: f64, y: f64, z: f64) {
	let q = Quaternion::from_euler(Euler::new(x, y, z, EulerOrder::YXZ));
	cam.quaternion = q.to_arr();
	update_world(cam);
}

/// `updateMatrixWorld`: `matrixWorld = compose(position, quaternion, (1, 1, 1))`.
pub fn update_world(cam: &mut CamState) {
	let m = Matrix4::compose(Vector3::from_arr(cam.position), Quaternion::from_arr(cam.quaternion), Vector3::new(1.0, 1.0, 1.0));
	cam.world = m.e;
}

/// The yaw and pitch a camera's YXZ rotation shows.
pub fn look_of(cam: &CamState) -> (f64, f64) {
	let e = Euler::from_quaternion(Quaternion::from_arr(cam.quaternion), EulerOrder::YXZ);
	(e.y, e.x)
}

fn button_bit(b: Button) -> u32 {
	match b {
		Button::Left => 1,
		Button::Right => 2,
		Button::Middle => 4,
		Button::None => 0,
	}
}

/// `e.button` as the DOM numbers it (0 left, 1 middle, 2 right; -1 for a move).
fn dom_button(b: Button) -> i32 {
	match b {
		Button::Left => 0,
		Button::Middle => 1,
		Button::Right => 2,
		Button::None => -1,
	}
}

/// The DOM pointer event a mouse event becomes: a press is `pointerdown` only when it is the first button down (the
/// others are chorded `pointermove`s), a release is `pointerup` only when it lifts the last button.
enum Pointer {
	Down,
	Move,
	Up,
}

fn pointer_of(kind: MouseKind, button: Button, buttons: u32) -> Pointer {
	match kind {
		MouseKind::Moved => Pointer::Move,
		MouseKind::Pressed => {
			if buttons & !button_bit(button) == 0 {
				Pointer::Down
			} else {
				Pointer::Move
			}
		}
		MouseKind::Released => {
			if buttons == 0 {
				Pointer::Up
			} else {
				Pointer::Move
			}
		}
	}
}

/// FlyControls' `resolvePivot(cam)`: the caller's pivot (the selection), or a point 3 m down the lens.
fn resolve_pivot(eye: &EditorEye, ctx: &CameraCtx) -> Vector3 {
	if let Some(p) = ctx.pivot {
		return Vector3::from_arr(p);
	}
	Vector3::from_arr(eye.cam.position).add_scaled_vector(forward_from(eye.yaw, eye.pitch), 3.0)
}

fn on_pointer_down(eye: &mut EditorEye, button: Button, x: f64, y: f64, alt: bool, ctx: &CameraCtx) -> Claim {
	if eye.gesture.is_some() {
		return Claim::Passed;
	}
	let b = dom_button(button);
	let orbit = b == 0 && alt;
	let kind = if b == 2 {
		GestureKind::Fly
	} else if b == 1 {
		GestureKind::Pan
	} else if orbit {
		GestureKind::Orbit
	} else {
		return Claim::Passed;
	};
	let pivot = if kind == GestureKind::Orbit { Some(resolve_pivot(eye, ctx)) } else { None };
	eye.gesture = Some(Gesture { kind, button, x, y, pivot, changed: false });
	eye.cursor = match kind {
		GestureKind::Fly => "crosshair",
		GestureKind::Pan => "grabbing",
		GestureKind::Orbit => "move",
	}
	.to_string();
	if kind == GestureKind::Fly {
		eye.flying = true;
	}
	announce_nav(
		match kind {
			GestureKind::Fly => "fly",
			GestureKind::Pan => "pan",
			GestureKind::Orbit => "orbit",
		},
		None,
	);
	Claim::Taken
}

fn on_pointer_move(eye: &mut EditorEye, x: f64, y: f64, ctx: &CameraCtx) {
	let Some(active) = eye.gesture.as_mut() else { return };
	let dx = x - active.x;
	let dy = y - active.y;
	active.x = x;
	active.y = y;
	let moved = dx != 0.0 || dy != 0.0;
	match active.kind {
		GestureKind::Fly => {
			active.changed = active.changed || moved;
			eye.yaw -= dx * LOOK_SENS;
			eye.pitch -= dy * LOOK_SENS;
			eye.pitch = clamp(eye.pitch, -PITCH_LIMIT, PITCH_LIMIT);
		}
		GestureKind::Pan => {
			active.changed = active.changed || moved;
			let pivot = resolve_pivot(eye, ctx);
			let pos = Vector3::from_arr(eye.cam.position);
			let distance = js_max(pos.distance_to(pivot), 1.0);
			let right = Vector3::new(math::cos(eye.yaw), 0.0, -math::sin(eye.yaw));
			let up = Vector3::new(0.0, 1.0, 0.0);
			let mut p = pos.add_scaled_vector(right, -dx * PAN_SENS * distance);
			p = p.add_scaled_vector(up, dy * PAN_SENS * distance);
			p.y = js_max(p.y, 0.12);
			eye.cam.position = p.to_arr();
		}
		GestureKind::Orbit => {
			let stored = active.pivot;
			active.changed = active.changed || moved;
			let pivot = match stored {
				Some(p) => p,
				None => resolve_pivot(eye, ctx),
			};
			let pos = Vector3::from_arr(eye.cam.position);
			let offset = pos.sub(pivot);
			let radius = js_max(offset.length(), MIN_ORBIT_RADIUS);
			let mut s = Spherical::from_vector3(offset);
			s.radius = radius;
			s.theta -= dx * ORBIT_SENS;
			s.phi = clamp(s.phi + dy * ORBIT_SENS, 0.08, math::PI - 0.08);
			let mut p = pivot.add(Vector3::from_spherical(s));
			p.y = js_max(p.y, 0.12);
			eye.cam.position = p.to_arr();
			let (yaw, pitch) = aim_at(p, pivot);
			eye.yaw = yaw;
			eye.pitch = pitch;
		}
	}
}

/// FlyControls' `endGesture(e)`; `button` is the released button (None for an event with no pointer).
fn end_gesture(eye: &mut EditorEye, button: Option<Button>) {
	let Some(active) = eye.gesture.as_ref() else { return };
	if let Some(b) = button {
		if b != active.button {
			return;
		}
	}
	eye.gesture = None;
	eye.keys.clear();
	eye.cursor = String::new();
	eye.flying = false;
}

/// The key FlyControls' `KEY_BY_CODE` maps a physical key to.
fn key_by_code(code: &str) -> Option<&'static str> {
	Some(match code {
		"KeyW" => "w",
		"KeyA" => "a",
		"KeyS" => "s",
		"KeyD" => "d",
		"KeyQ" => "q",
		"KeyE" => "e",
		"ShiftLeft" | "ShiftRight" => "shift",
		_ => return None,
	})
}

/// FlyControls' listeners for one input, in the DOM's order (the window's capture-phase Escape first). `Taken` when
/// the input must not reach the next listener: a navigation press (stopPropagation), Escape ending a hold
/// (stopPropagation), and any key while flying (App's `onKeyDown` stands down on `flyingRef`).
pub fn fly_controls_input(eye: &mut EditorEye, input: &Input, ctx: &CameraCtx) -> Claim {
	if !ctx.enabled {
		return Claim::Passed;
	}
	match input {
		Input::Frame(_) => Claim::Passed,
		Input::Mouse { kind, x, y, button, buttons, modifiers, .. } => match pointer_of(*kind, *button, *buttons) {
			Pointer::Down => on_pointer_down(eye, *button, *x, *y, modifiers & crate::types::modifiers::ALT != 0, ctx),
			Pointer::Move => {
				on_pointer_move(eye, *x, *y, ctx);
				Claim::Passed
			}
			Pointer::Up => {
				// the canvas' pointerup, then the window's (the second finds no gesture)
				end_gesture(eye, Some(*button));
				Claim::Passed
			}
		},
		Input::Wheel { delta_y, .. } => {
			if eye.gesture.as_ref().map(|g| g.kind) == Some(GestureKind::Fly) {
				eye.speed = step_fly_speed(eye.speed, *delta_y);
				return Claim::Taken;
			}
			let p = Vector3::from_arr(eye.cam.position).add_scaled_vector(forward_from(eye.yaw, eye.pitch), -delta_y * DOLLY_STEP);
			eye.cam.position = p.to_arr();
			announce_nav("dolly", None);
			Claim::Taken
		}
		Input::Key { kind: KeyKind::Down, code, key, .. } => {
			// onEscapeCapture (window, capture phase)
			if key == "Escape" && eye.gesture.is_some() {
				end_gesture(eye, None);
				return Claim::Taken;
			}
			// onKeyDown: movement keys are live only during a fly
			if eye.gesture.as_ref().map(|g| g.kind) != Some(GestureKind::Fly) {
				return Claim::Passed;
			}
			if let Some(k) = key_by_code(code) {
				if !eye.keys.iter().any(|h| h == k) {
					if k != "shift" {
						announce_nav("walk", Some(k));
					}
					eye.keys.push(k.to_string());
				}
			}
			if eye.flying {
				Claim::Taken
			} else {
				Claim::Passed
			}
		}
		Input::Key { kind: KeyKind::Up, code, .. } => {
			if let Some(k) = key_by_code(code) {
				eye.keys.retain(|h| h != k);
			}
			Claim::Passed
		}
	}
}

/// FlyControls' `useFrame((_, delta) => ...)`: the rotation from the look angles, then WASD walking and Q/E crane
/// during a fly, `delta` seconds after the last frame.
pub fn fly_controls_frame(eye: &mut EditorEye, enabled: bool, delta: f64) {
	set_rotation(&mut eye.cam, eye.pitch, eye.yaw, 0.0);
	if !enabled || eye.keys.is_empty() {
		return;
	}
	let has = |k: &str| eye.keys.iter().any(|h| h == k);
	let boost = if has("shift") { BOOST } else { 1.0 };
	let dt = delta.min(0.1);
	let step = MOVE_SPEED * eye.speed * boost * dt;
	let forward = Vector3::new(-math::sin(eye.yaw), 0.0, -math::cos(eye.yaw));
	let right = Vector3::new(math::cos(eye.yaw), 0.0, -math::sin(eye.yaw));
	let mut p = Vector3::from_arr(eye.cam.position);
	if has("w") {
		p = p.add_scaled_vector(forward, step);
	}
	if has("s") {
		p = p.add_scaled_vector(forward, -step);
	}
	if has("d") {
		p = p.add_scaled_vector(right, step);
	}
	if has("a") {
		p = p.add_scaled_vector(right, -step);
	}
	let crane = CRANE_SPEED * eye.speed * boost * dt;
	if has("e") {
		p.y += crane;
	}
	if has("q") {
		p.y -= crane;
	}
	p.y = js_max(p.y, 0.12);
	eye.cam.position = p.to_arr();
	update_world(&mut eye.cam);
	if let Some(g) = eye.gesture.as_mut() {
		g.changed = true;
	}
}
