//! `src/sculpt-shape-examples.js` (32 lines). Lane shapes-recipe.
//! One minimal valid part per sculpt shape (and for `repeat`), appended to a refusal of that shape's fields.

/// `EXAMPLES` as `JSON.stringify` writes each.
const EXAMPLES: [(&str, &str); 12] = [
	("blob", r#"{"id":"head","shape":"blob","size":[0.3,0.28,0.3],"position":[0,0.14,0],"roundness":0.2,"taper":0.1}"#),
	("box", r#"{"id":"board","shape":"box","size":[0.6,0.03,0.2],"position":[0,0.015,0],"roundness":0.3}"#),
	("cylinder", r#"{"id":"post","shape":"cylinder","size":[0.08,1,0.08],"position":[0,0.5,0],"taper":0.2}"#),
	("torus", r#"{"id":"ring","shape":"torus","size":[0.4,0.4,0.05],"position":[0,0.2,0]}"#),
	("frame", r#"{"id":"frame","shape":"frame","size":[0.5,0.7,0.04],"position":[0,0.35,0],"border":0.05}"#),
	("lathe", r#"{"id":"pot","shape":"lathe","size":[0.3,0.35,0.3],"position":[0,0.175,0],"profile":[[0,0],[0.7,0.02],[1,0.6],[0.8,1]]}"#),
	("tube", r#"{"id":"stem","shape":"tube","size":[0.2,0.6,0.05],"position":[0,0.3,0],"path":[[0,-0.5,0],[0.3,0,0],[-0.2,0.5,0]],"thickness":0.03,"taper":0.4}"#),
	("extrude", r#"{"id":"sign","shape":"extrude","size":[0.5,0.3,0.03],"position":[0,0.15,0],"outline":[[-0.5,-0.5],[0.5,-0.5],[0.5,0.2],[0,0.5],[-0.5,0.2]]}"#),
	("loft", r#"{"id":"trunk","shape":"loft","size":[0.4,1.2,0.4],"position":[0,0.6,0],"sections":[{"y":0,"w":1,"d":1},{"y":0.3,"w":0.6,"d":0.6},{"y":1,"w":0.4,"d":0.45,"x":0.1}]}"#),
	("convex", r#"{"id":"rock","shape":"convex","size":[0.5,0.3,0.4],"position":[0,0.15,0],"seed":3}"#),
	("scatter", r#"{"id":"grass","shape":"scatter","size":[1,0.15,1],"position":[0,0.075,0],"item":"blade","count":600}"#),
	("repeat", r#"{"id":"picket","shape":"box","size":[0.08,0.9,0.02],"position":[-0.9,0.45,0],"repeat":{"count":12,"step":[0.16,0,0]}}"#),
];

/// `SCULPT_EXAMPLE_NAMES`.
pub fn sculpt_example_names() -> Vec<&'static str> {
	EXAMPLES.iter().map(|(n, _)| *n).collect()
}

/// `sculptExamplePart(name)` as JSON text.
pub fn sculpt_example_part(name: &str) -> Option<&'static str> {
	EXAMPLES.iter().find(|(n, _)| *n == name).map(|(_, e)| *e)
}

/// `sculptRefusalExample(name)`: the text a refusal of that shape (or field) ends with, "" for none.
pub fn sculpt_refusal_example(name: Option<&str>) -> String {
	let Some(example) = name.and_then(sculpt_example_part) else { return String::new() };
	let ring = if name == Some("repeat") { " A ring: repeat { count: 8, turn: [0, 45, 0], pivot: [0, 0, 0] }; a spiral stair: step [0, 0.18, 0] with turn [0, 30, 0]." } else { "" };
	format!(" A valid {} part: {example}.{ring}", name.unwrap())
}
