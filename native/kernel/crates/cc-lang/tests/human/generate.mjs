// Human-project scripts (CONTRACT-HUMAN.md 3) and the documents the base's own Studio functions build for the same
// content, for tests/human_documents.rs. Each case is made from a description of its content (a timeline, things
// of parts, rig people, motion asks, shots); the script is written from that description and the expected
// document is built from it with the Studio's functions, not from the kernel's reading of the script:
//   things   createSculptObject + updateSceneObject (src/scene-objects.js), as object.sculpt does; a thing whose
//            parts are not all plain boxes gets the recipe a host makes with normalizeSculptRecipeKeeping and
//            sculptStandingBox (src/sculpt-recipe-partial.js, src/sculpt-recipe.js): that answer is also what the
//            test hands the kernel as `recipes`
//   people   createCharacterEntry (src/scenes.js) with model x-bot-tpose and the look of a human project
//            (src/commands/cast.js:87-99, src/scene-form.js lookForForm)
//   shots    addShotAtFrame, resizeShot (src/cuts.js) and frameDraft (src/studio-agent-commands.js), a person's box
//            the standing box at its place (the same double the Rust test hands the kernel)
//   envelope createSceneStage, createScene, createShotAuthoringDocument, createProjectDocument, read back with
//            readProjectDocument
// Deliberate errors are cases whose expected answer is a refusal at a line with a sentence.
//   node native/kernel/crates/cc-lang/tests/human/generate.mjs      (from the repository root, node_modules installed)
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

Date.now = () => 0;
process.env.COZYCLAY_FIGURE = "cube";
const here = dirname(fileURLToPath(import.meta.url));
const root = "../../../../../../";
const { createSculptObject, updateSceneObject } = await import(`${root}src/scene-objects.js`);
const { createCharacterEntry, createSceneStage, createScene, SCENES_VERSION } = await import(`${root}src/scenes.js`);
const { createProjectDocument, readProjectDocument } = await import(`${root}src/project.js`);
const { createShotAuthoringDocument } = await import(`${root}src/shot-authoring.js`);
const { addShotAtFrame, resizeShot } = await import(`${root}src/cuts.js`);
const { frameDraft } = await import(`${root}src/studio-agent-commands.js`);
const { proxyFigureBounds } = await import(`${root}src/character-kind.js`);
const { createStableItemId } = await import(`${root}src/stable-items.js`);
const { fovToFocalMm, shotAspectRatio } = await import(`${root}src/shot.js`);
const { lookForForm } = await import(`${root}src/scene-form.js`);
const { normalizeSculptRecipeKeeping } = await import(`${root}src/sculpt-recipe-partial.js`);
const { sculptStandingBox } = await import(`${root}src/sculpt-recipe.js`);

