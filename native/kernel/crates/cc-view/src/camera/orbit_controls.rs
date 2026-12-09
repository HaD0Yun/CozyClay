//! Port of the orbit controls the sculpt turntable mounts (sculpt-stage.jsx: the drei wrapper over three-stdlib 2.36.1
//! `OrbitControls`, three r187), lane page-modes: a perspective camera turned around a target by the mouse, dollied by
//! the wheel and the middle button, panned by the right button (or a modified left), and turned by itself while
//! `auto_rotate` is on (one step per drawn frame, as the wrapper's `useFrame` calls `update()`). The JS is the
//! specification; the order of float operations is the JS's.
//!
//! As the Studio mounts it: damping off, keys not connected (`keyEvents` false), `zoomToCursor` off, screen-space
//! panning, every enable flag on, the camera's up +y (so the up-space turn is the identity). Not ported: touch
//! (TOUCH_ROTATE, TOUCH_DOLLY_PAN; the Studio's Sculpt mode is a desktop pointer mode), the arrow-key pan, an
//! orthographic camera, the azimuth limits (the Studio sets none), `reset`/`saveState`.
//!
//! `object.matrix` is kept as three keeps it: written by `updateMatrix` inside `lookAt` (the new position with the
//! rotation from before the turn) and by the render's `updateMatrixWorld` (`rendered`); `pan` reads its columns, so a
//! pan uses the rotation of the last write, as in the page.
use super::three_math::{camera_look_at_quaternion, js_max, js_min, Matrix4, Quaternion, Spherical, Vector3};
use crate::types::CamState;
use cc_doc::math;

/// `OrbitControls` `STATE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
	None,
	Rotate,
	Dolly,
	Pan,
}

/// One input the controls listen to: the element's `pointerdown`, `pointercancel` and `wheel`, the document's
/// `pointermove` and `pointerup` (listened to while a pointer is down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OrbitInput {
	Down { pointer_id: i64, button: i32, client_x: f64, client_y: f64, modified: bool },
	Move { client_x: f64, client_y: f64 },
	Up { pointer_id: i64 },
	Cancel { pointer_id: i64 },
	Wheel { delta_y: f64 },
}

/// The controls' events (`start`, `change`, `end`) an input or an update dispatched, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrbitEvent {
	Start,
	Change,
	End,
}

const EPS: f64 = 0.000001;

#[derive(Debug, Clone, PartialEq)]
pub struct OrbitControls {
	pub enabled: bool,
	pub target: Vector3,
	pub min_distance: f64,
	pub max_distance: f64,
	pub min_polar_angle: f64,
	pub max_polar_angle: f64,
	pub zoom_speed: f64,
	pub rotate_speed: f64,
	pub pan_speed: f64,
	pub auto_rotate: bool,
	pub auto_rotate_speed: f64,
	/// The element's `clientWidth`, `clientHeight` (the canvas): rotate and pan read the height.
	pub client_height: f64,
	pub state: State,
	delta_theta: f64,
	delta_phi: f64,
	scale: f64,
	pan_offset: Vector3,
	rotate_start: (f64, f64),
	pan_start: (f64, f64),
	dolly_start: (f64, f64),
	/// `pointers`: the pointer ids down, a repeated id kept as often as it was pressed.
	pub pointers: Vec<i64>,
	last_position: Vector3,
	last_quaternion: Quaternion,
	/// The rotation of `object.matrix` (its last `updateMatrix`).
	pub matrix_quaternion: Quaternion,
	pub events: Vec<OrbitEvent>,
}

