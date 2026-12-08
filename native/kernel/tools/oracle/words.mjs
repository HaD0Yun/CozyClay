// Generated (scene, spec) pairs for the motion oracle: the words of the spec format (engine-simple/engine.js, its header)
// that recorded specs use seldom or never (lag; fingers and with on a hand's target or a hold; a walk's burst and ease;
// a release's roll; the scene's assist: false), and the other words once each in a small scene, so that every word
// reaches the oracle. Plain fixtures: each item is written from the header's words alone, for no motion in particular.
// Items with `def` skip the motion tool (their def is given as the engine takes it): they hold words the tool refuses
// before the engine sees them, so the engine's own refusal text is in the corpus too.
const box = (id, at, size = [0.5, 0.5, 0.5], more = {}) => ({ id, size, at, ...more });
const solo = (props = [], frames = 96, more = {}) => ({ frames, characters: [{ id: "a", at: [0, 0], heading: 0 }], props, ...more });
const duo = (props = [], frames = 96) => ({ frames, characters: [{ id: "a", at: [0, 0], heading: 0 }, { id: "b", at: [0, 1.2], heading: 180, scale: 0.9 }], props });
const table = box("table", [0, 0.375, 0.6], [1, 0.75, 0.6]), chair = box("chair", [0, 0.225, -0.6], [0.45, 0.45, 0.45]), cup = box("cup", [0.1, 0.8, 0.5], [0.08, 0.1, 0.08]);
const ball = box("ball", [0.4, 0.11, 0.8], [0.22, 0.22, 0.22], { shape: "sphere" }), mat = box("mat", [1.5, 0.05, 0], [0.9, 0.1, 2.0]);
const rope = { id: "rope", line: { length: 1.5, thick: 0.02 }, at: [0.5, 0.9, 0.6] };

