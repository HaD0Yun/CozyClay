//! commands/motion-timing.js registerTiming bound to the motion domain: each timing declaration goes on the motion
//! registry with `run_timing` (pose-take) as its run, over the domain's layer of the character (pose-domain).
use crate::m::commands_motion::{character_of, Registry};
use crate::m::commands_motion_timing::{register_timing_with, run_timing, timing_declarations, TimingPorts};
use crate::m::domains_motion::{Motion, PResult, ProtocolError};
use crate::m::motion3_take_edit::js;
use crate::trace::{Res, Thrown, TVal};
use cc_doc::json::Value;
use std::sync::Arc;

/// The ports registerTiming hands each action: the motion owner's layer and its full take.
struct Ports<'a> {
	m: &'a mut Motion,
	refused: Option<ProtocolError>,
}

fn thrown(e: ProtocolError) -> Thrown {
	Thrown { name: "StudioProtocolError".into(), message: e.message, code: Some(e.code) }
}

impl TimingPorts for Ports<'_> {
	fn character_of(&mut self, character_id: &TVal) -> Res<()> {
		character_of(self.m, character_id).map(|_| ()).map_err(thrown)
	}
	fn layer(&mut self, character_id: &TVal) -> TVal {
		self.m.domain.layer(character_id.str())
	}
	fn full_motion(&mut self, character_id: &TVal) -> TVal {
		self.m.domain.full_motion_for(character_id.str()).map(|t| (*t).clone()).unwrap_or(TVal::Null)
	}
	fn write_layer(&mut self, character_id: &TVal, take: TVal, ik_keys: TVal) {
		if let Err(e) = self.m.domain.write_layer(character_id.str(), vec![("take", take), ("ikKeys", ik_keys)]) {
			self.refused.get_or_insert(e);
		}
	}
	fn sync_timeline(&mut self, old_end: f64, new_end: f64) {
		// cast.syncTimeline(shots => shotsFollowingTake(shots, oldEnd, newEnd)): the shot document follows the take
		super::session::sync_timeline_following(self.m, old_end, new_end);
	}
}

fn protocol(t: Thrown) -> ProtocolError {
	ProtocolError::new(t.code.as_deref().unwrap_or(&t.name), t.message)
}

/// registerTiming(registry, ports, available): available is the motion commands' `mounted` (always).
pub fn register(registry: &mut Registry) {
	register_timing_with(&mut |declaration: TVal| {
		let id = declaration.get("id").str().to_string();
		registry.register(
			js::to_value(&declaration),
			Arc::new(|_| Ok(())),
			Arc::new(move |m: &mut Motion, args: &TVal| -> PResult<TVal> {
				let mut ports = Ports { m, refused: None };
				let out = run_timing(&mut ports, &id, args).map_err(protocol)?;
				match ports.refused {
					Some(e) => Err(e),
					None => Ok(out),
				}
			}),
		);
	});
}

/// timingDeclarations as JSON.
pub fn declarations() -> Vec<Value> {
	timing_declarations().iter().map(js::to_value).collect()
}