// ---- seeded numbers ------------------------------------------------------------------------------------------------
let seed = 20261208;
const rand = () => { seed = (seed + 0x6d2b79f5) | 0; let t = seed; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = list => list[Math.floor(rand() * list.length)];
const between = (lo, hi, step = 0.01) => Math.round((lo + rand() * (hi - lo)) / step) * step;
const fix = v => Number(v.toFixed(6));
const num = v => String(fix(v));
const round2 = v => Math.round(v * 100) / 100, round3 = v => Math.round(v * 1000) / 1000;
const rad = deg => deg * Math.PI / 180;

// ---- the language's own geometry of parts (cc-lang value.rs, the same rule as box-script.mjs thingBounds) ---------
const yaw = (x, z, deg) => { const c = Math.cos(rad(deg)), s = Math.sin(rad(deg)); return [x * c + z * s, -x * s + z * c]; };
function eulerMatrix([rx, ry, rz]) {
	const a = Math.cos(rad(rx)), b = Math.sin(rad(rx)), c = Math.cos(rad(ry)), d = Math.sin(rad(ry)), e = Math.cos(rad(rz)), f = Math.sin(rad(rz));
	const ae = a * e, af = a * f, be = b * e, bf = b * f;
	return [[c * e, -c * f, d], [af + be * d, ae - bf * d, -b * c], [bf - ae * d, be + af * d, a * c]];
}
/** blocks: { w, h, d, x, y, z (underside middle), turn, rot } in a thing at `at` turned `turn`. */
function bounds(at, turn, blocks) {
	const b = { minx: Infinity, maxx: -Infinity, miny: Infinity, maxy: -Infinity, minz: Infinity, maxz: -Infinity };
	const see = (x, y, z) => { b.minx = Math.min(b.minx, x); b.maxx = Math.max(b.maxx, x); b.miny = Math.min(b.miny, y); b.maxy = Math.max(b.maxy, y); b.minz = Math.min(b.minz, z); b.maxz = Math.max(b.maxz, z); };
	for (const k of blocks) {
		if (k.rot && (k.rot[0] !== 0 || k.rot[2] !== 0)) {
			const m = eulerMatrix(k.rot);
			for (const cx of [-1, 1]) for (const cy of [-1, 1]) for (const cz of [-1, 1]) {
				const l = [cx * k.w / 2, cy * k.h / 2, cz * k.d / 2], p = [0, 1, 2].map(i => m[i][0] * l[0] + m[i][1] * l[1] + m[i][2] * l[2]);
				const [wx, wz] = yaw(k.x + p[0], k.z + p[2], turn);
				see(at[0] + wx, at[1] + k.y + k.h / 2 + p[1], at[2] + wz);
			}
			continue;
		}
		const kt = k.rot ? k.rot[1] : k.turn;
		for (const [cx, cz] of [[-1, -1], [-1, 1], [1, -1], [1, 1]]) {
			const [lx, lz] = yaw(cx * k.w / 2, cz * k.d / 2, kt), [wx, wz] = yaw(k.x + lx, k.z + lz, turn);
			see(at[0] + wx, at[1] + k.y, at[2] + wz);
			see(at[0] + wx, at[1] + k.y + k.h, at[2] + wz);
		}
	}
	return b;
}

// ---- content -------------------------------------------------------------------------------------------------------
const COLORS = ["#8a6f4d", "#2f6fd0", "red", "wood", "#abc", null];
const NAMED = { red: "#d23c32", wood: "#8a5a3c", blue: "#2f6fd0" };
const hex = c => (c === null ? null : NAMED[c] ?? (c.length === 4 ? `#${[...c.slice(1)].map(x => x + x).join("")}` : c));
const SHAPES = {
	box: () => ({}),
	cylinder: () => (rand() < 0.5 ? { taper: between(-1, 1, 0.05) } : {}),
	blob: () => (rand() < 0.5 ? { taper: between(-1, 1, 0.05) } : {}),
	torus: () => ({}),
	frame: size => ({ border: fix(Math.min(size[0], size[1]) * pick([0.1, 0.2, 0.3])) }),
	lathe: () => ({ profile: [[0.1, 0], [between(0.15, 0.4), 0.4], [0.05, 0.8]] }),
	tube: () => ({ path: [[0, -0.4, 0], [0.2, 0, 0], [0, 0.4, 0.1]], thickness: pick([0.05, 0.1]) }),
	extrude: () => ({ outline: [[0, 0], [0.5, 0], [0.5, 0.5], [0, between(0.3, 0.7)]] }),
	convex: () => (rand() < 0.5 ? { points: [[0, 0, 0], [0.5, 0, 0], [0, 0.5, 0], [0, 0, 0.5]] } : { seed: Math.floor(rand() * 9), facetCount: pick([8, 12, 20]) }),
	scatter: () => ({ item: pick(["pebble", "leaf", "twig"]), count: pick([3, 5, 8]), seed: Math.floor(rand() * 9) }),
};
function randomPart({ shapes = Object.keys(SHAPES), at = null } = {}) {
	const shape = pick(shapes);
	// sizes in steps of 0.04 m and places in steps of 0.02 m: a group's middle then never lies on a rounding tie
	// (0.005 for a place to 0.01, 0.0005 for a part's middle to 0.001), where the last bit of a sine decides the
	// rounding differently in a JS engine and in the kernel (CONTRACT.md 14)
	const size = [between(0.12, 1.48, 0.04), between(0.12, 1.2, 0.04), between(0.12, 1.48, 0.04)];
	if (shape === "torus") size[2] = fix(Math.max(0.04, Math.floor(Math.min(size[0], size[1]) * 0.3 / 0.04) * 0.04));
	const p = { shape, size, at: at ?? [between(-2, 2, 0.02), pick([0, 0, between(0, 1, 0.02)]), between(-2, 2, 0.02)], keys: SHAPES[shape](size) };
	const t = rand();
	p.turn = t < 0.4 ? null : t < 0.75 ? pick([15, 30, 45, 90, -60, 180]) : [pick([0, 10, 90]), pick([0, 30, -45]), pick([0, 20, 0])];
	p.color = pick(COLORS);
	if ((shape === "box" || shape === "blob") && rand() < 0.4) p.round = pick([0, 0.25, 0.5, 1]);
	return p;
}
const partText = p => {
	const args = [p.shape, `size=(${p.size.map(num).join(", ")})`, `at=(${p.at.map(num).join(", ")})`];
	if (p.turn !== null) args.push(`turn=${Array.isArray(p.turn) ? `(${p.turn.map(num).join(", ")})` : num(p.turn)}`);
	if (p.color !== null) args.push(`color=${p.color.startsWith("#") ? `"${p.color}"` : p.color}`);
	if (p.round !== undefined) args.push(`round=${num(p.round)}`);
	const value = v => (Array.isArray(v) ? `(${v.map(value).join(", ")})` : typeof v === "string" ? v : num(v));
	for (const [k, v] of Object.entries(p.keys)) args.push(`${k}=${value(v)}`);
	return `part(${args.join(", ")})`;
};
/** A part as a block of a thing at its own place: the Thing of `part(...)`. */
const partThing = p => ({ at: p.at, turn: typeof p.turn === "number" ? p.turn : 0, blocks: [{ ...p, w: p.size[0], h: p.size[1], d: p.size[2], x: 0, y: 0, z: 0, turn: 0, rot: Array.isArray(p.turn) ? p.turn : null }] });
/** group_of: every part in the world, the group's origin at the middle of their underside. */
function groupOf(parts) {
	const world = parts.map(partThing).flatMap(t => t.blocks.map(k => { const [wx, wz] = yaw(k.x, k.z, t.turn); return { ...k, x: t.at[0] + wx, y: t.at[1] + k.y, z: t.at[2] + wz, turn: t.turn + k.turn }; }));
	const b = bounds([0, 0, 0], 0, world), at = [(b.minx + b.maxx) / 2, b.miny, (b.minz + b.maxz) / 2];
	return { at, turn: 0, blocks: world.map(k => ({ ...k, x: k.x - at[0], y: k.y - at[1], z: k.z - at[2] })) };
}
const needsRecipe = t => t.blocks.some(k => k.shape !== "box" || Object.keys(k.keys).length > 0);
/** The recipe as the script wrote it (what prepare answers): records.rs written_recipe. */
function writtenRecipe(t) {
	return { version: 1, parts: t.blocks.map((k, i) => {
		const rotation = k.rot ? k.rot.map(d => (d !== 0 ? round3(d) : 0)) : [0, k.turn !== 0 ? round3(k.turn) : 0, 0];
		const part = { id: `b${i + 1}`, shape: k.shape, size: [k.w, k.h, k.d].map(round3), position: [k.x, k.y + k.h / 2, k.z].map(round3), rotation, color: hex(k.color) ?? "#c2c6c8" };
		if (k.shape === "box" || k.round !== undefined) part.roundness = k.round ?? 0.1;
		return { ...part, ...k.keys };
	}) };
}

function randomCase(kind, i) {
	const c = { name: `${kind}-${i}`, timeline: null, things: [], people: [], motions: [], shots: [] };
	const nThings = { parts: 1 + Math.floor(rand() * 3), people: Math.floor(rand() * 2), motions: Math.floor(rand() * 2), shots: Math.floor(rand() * 2), mixed: 1 + Math.floor(rand() * 3), timeline: Math.floor(rand() * 2) }[kind] ?? 1;
	for (let t = 0; t < nThings; t++) {
		const name = `t${t + 1}`, form = rand();
		if (form < 0.45) c.things.push({ name, form: "one", parts: [randomPart()] });
		else if (form < 0.75) c.things.push({ name, form: "list", parts: Array.from({ length: 2 + Math.floor(rand() * 3) }, () => randomPart()) });
		else c.things.push({ name, form: "group", parts: Array.from({ length: 2 + Math.floor(rand() * 2) }, () => randomPart()), groupAt: [between(-3, 3), between(-3, 3)], groupTurn: pick([0, 30, 90, -135]) });
	}
	const nPeople = kind === "parts" ? Math.floor(rand() * 2) : 1 + Math.floor(rand() * 3);
	for (let p = 0; p < nPeople; p++) {
		const person = { name: `p${p + 1}`, at: [between(-4, 4), between(-4, 4)], face: pick([0, 45, 90, 180, -90, 270, 725]) };
		if (rand() < 0.5) person.color = pick(["#8fa8c2", "blue", "#f0a"]);
		if (rand() < 0.5) person.scale = pick([0.2, 0.9, 1, 1.25, 3]);
		c.people.push(person);
	}
	if (kind === "timeline" || kind === "mixed" || rand() < 0.3) c.timeline = rand() < 0.5 ? { frames: pick([24, 120, 240, 361, 480, 720, 28800]) } : { seconds: pick([1, 5, 10, 12.5, 20, 30]) };
	const frames = c.timeline ? (c.timeline.frames ?? Math.round(c.timeline.seconds * 24)) : 360;
	if (c.people.length && (kind === "motions" || kind === "mixed" || rand() < 0.3)) {
		const n = 1 + Math.floor(rand() * 2);
		for (let m = 0; m < n; m++) {
			const who = rand() < 0.3 ? null : c.people.filter(() => rand() < 0.6).map(p => p.name);
			c.motions.push({ name: `m${m + 1}`, words: pick(["walks to the table and sits", "\uadf8\uac00 \ucc9c\ucc9c\ud788 \uac77\ub2e4\uac00 \uba48\ucd98\ub2e4" /* a request in another writing system */, "waves, then turns around", "two people meet and shake hands"]), who: who && who.length ? who : null, frames: rand() < 0.5 ? null : pick([1, 48, 200, frames]) });
		}
	}
	if (c.people.length && (kind === "shots" || kind === "mixed" || rand() < 0.3)) {
		let start = 0;
		const n = 1 + Math.floor(rand() * 2);
		for (let s = 0; s < n && start < frames - 2; s++) {
			const end = Math.min(frames, start + Math.max(2, Math.floor(rand() * frames / 2)));
			const shot = { name: `s${s + 1}`, start, end, subjects: rand() < 0.5 ? null : [pick(c.people).name] };
			if (rand() < 0.5) shot.exact = { eye: [between(-4, 4), between(0.5, 2.5), between(3, 6)], look: [0, 1, 0], lens: pick([24, 35, 50]) };
			else shot.intent = { size: pick(["wide shot", "medium shot", "close-up"]), ...(rand() < 0.5 ? { view: pick(["front", "profile", "back"]) } : {}) };
			c.shots.push(shot);
			start = end;
		}
	}
	return c;
}

// ---- the script of a content description --------------------------------------------------------------------------
function scriptOf(c) {
	const lines = [], at = {};
	const line = (text, name) => { lines.push(text); if (name) at[name] = lines.length; };
	if (c.timeline && c.timelineFirst !== false) line(c.timeline.frames !== undefined ? `timeline(${c.timeline.frames})` : `timeline(seconds=${num(c.timeline.seconds)})`, "@timeline");
	for (const t of c.things) {
		if (t.form === "one") {
			const p = t.parts[0];
			if (p.shape === "box" && !Object.keys(p.keys).length && p.round === undefined && !Array.isArray(p.turn) && rand() < 0.5) {
				line(`${t.name} = box(${p.size.map(num).join(", ")}, at=(${p.at.map(num).join(", ")})${p.turn !== null ? `, turn=${num(p.turn)}` : ""}${p.color !== null ? `, color=${p.color.startsWith("#") ? `"${p.color}"` : p.color}` : ""})`, t.name);
			} else line(`${t.name} = ${partText(p)}`, t.name);
		} else if (t.form === "list") line(`${t.name} = [${t.parts.map(partText).join(", ")}]`, t.name);
		else line(`${t.name} = group([${t.parts.map(partText).join(", ")}], at=(${t.groupAt.map(num).join(", ")}), turn=${num(t.groupTurn)})`, t.name);
	}
	for (const p of c.people) {
		const args = [`at=(${p.at.map(num).join(", ")})`, `face=${num(p.face)}`];
		if (p.color) args.push(`color=${p.color.startsWith("#") ? `"${p.color}"` : p.color}`);
		if (p.scale !== undefined) args.push(`scale=${num(p.scale)}`);
		line(`${p.name} = person(${args.join(", ")})`, p.name);
	}
	for (const m of c.motions) line(`${m.name} = motion(${JSON.stringify(m.words)}${m.who ? `, who=[${m.who.join(", ")}]` : ""}${m.frames !== null ? `, frames=${m.frames}` : ""})`, m.name);
	for (const s of c.shots) {
		const args = [String(s.start), String(s.end)];
		if (s.subjects) args.push(`subjects=[${s.subjects.join(", ")}]`);
		if (s.exact) args.push(`eye=(${s.exact.eye.map(num).join(", ")})`, `look=(${s.exact.look.map(num).join(", ")})`, `lens=${s.exact.lens}`);
		else { args.push(`size=${JSON.stringify(s.intent.size)}`); if (s.intent.view) args.push(`view=${s.intent.view}`); }
		line(`${s.name} = shot(${args.join(", ")})`, s.name);
	}
	if (c.timeline && c.timelineFirst === false) line(c.timeline.frames !== undefined ? `timeline(${c.timeline.frames})` : `timeline(seconds=${num(c.timeline.seconds)})`, "@timeline");
	for (const extra of c.extra ?? []) line(extra.text, extra.name);
	return { script: lines.join("\n"), at };
}

// ---- the document the Studio's functions build ---------------------------------------------------------------------
function thingOf(t) {
	if (t.form === "one") return partThing(t.parts[0]);
	const g = groupOf(t.parts);
	if (t.form === "group") return { ...g, at: [t.groupAt[0], g.at[1], t.groupAt[1]], turn: g.turn + t.groupTurn };
	return g;
}
function build(c, lineOf) {
	const frames = c.timeline ? (c.timeline.frames ?? Math.round(c.timeline.seconds * 24)) : 360;
	const recipes = {};
	let objects = [];
	for (const t of c.things) {
		const thing = thingOf(t), placement = { x: round2(thing.at[0]), y: round2(thing.at[1]), z: round2(thing.at[2]), rot: round2(thing.turn) };
		const raw = writtenRecipe(thing);
		let recipe = raw;
		if (needsRecipe(thing)) {
			const kept = normalizeSculptRecipeKeeping(raw);
			if (!kept.ok) {
				recipes[t.name] = { error: `Recipe refused at ${kept.error}` };
				return { refused: { line: lineOf[t.name], contains: `${t.name}: Recipe refused at` }, recipes, raw: { [t.name]: raw } };
			}
			recipes[t.name] = { recipe: kept.recipe, ...sculptStandingBox(kept.recipe), ...(kept.skipped.length ? { skipped: kept.skipped.map(s => ({ id: s.id, error: s.error })) } : {}) };
			recipe = kept.recipe;
		}
		const made = createSculptObject({ recipe, name: t.name }, objects, placement);
		if (made.error) return { refused: { line: lineOf[t.name], contains: `${t.name}: Recipe refused at` }, recipes };
		objects = [...objects, updateSceneObject([made.object], made.object.id, { ...placement, name: t.name })[0]];
	}
	const ids = new Map();
	let characters = [];
	for (const p of c.people) {
		const value = { model: "x-bot-tpose", x: p.at[0], z: p.at[1], rot: p.face, ...(p.color ? { tint: hex(p.color) } : {}), ...(p.scale !== undefined ? { scale: p.scale } : {}), look: lookForForm("human"), id: createStableItemId("character") };
		const row = createCharacterEntry(value, characters.length);
		characters = [...characters, row];
		ids.set(p.name, row.id);
	}
	const stage = createSceneStage({ characters, figureBody: 0.943 }); // the rows are of the cube look's body already (scenes.js:262-267)
	const filmback = { sensorId: stage.sensorId, aspectRatio: shotAspectRatio(stage.shotAspect) };
	const liveCamera = { position: { x: 0, y: 1.5, z: 5 }, lookAt: { x: 0, y: 1.3, z: 0 }, focalMm: fovToFocalMm(45 * Math.PI / 180, filmback.sensorId, filmback.aspectRatio) };
	// the double of a rig figure's box: its standing box at its place (tests/human_documents.rs answers the same)
	const ports = { bounds: ({ entity }) => proxyFigureBounds(entity, { ...(characters.find(r => r.id === entity.id) ?? entity), posture: "stand" }) };
	let shots = [];
	for (const s of [...c.shots].sort((a, b) => a.start - b.start)) {
		const subjectIds = (s.subjects ?? c.people.map(p => p.name)).map(n => ids.get(n));
		const before = shots;
		shots = addShotAtFrame(shots, s.start, frames, { pos: { x: 0, y: 1.5, z: 5 }, yaw: 0, pitch: 0, fovDeg: 45 });
		const id = shots.find(row => !before.includes(row))?.id;
		if (!id) throw new Error(`${c.name}: no free frames for ${s.name}`);
		const shot = shots.find(row => row.id === id), endFrame = Math.min(s.end, frames) - 1;
		for (const [edge, frame] of s.start > shot.endFrame ? [["end", endFrame], ["start", s.start]] : [["start", s.start], ["end", endFrame]]) shots = resizeShot(shots, id, edge, frame, frames);
		const framing = s.exact ? { exact: { position: { x: s.exact.eye[0], y: s.exact.eye[1], z: s.exact.eye[2] }, lookAt: { x: s.exact.look[0], y: s.exact.look[1], z: s.exact.look[2] }, focalMm: s.exact.lens } } : { intent: { level: "eye", view: "front", ...s.intent } };
		const state = { characters, objects, frameCount: frames, frame: s.start, camera: liveCamera, filmback, shotDocument: { shots }, selectedShotId: id };
		try {
			shots = frameDraft({ name: "frame_shot", args: { shotId: id, subjectIds, framing, keyAtFrame: s.start } }, state, ports).draft.shotDocument.shots;
		} catch (error) {
			return { refused: { line: lineOf[s.name], contains: `${s.name}: ${String(error.message).split("\n")[0].slice(0, 40)}` }, recipes };
		}
	}
	const shotDocument = shots.length || frames !== 360 ? createShotAuthoringDocument({ shots, frameCount: frames }) : null;
	const scene = { ...createScene("SCENE 01"), id: "scene-k1", objects, shotDocument, stage };
	const project = createProjectDocument({ scenesDocument: { version: SCENES_VERSION, activeSceneId: scene.id, scenes: [scene] }, workspaceLayout: null, name: "human", form: "human", savedAt: 1757000000000 });
	const read = readProjectDocument(JSON.stringify(project));
	if (!read.ok) throw new Error(`${c.name}: the Studio's reader refuses the expected document: ${read.reason}`);
	const asks = c.motions.map(m => ({ name: m.name, words: m.words, who: (m.who ?? []).map(n => ids.get(n)), frames: m.frames }));
	return { document: JSON.parse(JSON.stringify(project)), recipes, asks };
}

// ---- the cases -----------------------------------------------------------------------------------------------------
const cases = [];
const add = c => {
	const { script, at } = scriptOf(c);
	const built = build(c, at);
	const raw = Object.fromEntries(c.things.map(t => [t.name, thingOf(t)]).filter(([, t]) => needsRecipe(t)).map(([n, t]) => [n, writtenRecipe(t)]));
	if (c.refused) cases.push({ name: c.name, script, recipes: built.recipes ?? {}, prepare: raw, ok: false, line: at[c.refused.at] ?? c.refused.line, contains: c.refused.contains });
	else if (built.refused) cases.push({ name: c.name, script, recipes: built.recipes, prepare: raw, ok: false, line: built.refused.line, contains: built.refused.contains });
	else cases.push({ name: c.name, script, recipes: built.recipes, prepare: raw, ok: true, document: built.document, asks: built.asks });
};
// every construct alone, then combined, with values at both ends
for (const kind of ["parts", "people", "motions", "shots", "timeline", "mixed"]) for (let i = 0; i < 55; i++) add(randomCase(kind, i));
for (const shape of Object.keys(SHAPES)) for (let i = 0; i < 4; i++) add({ name: `shape-${shape}-${i}`, timeline: null, things: [{ name: "t1", form: "one", parts: [randomPart({ shapes: [shape] })] }], people: [], motions: [], shots: [] });
const ends = [
	{ name: "end-person-far", people: [{ name: "p1", at: [240, -240], face: 0 }] },
	{ name: "end-person-scale-low", people: [{ name: "p1", at: [0, 0], face: -180, scale: 0.2 }] },
	{ name: "end-person-scale-high", people: [{ name: "p1", at: [0, 0], face: 180, scale: 3 }] },
	{ name: "end-timeline-low", timeline: { frames: 24 }, people: [{ name: "p1", at: [0, 0], face: 0 }] },
	{ name: "end-timeline-high", timeline: { frames: 28800 }, people: [{ name: "p1", at: [0, 0], face: 0 }] },
	{ name: "end-timeline-360", timeline: { frames: 360 } },
	{ name: "end-timeline-seconds", timeline: { seconds: 0.99 }, people: [{ name: "p1", at: [0, 0], face: 0 }] },
	{ name: "end-part-big", things: [{ name: "t1", form: "one", parts: [{ shape: "box", size: [60, 30, 60], at: [0, 0, 0], turn: null, color: null, keys: {} }] }] },
	{ name: "end-part-small", things: [{ name: "t1", form: "one", parts: [{ shape: "cylinder", size: [0.001, 0.001, 0.001], at: [0, 0, 0], turn: null, color: null, keys: {} }] }] },
	{ name: "end-round-0", things: [{ name: "t1", form: "one", parts: [{ shape: "box", size: [1, 1, 1], at: [0, 0, 0], turn: null, color: null, keys: {}, round: 0 }] }] },
	{ name: "end-round-1", things: [{ name: "t1", form: "one", parts: [{ shape: "blob", size: [1, 1, 1], at: [0, 0, 0], turn: [90, 0, 0], color: null, keys: {}, round: 1 }] }] },
	{ name: "end-motion-frames-1", people: [{ name: "p1", at: [0, 0], face: 0 }], motions: [{ name: "m1", words: "a", who: ["p1"], frames: 1 }] },
	{ name: "end-motion-frames-max", people: [{ name: "p1", at: [0, 0], face: 0 }], motions: [{ name: "m1", words: "stands still", who: null, frames: 28800 }] },
	{ name: "end-shot-whole", timeline: { frames: 24 }, people: [{ name: "p1", at: [0, 0], face: 0 }], shots: [{ name: "s1", start: 0, end: 24, subjects: null, intent: { size: "wide shot" } }] },
	{ name: "end-48-parts", things: [{ name: "t1", form: "list", parts: Array.from({ length: 48 }, (_, i) => ({ shape: i % 2 ? "cylinder" : "box", size: [0.1, 0.1, 0.1], at: [i * 0.2, 0, 0], turn: null, color: null, keys: {} })) }] },
];
for (const e of ends) add({ timeline: null, things: [], people: [], motions: [], shots: [], ...e });
// deliberate errors: the kernel refuses at the line with the sentence
const person = [{ name: "p1", at: [0, 0], face: 0 }];
const errors = [
	["err-sit", "p1 = person(sit, at=(0, 0))", 1, "p1: a rig figure's posture and travel are body motion"],
	["err-lie", "p1 = person(at=(0, 0), posture=lie)", 1, "p1: a rig figure's posture and travel are body motion"],
	["err-pin", "p1 = person(at=(0, 0)) | pin(30, at=(1, 1))", 1, "p1: a rig figure's posture and travel are body motion"],
	["err-pin-later", "p1 = person(at=(0, 0))\np2 = p1 | pin(24, at=(1, 0))", 2, "p1: a rig figure's posture and travel are body motion"],
	["err-timeline-short", "timeline(10)", 1, "the timeline is a whole number of frames from 24 to 28800"],
	["err-timeline-long", "timeline(28801)", 1, "the timeline is a whole number of frames from 24 to 28800"],
	["err-timeline-both", "timeline(240, seconds=10)", 1, "timeline() takes the length in frames"],
	["err-timeline-frac", "timeline(240.5)", 1, "the timeline is a whole number of frames"],
	["err-timeline-shot", "p1 = person(at=(0, 0))\ns1 = shot(0, 300, eye=(0, 1.6, 4), look=(0, 1, 0))\ntimeline(240)", 3, "timeline(240): shorter than what the scene holds: shot s1 ends at frame 299"],
	["err-motion-word", "p1 = person(at=(0, 0))\nm1 = motion(walk, who=[p1])", 2, "motion() takes the request in words as a text"],
	["err-motion-empty", "m1 = motion(\"  \")", 1, "motion() takes the request in words as a text"],
	["err-motion-thing", "t1 = box(1, 1, 1)\nm1 = motion(\"jumps\", who=[t1])", 2, "motion()'s who= names people declared before it; t1 is a thing"],
	["err-motion-undeclared", "m1 = motion(\"jumps\", who=[nobody])", 1, "motion()'s who= names people declared before it; nobody is not declared"],
	["err-motion-frames-0", "m1 = motion(\"jumps\", frames=0)", 1, "motion()'s frames= is the clip's length"],
	["err-motion-frames-frac", "m1 = motion(\"jumps\", frames=1.5)", 1, "motion()'s frames= is the clip's length"],
	["err-motion-key", "m1 = motion(\"jumps\", speed=2)", 1, "motion() takes words=, who=, frames=, not speed="],
	["err-part-size", "t1 = part(cylinder, at=(0, 0, 0))", 1, "part() needs size=(w, h, d)"],
	["err-part-shape", "t1 = part(size=(1, 1, 1))", 1, "part() needs a shape first"],
	["err-part-big", "t1 = part(cylinder, size=(61, 1, 1))", 1, "a part is at most 60 m wide or deep and 30 m tall"],
	["err-part-zero", "t1 = part(cylinder, size=(0, 1, 1))", 1, "a part's width, height and depth are above 0"],
	["err-part-round", "t1 = part(box, size=(1, 1, 1), round=2)", 1, "a part's round is 0 to 1"],
	["err-part-id", "t1 = part(box, size=(1, 1, 1), id=x)", 1, "part() writes id, position, rotation and roundness itself"],
	["err-part-key-rec", "p1 = person(at=(0, 0))\nt1 = part(tube, size=(1, 1, 1), path=p1)", 2, "part()'s path= is a number, a word, a text or a list of them"],
	["err-part-turn", "t1 = part(box, size=(1, 1, 1), turn=(1, 2))", 1, "turn is a list of 3 numbers"],
	["err-part-pos", "t1 = part(box, cylinder, size=(1, 1, 1))", 1, "part() takes the shape, then size="],
	["err-person-scale", "p1 = person(at=(0, 0), scale=3.5)", 1, "a person's scale is 0.2 to 3"],
	["err-over", "p1 = person(at=(0, 0))\ns1 = shot(0, 48, size=ws, over=shot)", 2, "s1: over=shot is not built for this kernel yet"],
	["err-builtin-name", "motion = box(1, 1, 1)", 1, "motion is a built-in name: pick another"],
	["err-def-name", "def part(x) = box(x, 1, 1)", 1, "part is a built-in name"],
	["err-unknown-fn", "t1 = cone(1, 1)", 1, "cone is no function here: the script's functions are box, part, group, person, shot, key"],
];
for (const [name, script, line, contains] of errors) cases.push({ name, script, recipes: {}, prepare: {}, ok: false, line, contains });
// a recipe the Studio refuses: the kernel refuses at the thing's line with the Studio's sentence
for (const [i, part] of [{ shape: "torus", size: [0.5, 0.5, 0.6] }, { shape: "cone", size: [1, 1, 1] }, { shape: "cylinder", size: [1, 1, 1], keys: { taper: 3 } }, { shape: "scatter", size: [1, 1, 1], keys: { item: "box" } }, { shape: "frame", size: [1, 1, 1], keys: { border: 0.6 } }].entries()) {
	add({ name: `refused-${i}`, timeline: null, things: [{ name: "t1", form: "one", parts: [{ at: [0, 0, 0], turn: null, color: null, keys: {}, ...part }] }], people: person, motions: [], shots: [] });
}
// a timeline written after the shots that it cuts
add({ name: "err-timeline-after-shot", timeline: { frames: 100 }, timelineFirst: false, things: [], people: person, motions: [], shots: [{ name: "s1", start: 0, end: 200, subjects: null, exact: { eye: [0, 1.6, 4], look: [0, 1, 0], lens: 35 } }], refused: { at: "@timeline", contains: "timeline(100): shorter than what the scene holds: shot s1 ends at frame 199" } });

const ascii = text => text.replace(/[\u007f-￿]/g, ch => `\\u${ch.charCodeAt(0).toString(16).padStart(4, "0")}`);
writeFileSync(join(here, "human.json"), `${ascii(JSON.stringify(cases))}\n`);
const ok = cases.filter(x => x.ok).length;
console.log(`${cases.length} human-project scripts: ${ok} documents built by the Studio's functions, ${cases.length - ok} refusals expected; ${cases.filter(x => Object.keys(x.prepare).length).length} with a prepared recipe`);
