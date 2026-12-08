//! Where the JS throws an engine refusal (offender.rs where_of): the JS answer names the file and line of the throw.
use cc_told::pi::offender::where_of;

#[test]
fn refusals_name_their_throw_site() {
	let cases = [
		("engine-simple: unknown verb \"ride\"", "src/lowvis/engine-simple/spec-layers.js:211"),
		("engine-simple: a lie at frame 195: wants {on: propId} or {at: [x, z]}", "src/lowvis/engine-simple/spec-layers.js:169"),
		("engine-simple: aim wants [x,y,z], \"off\" or {x?, y?, z?: [x,y,z], world?: true} with at least one axis, got null", "src/lowvis/engine-simple/own-body.js:31"),
		("engine-simple: a pose at frame 4: part \"grip\" of b: b has no parts (the Studio has drawn none for it, or its shape is its box); give at from its centre instead", "src/lowvis/engine-simple/parts.js:42"),
		("engine-simple: hat ride at frame 0: {joint, of} wants a character id, got undefined; characters: a", "src/lowvis/engine-simple/ride.js:52"),
		("engine-simple: a hold at frame 216: at wants [x, y, z] for one hand or {L: [x, y, z], R: [x, y, z]} for the hands named, got null", "src/lowvis/engine-simple/spec-layers.js:228"),
		("engine-simple: rail tie at frame 0: at wants metres along the line from 0 to its length 1.38, got 1.75", "src/lowvis/engine-simple/line.js:47"),
		("engine-simple: a sit at frame 400: no prop \"seat\" in the scene", "src/lowvis/engine-simple/spec-layers.js:45"),
	];
	for (m, w) in cases {
		assert_eq!(where_of(m).as_deref(), Some(w), "{m}");
	}
}