export const WORDS = [
	// legs: feet, lead, lag on each posture word and idle
	{ id: "gen/legs-lag-sit", scene: solo([chair], 120), spec: { a: [[0, "idle"], [10, "sit", { on: "chair", lead: "L", lag: 4, over: 30 }], [60, "stand", { feet: { L: [0.1, 0.1] }, lead: "R", lag: 0 }], [100, "idle", { feet: { R: [-0.1, -0.1] }, lag: 2 }]] } },
	{ id: "gen/legs-lag-kneel", scene: solo([], 120), spec: { a: [[0, "idle"], [10, "kneel", { lead: "R", lag: 6, feet: { L: [0, 0.3] } }], [70, "stand", { lead: "L", lag: 3 }]] } },
	// hands on surfaces: with, fingers, a hold's with {L, R}
	{ id: "gen/touch-with-fingers", scene: solo([table], 96), spec: { a: [[0, "idle"], [10, "pose", { L: { on: "table", at: [0.2, 0.375, 0], with: "back", fingers: [0, 0, 1] }, R: { on: "table", at: [-0.2, 0.375, 0], with: "edge" }, over: 20 }], [50, "pose", { L: { on: "table", at: [0.2, 0.375, -0.1], with: "wrist" }, R: { prop: "table", with: "palm", fingers: [1, 0, 0] }, over: 20 }]] } },
	{ id: "gen/hold-with", scene: solo([table, box("crate", [0, 0.95, 0.45], [0.4, 0.3, 0.3])], 96), spec: { a: [[0, "idle"], [10, "hold", { prop: "crate", hand: "both", at: { L: [0.2, 0, 0], R: [-0.2, 0, 0] }, with: { L: "palm", R: "edge" }, over: 20 }], [50, "pose", { hands: [0, 0.1, 0.4], over: 20 }], [80, "release", { prop: "crate" }]] } },
	// walks: burst, ease, steps, stepFrames, first, end, facing; run and push
	{ id: "gen/walk-burst-ease", scene: solo([], 168), spec: { a: [[0, "walk", { to: [0, 3], burst: true, first: "R" }], [70, "walk", { to: [1, 4], steps: 4, stepFrames: 14, ease: "in", end: { L: [0.1, 0], R: [-0.1, 0] } }], [130, "walk", { to: [0, 4], facing: 90, heading: 0 }]] } },
	{ id: "gen/run-push", scene: solo([box("cart", [0, 0.4, 2], [0.6, 0.8, 0.8], { moves: true })], 168), spec: { a: [[0, "run", { to: [0, 1.2], steps: 3 }], [40, "push", { to: [0, 1.4] }], [60, "pose", { hands: { prop: "cart", face: true }, over: 10 }], [70, "carry", { prop: "cart", slide: true }], [72, "push", { to: [0, 3], facing: 0 }], [150, "release", { prop: "cart" }]] } },
	{ id: "gen/turn-on-spot", scene: solo([], 96), spec: { a: [[0, "idle"], [10, "turn", { heading: 135, over: 30 }], [60, "turn", { heading: -90 }]] } },
	// a release that rolls; place; carry at
	{ id: "gen/release-roll", scene: solo([ball], 120), spec: { a: [[0, "idle"], [5, "pose", { R: { prop: "ball" }, bow: 40, over: 20 }], [30, "hold", { prop: "ball", hand: "R" }], [40, "pose", { R: [-0.25, 0.1, 0.5], bow: 0, over: 12, fast: true }], [52, "release", { prop: "ball", hand: "R", roll: true }]] } },
	{ id: "gen/carry-place", scene: solo([table, box("box", [0.6, 0.15, 0.2], [0.3, 0.3, 0.3])], 144), spec: { a: [[0, "idle"], [10, "carry", { prop: "box", at: [0, 0.1, 0.45], over: 30 }], [50, "walk", { to: [0, 0.2] }], [90, "place", { prop: "box", at: [0, 0.9, 0.6], over: 30 }]] } },
	// the scene's assist switched off
	{ id: "gen/assist-off", scene: solo([], 72, { assist: false }), spec: { a: [[0, "idle"], [10, "pose", { R: [0, -0.7, 0.4], over: 20 }]] } },
	// body launch, lie, sit on a part
	{ id: "gen/launch-body", scene: solo([], 120), spec: { a: [[0, "walk", { to: [0, 1] }], [30, "launch", { to: [0, 2.2], heading: 0 }], [60, "idle"], [80, "launch", { vel: [0, 3, 1] }], [110, "idle"]] } },
	{ id: "gen/lie-head", scene: solo([mat], 144), spec: { a: [[0, "walk", { to: [1.1, 0] }], [50, "lie", { on: "mat", head: 90, over: 40 }], [110, "stand", { over: 30 }]] } },
	{ id: "gen/sit-part", scene: solo([{ id: "bench", size: [1.2, 0.8, 0.4], at: [0, 0.4, -0.6], parts: [{ name: "seat", size: [1.2, 0.08, 0.4], at: [0, -0.04, 0] }, { name: "back", size: [1.2, 0.4, 0.06], at: [0, 0.2, -0.17] }] }], 96), spec: { a: [[0, "idle"], [10, "sit", { on: "bench", part: "seat", over: 30 }], [60, "pose", { L: { on: "bench", part: "back", at: [0.3, 0, 0] }, over: 20 }]] } },
	// upper layer: tilt, hipTurn, twist, lean, bow, hip, nod, shake, look forms, elbows, aim forms
	{ id: "gen/tilt-turns", scene: solo([], 120), spec: { a: [[0, "idle"], [10, "pose", { tilt: { x: 20, z: 10, about: "feet" }, hipTurn: 20, twist: -15, lean: 10, over: 30 }], [60, "pose", { tilt: { x: 0, z: 0 }, hipTurn: 0, twist: 0, lean: 0, bow: 30, hip: [0, -0.1, 0.05], over: 30, ease: "out" }]] } },
	{ id: "gen/look-nod-shake", scene: duo([cup, table], 120), spec: { a: [[0, "idle"], [10, "pose", { look: "b", nod: 2, over: 30 }], [50, "pose", { look: "cup", shake: 2, over: 30 }], [90, "pose", { look: [2, 1.5, 2], over: 20 }], [110, "pose", { look: "fwd" }]], b: [[0, "idle"], [20, "pose", { look: "a", over: 10 }]] } },
	{ id: "gen/elbows", scene: solo([], 96), spec: { a: [[0, "idle"], [10, "pose", { elbowL: [0.4, 0.3, 0], elbowR: { joint: "Head", at: [0, 0.2, 0] }, over: 20 }], [50, "pose", { L: [0.2, 0.4, 0.3], elbowL: "rest", elbowR: null, over: 20, fast: true }]] } },
	{ id: "gen/aim-forms", scene: solo([box("stick", [0.3, 0.9, 0.3], [0.04, 0.04, 0.8])], 144), spec: { a: [[0, "idle"], [5, "pose", { R: { prop: "stick" }, over: 15 }], [20, "hold", { prop: "stick", hand: "R" }], [30, "pose", { aim: [0, 1, 1], over: 20 }], [60, "pose", { aim: { x: [1, 0, 0], z: [0, 1, 0] }, over: 20 }], [90, "pose", { aim: { y: [0, 0, 1], world: true }, over: 20 }], [120, "pose", { aim: "off", over: 10 }]] } },
	// hand target forms: meet, chest, face, world, joint of another, on a body part
	{ id: "gen/targets-bodies", scene: duo([table], 144), spec: { a: [[0, "idle"], [10, "pose", { R: { meet: "b" }, over: 20 }], [40, "pose", { R: { chest: "b" }, L: { joint: "RightArm", of: "b", at: [0, 0.05, 0] }, over: 20 }], [80, "pose", { L: { on: "b", part: "Head" }, R: { world: [0.3, 1.2, 0.6] }, over: 20 }], [120, "pose", { hands: "rest", over: 20 }]], b: [[0, "idle"], [10, "pose", { L: { meet: "a" }, over: 20 }]] } },
	// feet keys
	{ id: "gen/foot-keys", scene: solo([box("step", [0, 0.15, 0.5], [0.5, 0.3, 0.4])], 120), spec: { a: [[0, "idle"], [10, "pose", { footR: { at: [-0.1, 0.4, 0.3], pitch: 20 }, over: 15 }], [40, "pose", { footR: { on: "step", at: [0, 0.15, 0] }, over: 15 }], [70, "pose", { footL: { world: [0.1, 0.2, 0.2], pitch: -10 }, footR: "plant", over: 15 }], [100, "pose", { footL: "plant", over: 10 }]] } },
	// prop keys: tip, move, launch, ride on a prop and on a joint, hide and show
	{ id: "gen/prop-keys", scene: solo([box("door", [1, 1, 1], [0.8, 2, 0.05], { moves: true }), box("crate", [-1, 0.2, 1], [0.4, 0.4, 0.4], { moves: true }), box("lid", [-1, 0.45, 1], [0.4, 0.05, 0.4], { moves: true }), ball], 144), spec: { a: [[0, "idle"]], door: [[10, "tip", { pivot: [1.4, 0, 1], axis: [0, 1, 0], deg: 80, over: 30, ease: "inout" }]], crate: [[20, "move", { to: [-1, 0.2, 2], axis: [0, 1, 0], deg: 45, over: 40 }], [100, "hide"], [120, "show"]], lid: [[0, "ride", { on: "crate" }], [80, "ride", { joint: "RightHand", of: "a", at: [0, -0.1, 0.1], axis: [1, 0, 0], deg: 90, over: 10 }]], ball: [[30, "launch", { vel: [0, 2, 3], bounce: 0.6, friction: 2 }]] } },
	// lines: tie, over, untie, a hand's hold of a line, a target on a line, hide and show
	{ id: "gen/line-words", scene: solo([box("post", [1, 0.6, 1], [0.1, 1.2, 0.1]), rope], 144), spec: { a: [[0, "idle"], [10, "hold", { prop: "rope", hand: "R", at: 0.2, over: 10 }], [40, "pose", { R: [-0.2, 0.2, 0.4], L: { on: "rope", at: 1.0 }, over: 20 }], [90, "release", { prop: "rope" }]], rope: [[0, "tie", { at: 1.5, to: { on: "post", at: [0, 0.5, 0] } }], [60, "over", { to: { on: "post", at: [0, 0.6, 0] } }], [100, "untie", { at: 1.5 }], [120, "hide"], [130, "show"]] } },
	// repeat
	{ id: "gen/repeat", scene: solo([], 120), spec: { a: [[0, "idle"], [10, "pose", { R: [-0.2, 0.3, 0.3], over: 10 }], [20, "pose", { R: "rest", over: 10 }], [30, "repeat", { len: 20, times: 4 }]] } },
];

// the engine's own refusals: a def as the engine takes it (no motion tool)
const def = (props = [], frames = 48) => ({ frames, characters: [{ id: "a", at: [0, 0], heading: 0 }], props });
export const REFUSALS = [
	{ id: "gen/refuse-joint", def: def(), spec: { a: [[0, "idle"], [5, "pose", { R: { joint: "Tail" }, over: 10 }]] } },
	{ id: "gen/refuse-hold-prop", def: def(), spec: { a: [[0, "idle"], [5, "hold", { prop: "nothing", hand: "R" }]] } },
	{ id: "gen/refuse-lag", def: def(), spec: { a: [[0, "idle"], [5, "sit", { lag: -1 }]] } },
	{ id: "gen/refuse-fingers", def: def([box("table", [0, 0.375, 0.6], [1, 0.75, 0.6])]), spec: { a: [[0, "idle"], [5, "pose", { R: { on: "table", fingers: [0, 0] }, over: 10 }]] } },
	{ id: "gen/refuse-ride", def: def([box("cup", [0, 0.5, 0.5], [0.1, 0.1, 0.1], { moves: true })]), spec: { a: [[0, "idle"]], cup: [[5, "ride", { joint: "Wing", of: "a" }]] } },
];
