//! Slot `environment` of the pass graph. Owner: lane bind-surface (PORT-BIND.md).
//!
//! To bind: the stage's environment (`Look::environment`, `Extras::environment_source`, `pmrem::environment_spec`)
//! made into the cube-UV atlas by `pmrem::from_equirect` and uploaded as `env_light::WGSL` reads it, into `f.res.env`
//! (with `LightInfo.environment`). Until then the lit programs read a white 1 x 1 map with "has environment" as
//! `device::light_records` writes it.
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::GpuError;

pub fn run(_r: &mut GpuRenderer, _f: &mut Frame) -> Result<(), GpuError> {
	Ok(())
}