impl OrbitControls {
	/// `new OrbitControls(camera)`: its fields' defaults, then the constructor's own `update()`.
	pub fn new(camera: &mut CamState, client_height: f64) -> OrbitControls {
		let mut c = OrbitControls {
			enabled: true,
			target: Vector3::new(0.0, 0.0, 0.0),
			min_distance: 0.0,
			max_distance: f64::INFINITY,
			min_polar_angle: 0.0,
			max_polar_angle: math::PI,
			zoom_speed: 1.0,
			rotate_speed: 1.0,
			pan_speed: 1.0,
			auto_rotate: false,
			auto_rotate_speed: 2.0,
			client_height,
			state: State::None,
			delta_theta: 0.0,
			delta_phi: 0.0,
			scale: 1.0,
			pan_offset: Vector3::new(0.0, 0.0, 0.0),
			rotate_start: (0.0, 0.0),
			pan_start: (0.0, 0.0),
			dolly_start: (0.0, 0.0),
			pointers: Vec::new(),
			last_position: Vector3::new(0.0, 0.0, 0.0),
			last_quaternion: Quaternion::default(),
			matrix_quaternion: Quaternion::from_arr(camera.quaternion),
			events: Vec::new(),
		};
		c.update(camera);
		c
	}

	fn rotate_left(&mut self, angle: f64) {
		self.delta_theta -= angle;
	}

	fn rotate_up(&mut self, angle: f64) {
		self.delta_phi -= angle;
	}

	/// `getAutoRotationAngle()`.
	fn auto_rotation_angle(&self) -> f64 {
		2.0 * math::PI / 60.0 / 60.0 * self.auto_rotate_speed
	}

	/// `getZoomScale()`.
	fn zoom_scale(&self) -> f64 {
		math::pow(0.95, self.zoom_speed)
	}

	fn clamp_distance(&self, d: f64) -> f64 {
		js_max(self.min_distance, js_min(self.max_distance, d))
	}

	/// `update()`: the camera put on its sphere around the target and turned to it; true when it moved (`change`).
	pub fn update(&mut self, camera: &mut CamState) -> bool {
		let position = Vector3::from_arr(camera.position);
		let offset = position.sub(self.target);
		let mut s = Spherical::from_vector3(offset);
		if self.auto_rotate && self.state == State::None {
			let a = self.auto_rotation_angle();
			self.rotate_left(a);
		}
		s.theta += self.delta_theta;
		s.phi += self.delta_phi;
		s.phi = js_max(self.min_polar_angle, js_min(self.max_polar_angle, s.phi));
		// makeSafe
		s.phi = js_max(EPS, js_min(math::PI - EPS, s.phi));
		self.target = self.target.add(self.pan_offset);
		s.radius = self.clamp_distance(s.radius * self.scale);
		let offset = Vector3::from_spherical(s);
		let position = self.target.add(offset);
		camera.position = position.to_arr();
		// lookAt: updateWorldMatrix first (the matrix takes the new position, the old rotation), then the turn
		self.matrix_quaternion = Quaternion::from_arr(camera.quaternion);
		let q = camera_look_at_quaternion(position, self.target, Vector3::from_arr(camera.up));
		camera.quaternion = q.to_arr();
		self.delta_theta = 0.0;
		self.delta_phi = 0.0;
		self.pan_offset = Vector3::new(0.0, 0.0, 0.0);
		self.scale = 1.0;
		let dq = self.last_quaternion.x * q.x + self.last_quaternion.y * q.y + self.last_quaternion.z * q.z + self.last_quaternion.w * q.w;
		let d = self.last_position.sub(position);
		if d.x * d.x + d.y * d.y + d.z * d.z > EPS || 8.0 * (1.0 - dq) > EPS {
			self.events.push(OrbitEvent::Change);
			self.last_position = position;
			self.last_quaternion = q;
			return true;
		}
		false
	}

	/// The render's `updateMatrixWorld`: `object.matrix` takes the camera's rotation now.
	pub fn rendered(&mut self, camera: &CamState) {
		self.matrix_quaternion = Quaternion::from_arr(camera.quaternion);
	}

