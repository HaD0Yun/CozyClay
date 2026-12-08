//! Port of `src/world-scale.js` (71 lines at 251d40bb), lane screen-scene: how large a scene may be. The JS picks the
//! scale once at load from `?world=` or localStorage (`cozyclay.worldScale`), else "room"; the kernel has neither,
//! so WORLD is the room scale (the oracle's page and every corpus project). `large` is kept for a caller that knows.

#[derive(Debug, Clone, Copy)]
pub struct WorldScale {
	pub position: f64,
	pub scale: f64,
	pub path_height: f64,
	pub rail_height: f64,
	pub camera_far: f64,
	pub horizon: (f64, f64),
}

pub const ROOM: WorldScale = WorldScale { position: 240.0, scale: 100.0, path_height: 60.0, rail_height: 240.0, camera_far: 100.0, horizon: (55.0, 95.0) };
pub const LARGE: WorldScale = WorldScale { position: 3000.0, scale: 3000.0, path_height: 3000.0, rail_height: 3000.0, camera_far: 6000.0, horizon: (3300.0, 5700.0) };

/// JS `WORLD_SCALE`.
pub const WORLD_SCALE: &str = "room";
/// JS `WORLD`.
pub const WORLD: WorldScale = ROOM;
