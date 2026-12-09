//! The camera of Sculpt mode's turntable (sculpt-stage.jsx `SculptTurntable`, deleted from the page by the flip; the
//! JS at 22cbeb65^ is the specification), lane page-modes: its own perspective camera (fov 35, near 0.05, far 100),
//! the orbit controls on it (min distance 0.3, max 40, damping off), the slow spin while a run works until the
//! operator's first grab (`busy && !grabbed`, 1.4), the refit on a new target, a view button or a size step
//! (`sculptFraming` is sculpt-mode.js's and comes in as `position` and `target`), and each drawn frame: the orbit's
//! `useFrame` update (priority -1), `fitVisiblePane` (priority 0, sculpt_stage.rs), the render.
//!
//! What the turntable draws (the target alone on its layer, the floor disc and ring, its lights, the clay lump, the
//! part flash and outline) and the part pick and gizmo are not here: see the lane's notes.
use super::orbit_controls::{OrbitControls, OrbitEvent, OrbitInput};
use super::sculpt_stage::{fit_visible_pane, SCULPT_FOV};
use super::three_math::perspective_projection;
use crate::types::CamState;

/// sculpt-stage.jsx's `<OrbitControls ... minDistance={0.3} maxDistance={40} autoRotateSpeed={1.4} />`.
pub const MIN_DISTANCE: f64 = 0.3;
pub const MAX_DISTANCE: f64 = 40.0;
pub const AUTO_ROTATE_SPEED: f64 = 1.4;

#[derive(Debug, Clone, PartialEq)]
pub struct SculptTurntable {
	pub camera: CamState,
	pub orbit: OrbitControls,
	/// The run is working (`busy`).
	pub busy: bool,
	/// The operator grabbed the turntable during this run (`grabbed`).
	pub grabbed: bool,
}

/// drei's `<PerspectiveCamera makeDefault fov={35} near={0.05} far={100} />` at the origin.
fn sculpt_camera(aspect: f64) -> CamState {
	let mut cam = CamState {
		kind: "PerspectiveCamera".into(),
		position: [0.0, 0.0, 0.0],
		quaternion: [0.0, 0.0, 0.0, 1.0],
		up: [0.0, 1.0, 0.0],
		world: [0.0; 16],
		projection: [0.0; 16],
		fov: Some(SCULPT_FOV),
		aspect: Some(aspect),
		near: 0.05,
		far: 100.0,
		zoom: 1.0,
		ortho: None,
		view_offset: None,
	};
	cam.projection = perspective_projection(SCULPT_FOV, aspect, cam.near, cam.far, cam.zoom, None).e;
	super::controls::update_world(&mut cam);
	cam
}

impl SculptTurntable {
	/// The turntable mounted: the camera, the controls made on it (their constructor's update) and given the
	/// component's props. `client_height` is the canvas's, `aspect` the main pane's.
	pub fn new(client_height: f64, aspect: f64, busy: bool) -> SculptTurntable {
		let mut camera = sculpt_camera(aspect);
		let mut orbit = OrbitControls::new(&mut camera, client_height);
		orbit.min_distance = MIN_DISTANCE;
		orbit.max_distance = MAX_DISTANCE;
		orbit.auto_rotate_speed = AUTO_ROTATE_SPEED;
		orbit.events.clear();
		let mut t = SculptTurntable { camera, orbit, busy: false, grabbed: false };
		t.set_busy(busy);
		t
	}

	/// `busy` changed: a run that starts working clears the grab (`useEffect(() => { if (busy) setGrabbed(false) })`).
	pub fn set_busy(&mut self, busy: bool) {
		if busy != self.busy {
			self.busy = busy;
			if busy {
				self.grabbed = false;
			}
		}
		self.orbit.auto_rotate = self.spinning();
	}

	/// `spinning = busy && !grabbed`.
	pub fn spinning(&self) -> bool {
		self.busy && !self.grabbed
	}

	/// The refit effect: `camera.position.set(...framing.position)`, `controls.target.set(...framing.target)`,
	/// `controls.update()`.
	pub fn place(&mut self, position: [f64; 3], target: [f64; 3]) {
		self.camera.position = position;
		self.orbit.target = super::three_math::Vector3::from_arr(target);
		self.orbit.update(&mut self.camera);
	}

	/// One pointer or wheel input; the controls' `start` is the operator's grab (`onStart={() => setGrabbed(true)}`).
	pub fn input(&mut self, input: OrbitInput) {
		let from = self.orbit.events.len();
		self.orbit.input(&mut self.camera, input);
		if self.orbit.events[from..].contains(&OrbitEvent::Start) {
			self.grabbed = true;
			self.orbit.auto_rotate = self.spinning();
		}
	}

	/// One drawn frame: the controls' update, the lens fitted to the pane above the dock, the render's world matrix.
	/// `pane`: the main pane `[left, top, width, height]`, `dock`: the bottom window `[left, top, width, height]`.
	pub fn frame(&mut self, pane: [f64; 4], dock: Option<[f64; 4]>) {
		if self.orbit.enabled {
			self.orbit.update(&mut self.camera);
		}
		// DualRender keeps the editor slot's aspect at the pane's (the view offset, when set, sets its own)
		if pane[2] >= 2.0 && pane[3] >= 2.0 {
			self.camera.aspect = Some(pane[2] / pane[3]);
		}
		fit_visible_pane(&mut self.camera, pane, dock);
		if self.camera.view_offset.is_none() {
			if let (Some(fov), Some(aspect)) = (self.camera.fov, self.camera.aspect) {
				self.camera.projection = perspective_projection(fov, aspect, self.camera.near, self.camera.far, self.camera.zoom, None).e;
			}
		}
		super::controls::update_world(&mut self.camera);
		self.orbit.rendered(&self.camera);
	}
}