	/// `pan(deltaX, deltaY)` for a perspective camera.
	fn pan(&mut self, camera: &CamState, dx: f64, dy: f64) {
		let offset = Vector3::from_arr(camera.position).sub(self.target);
		let mut target_distance = offset.length();
		target_distance *= math::tan(camera.fov.unwrap_or(50.0) / 2.0 * math::PI / 180.0);
		let m = Matrix4::compose(Vector3::from_arr(camera.position), self.matrix_quaternion, Vector3::new(1.0, 1.0, 1.0));
		// panLeft: column 0 times -distance
		let left = 2.0 * dx * target_distance / self.client_height;
		let v = Vector3::new(m.e[0], m.e[1], m.e[2]).multiply_scalar(-left);
		self.pan_offset = self.pan_offset.add(v);
		// panUp (screen space): column 1 times distance
		let up = 2.0 * dy * target_distance / self.client_height;
		let v = Vector3::new(m.e[4], m.e[5], m.e[6]).multiply_scalar(up);
		self.pan_offset = self.pan_offset.add(v);
	}

	/// One input, as the element and the document deliver it to the controls' listeners.
	pub fn input(&mut self, camera: &mut CamState, input: OrbitInput) {
		match input {
			OrbitInput::Down { pointer_id, button, client_x, client_y, modified } => {
				if !self.enabled {
					return;
				}
				self.pointers.push(pointer_id);
				// onMouseDown: LEFT rotates (pans when modified), MIDDLE dollies, RIGHT pans (rotates when modified)
				self.state = match (button, modified) {
					(1, _) => {
						self.dolly_start = (client_x, client_y);
						State::Dolly
					}
					(0, false) | (2, true) => {
						self.rotate_start = (client_x, client_y);
						State::Rotate
					}
					(0, true) | (2, false) => {
						self.pan_start = (client_x, client_y);
						State::Pan
					}
					_ => State::None,
				};
				if self.state != State::None {
					self.events.push(OrbitEvent::Start);
				}
			}
			OrbitInput::Move { client_x, client_y } => {
				// the document's pointermove listener is on while a pointer is down
				if !self.enabled || self.pointers.is_empty() {
					return;
				}
				match self.state {
					State::Rotate => {
						let (dx, dy) = ((client_x - self.rotate_start.0) * self.rotate_speed, (client_y - self.rotate_start.1) * self.rotate_speed);
						self.rotate_left(2.0 * math::PI * dx / self.client_height);
						self.rotate_up(2.0 * math::PI * dy / self.client_height);
						self.rotate_start = (client_x, client_y);
						self.update(camera);
					}
					State::Dolly => {
						let dy = client_y - self.dolly_start.1;
						if dy > 0.0 {
							self.scale /= self.zoom_scale();
						} else if dy < 0.0 {
							self.scale *= self.zoom_scale();
						}
						self.dolly_start = (client_x, client_y);
						self.update(camera);
					}
					State::Pan => {
						let (dx, dy) = ((client_x - self.pan_start.0) * self.pan_speed, (client_y - self.pan_start.1) * self.pan_speed);
						self.pan(camera, dx, dy);
						self.pan_start = (client_x, client_y);
						self.update(camera);
					}
					State::None => {}
				}
			}
			OrbitInput::Up { pointer_id } | OrbitInput::Cancel { pointer_id } => {
				// pointerup is the document's (on while a pointer is down), pointercancel the element's
				if matches!(input, OrbitInput::Up { .. }) && self.pointers.is_empty() {
					return;
				}
				if let Some(i) = self.pointers.iter().position(|p| *p == pointer_id) {
					self.pointers.remove(i);
				}
				self.events.push(OrbitEvent::End);
				self.state = State::None;
			}
			OrbitInput::Wheel { delta_y } => {
				if !self.enabled || (self.state != State::None && self.state != State::Rotate) {
					return;
				}
				self.events.push(OrbitEvent::Start);
				if delta_y < 0.0 {
					self.scale *= self.zoom_scale();
				} else if delta_y > 0.0 {
					self.scale /= self.zoom_scale();
				}
				self.update(camera);
				self.events.push(OrbitEvent::End);
			}
		}
	}
}
