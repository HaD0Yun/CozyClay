//! Which engine module a refusal comes from (offender.rs where_of): the module of the matching template (refusals.txt),
//! which the offender search ranks by.
use cc_told::pi::offender::where_of;

#[test]
fn refusals_name_their_throw_site() {
	let cases = [
		("engine-simple: unknown verb \"ride\"", "spec-layers"),
		("engine-simple: a lie at frame 195: wants {on: propId} or {at: [x, z]}", "spec-layers"),
		("engine-simple: aim wants [x,y,z], \"off\" or {x?, y?, z?: [x,y,z], world?: true} with at least one axis, got null", "own-body"),
		("engine-simple: a pose at frame 4: part \"grip\" of b: b has no parts (the Studio has drawn none for it, or its shape is its box); give at from its centre instead", "parts"),
		("engine-simple: hat ride at frame 0: {joint, of} wants a character id, got undefined; characters: a", "ride"),
		("engine-simple: a hold at frame 216: at wants [x, y, z] for one hand or {L: [x, y, z], R: [x, y, z]} for the hands named, got null", "spec-layers"),
		("engine-simple: rail tie at frame 0: at wants metres along the line from 0 to its length 1.38, got 1.75", "line"),
		("engine-simple: a sit at frame 400: no prop \"seat\" in the scene", "spec-layers"),
	];
	for (m, w) in cases {
		assert_eq!(where_of(m).as_deref(), Some(w), "{m}");
	}
}
