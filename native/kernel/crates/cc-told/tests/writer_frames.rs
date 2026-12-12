//! The two-person carry exercises edits to a held key, a second body and
//! a moving prop. Pin the saved poses and the two CPU preview paths separately.
use cc_motion::js::parse;
use cc_told::pi::offender::{compile_r, Compiled};
use cc_told::pi::render::{draw_sheet_r, sha256_hex, Options};

#[test]
fn carry_keeps_the_saved_motion_and_preview_pixels() {
	let given = parse(include_str!("../../../fixtures-human/h04-two.motion.json")).unwrap();
	let parsed = match compile_r(given.get("spec"), given.get("world"), "carry") {
		Compiled::Ok { parsed, .. } => parsed,
		Compiled::Err { error, .. } => panic!("{error}"),
	};
	let actors = cc_motion::m::spec_layers::jsv::stringify(parsed.get("characters"));
	assert_eq!(sha256_hex(actors.as_bytes()), "c91a6ea0b6c4cf611cad778512a9bc13cb404072bd74d3e9b0b8eb10d0ce7a1b");
	for (outline, expected) in [
		(false, "1d3ab01d23f7ab8b1b2dc2e9e93a65cc6f65346848935db782f9b328b7b00fbe"),
		(true, "3d0f017413f211e39a6bece67898857ac2d0ad68c84e5a95521e808572532cde"),
	] {
		let options = Options { frames: Some(vec![0.0, 88.0, 140.0, 191.0]), outline, ..Default::default() };
		let sheet = draw_sheet_r(&parsed, &options);
		assert_eq!(sha256_hex(&sheet.rgba), expected, "outline = {outline}");
	}
}
