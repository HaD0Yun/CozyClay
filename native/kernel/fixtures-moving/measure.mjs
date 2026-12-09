// Things that move over time (CONTRACT.md 21), measured on generated scripts against the Studio's own code.
//   node native/kernel/fixtures-moving/measure.mjs <cozykernel binary> [--out summary.json] [--cases cases.json]
// (from the repository root, node_modules installed). Every word alone and with every word it meets, values at both
// ends of their ranges. Per script that should run:
//   load    the kernel's document read by the Studio's loader (src/project.js readProjectDocument, src/scenes.js
//           readSceneDocument) holds the same `path` and `parent` fields the kernel wrote;
//   asked   at each pin's frame the Studio's own placement (src/object-travel.js sceneObjectsAt) puts the thing at
//           the asked place, and before a wait ends it is still at its spot;
//   facts   every place a kernel `travel` fact states agrees with the Studio's placement at that frame
//           (sceneObjectsAt; for a rider src/root-path.js placementAt carried by src/object-travel.js carriedPointAt);
//   notes   every place the eval's note states for a moving name agrees with the Studio's placement too;
//   render  cc-render's frame of the document equals its frame of a copy where each moving thing and rider is
//           still at the place the Studio gives it at that frame, and the thing shows (the copy without it differs).
// A script that should be refused must be refused at its line. Counts are printed and written as JSON.
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { inflateSync } from "node:zlib";

const root = new URL("../../../", import.meta.url).pathname;
const { readProjectDocument } = await import(`${root}src/project.js`);
const { readSceneDocument } = await import(`${root}src/scenes.js`);
const { sceneObjectsAt, carriedPointAt, sceneObjectCarryMatrixAt } = await import(`${root}src/object-travel.js`);
const { placementAt } = await import(`${root}src/root-path.js`);
const { objectTransformAt, createObjectPath } = await import(`${root}src/object-path.js`);

const args = process.argv.slice(2);
const binary = args[0];
const flag = (name) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : null; };
const FPS = 24, NEAR = 0.006, TURN = 0.6;

// ---------- the kernel, over its JSON-lines surface ----------
const kernel = spawn(binary, ["serve"], { stdio: ["pipe", "pipe", "inherit"] });
let buffer = "", waiting = [];
kernel.stdout.on("data", (chunk) => {
	buffer += chunk;
	let at;
	while ((at = buffer.indexOf("\n")) >= 0) {
		const line = buffer.slice(0, at);
		buffer = buffer.slice(at + 1);
		waiting.shift()(JSON.parse(line));
	}
});
let nextId = 0;
const call = (method, session, params = {}) => new Promise((resolve) => {
	waiting.push(resolve);
	kernel.stdin.write(JSON.stringify({ id: ++nextId, method, session, params }) + "\n");
});

// ---------- the cases ----------
const r2 = (v) => Math.round(v * 100) / 100;
const fmt = (v) => String(r2(v));
const cases = [];
const add = (name, form, scripts, expect, movers, asked = [], page = null) => cases.push({ name, form, scripts: Array.isArray(scripts) ? scripts : [scripts], expect, movers, asked, page });
const BOX = (name, at, extra = "") => `${name} = box(1.2, 0.8, 2, at=${at}, color="#d23c32")${extra}`;

// one move from frame 0, both ends of the frames, the room and the speeds
for (const frame of [1, 48, 359]) {
	for (const [x, z] of [[3, 0], [-240, 240], [0, -239.99]]) {
		const length = Math.hypot(x, z), speed = length * FPS / frame;
		const ok = speed >= 0.01 && speed <= 50;
		add(`one move f${frame} to (${x}, ${z})`, "box", BOX("c", "(0, 0)", ` | pin(${frame}, (${x}, ${z}))`), ok ? "ok" : "refused", ["c"], ok ? [["c", frame, [x, 0, z]]] : []);
	}
}
// the average speed at both ends of its range and just past them (places are kept to the centimetre)
for (const [label, x, frame] of [["min", 0.09, 200], ["below min", 0.08, 200], ["max", 208.33, 100], ["above max", 208.34, 100]]) {
	const speed = x * FPS / frame;
	add(`speed ${label}`, "box", BOX("c", "(0, 0)", ` | pin(${frame}, (${x}, 0))`), speed >= 0.01 && speed <= 50 ? "ok" : "refused", ["c"], [["c", frame, [x, 0, 0]]]);
}
// heights: (x, y, z) places at the ends of 0..60, and past them
for (const y of [0, 30, 60, 60.01, -0.01]) add(`height ${y}`, "box", BOX("c", "(0, 0)", ` | pin(60, (2, ${y}, 0))`), y >= 0 && y <= 60 ? "ok" : "refused", ["c"], [["c", 60, [2, Math.max(0, y), 0]]]);
add("room edge past", "box", BOX("c", "(0, 0)", " | pin(200, (240.01, 0))"), "refused", ["c"]);
add("past the timeline", "box", BOX("c", "(0, 0)", " | pin(360, (2, 0))"), "refused", ["c"]);
// waits, several places, both ends of the point count
for (const wait of [1, 24, 300]) add(`wait until f${wait}`, "box", BOX("c", "(1, 1)", ` | pin(${wait}) | pin(${wait + 40}, (5, 1))`), "ok", ["c"], [["c", wait, [1, 0, 1]], ["c", wait + 40, [5, 0, 1]]]);
for (const count of [2, 3, 8, 63, 64]) {
	const pins = Array.from({ length: count - 1 }, (_, i) => [(i + 1) * 5, r2(4 * Math.sin(i + 1)), r2(2 * (i + 1) % 7)]);
	add(`${count} places`, "box", BOX("c", "(0, 0)", pins.map(([f, x, z]) => ` | pin(${f}, (${x}, ${z}))`).join("")), "ok", ["c"], pins.map(([f, x, z]) => ["c", f, [x, 0, z]]));
}
{
	const pins = Array.from({ length: 64 }, (_, i) => [(i + 1) * 5, r2(4 * Math.sin(i + 1)), r2(2 * (i + 1) % 7)]);
	add("65 places", "box", BOX("c", "(0, 0)", pins.map(([f, x, z]) => ` | pin(${f}, (${x}, ${z}))`).join("")), "refused", ["c"]);
}
add("stop and go", "box", BOX("c", "(0, 0)", " | pin(40, (3, 0)) | pin(80) | pin(120, (6, 0))"), "refused", ["c"]);
add("still at the end", "box", BOX("c", "(0, 0)", " | pin(40, (3, 0)) | pin(80) | pin(300)"), "ok", ["c"], [["c", 40, [3, 0, 0]], ["c", 300, [3, 0, 0]]]);
add("never moves", "box", BOX("c", "(0, 0)", " | pin(40)"), "ok", []);
add("pin 0 moves the spot", "box", BOX("c", "(0, 0)", " | pin(0, (2, 2)) | pin(50, (4, 2))"), "ok", ["c"], [["c", 0, [2, 0, 2]], ["c", 50, [4, 0, 2]]]);
add("pin 0 after a pin", "box", BOX("c", "(0, 0)", " | pin(10, (2, 2)) | pin(0, (4, 2))"), "refused", ["c"]);
add("frames out of order", "box", BOX("c", "(0, 0)", " | pin(50, (2, 2)) | pin(40, (4, 2))"), "refused", ["c"]);
for (const face of ["keep", "travel"]) add(`face=${face}`, "box", BOX("c", "(0, 0)", ` | pin(60, (4, 3), face=${face}) | pin(120, (0, 6))`), "ok", ["c"], [["c", 60, [4, 0, 3]], ["c", 120, [0, 0, 6]]]);
add("face=30", "box", BOX("c", "(0, 0)", " | pin(60, (4, 3), face=30)"), "refused", ["c"]);
// places given by a thing and by a person
add("place a thing", "box", [`mark = box(0.3, 0.1, 0.3, at=(5, 5), color="#2f6fd0")`, BOX("c", "(0, 0)", " | pin(72, mark)")].join("\n"), "ok", ["c"], [["c", 72, [5, 0, 5]]]);
add("place a person", "box", [`ana = person(stand, at=(-3, 2))`, BOX("c", "(0, 0)", " | pin(72, ana)")].join("\n"), "ok", ["c"], [["c", 72, [-3, 0, 2]]]);
// every place form with every face and with and without a wait
const PLACES = { "(x, z)": ["(4, -2)", [4, 0, -2]], "(x, y, z)": ["(4, 2.5, -2)", [4, 2.5, -2]], "a thing": ["mark", [5, 0, 5]], "a person": ["ana", [-3, 0, 2]] };
for (const [pn, [place, want]] of Object.entries(PLACES)) {
	for (const face of ["", ", face=keep", ", face=travel"]) {
		for (const wait of [0, 30]) {
			const lines = [`mark = box(0.3, 0.1, 0.3, at=(5, 5), color="#2f6fd0")`, "ana = person(stand, at=(-3, 2))", BOX("c", "(1, 1, 0)".replace("(1, 1, 0)", "(1, 1)"), `${wait ? ` | pin(${wait})` : ""} | pin(90, ${place}${face}) | pin(180, (0, 6))`)];
			add(`place ${pn}${face}${wait ? " after a wait" : ""}`, "box", lines.join("\n"), "ok", ["c"], [["c", 90, want], ["c", 180, [0, want[1], 6]], ...(wait ? [["c", wait, [1, 0, 1]]] : [])]);
		}
	}
}
// with each word that changes a thing after its pins
for (const [op, spot] of [["move(1, 1)", [1, 0, 1]], ["turn(45)", [0, 0, 0]], ["at(2, 3)", [2, 0, 3]], ["color(\"blue\")", [0, 0, 0]]]) {
	add(`pins then ${op}`, "box", BOX("c", "(0, 0)", ` | pin(30, (4, 0)) | ${op}`), "ok", ["c"], [["c", 30, [4, 0, 0]]]);
}
add("pins then group", "box", [BOX("c", "(0, 0)", " | pin(30, (4, 0))"), "g = group(c, box(1, 1, 1, at=(2, 2)))"].join("\n"), "refused", ["c"]);
add("group then pins", "box", ["g = group(box(1, 1, 1, at=(0, 0)), box(0.5, 0.5, 0.5, at=(1, 0))) | pin(48, (6, 0))"].join("\n"), "ok", ["g"], [["g", 48, [6, 0, 0]]]);
// with(): things and people that go with a thing
const CARRIERS = {
	still: BOX("cart", "(0, 0)"),
	moving: BOX("cart", "(0, 0)", " | turn(90) | pin(24) | pin(120, (8, 0)) | pin(200, (8, 6))"),
	lifted: BOX("cart", "(0, 0)", " | pin(100, (0, 12, 0)) | pin(300, (5, 20, 5))"),
	kept: BOX("cart", "(0, 0)", " | pin(60, (4, 0), face=keep) | pin(359, (4, 9))"),
};
const RIDERS = {
	thing: `load = box(0.4, 0.4, 0.4, color="#3f9d4a") | on(cart) | with(cart)`,
	"thing off centre": `load = box(0.4, 0.4, 0.4, color="#3f9d4a") | on(cart, at=(0.3, 0.5)) | with(cart)`,
	"routed thing": `load = box(0.4, 0.4, 0.4, color="#3f9d4a") | on(cart) | pin(150, (0.3, 0.8, 0.5)) | with(cart)`,
	chain: `load = box(0.4, 0.4, 0.4, color="#3f9d4a") | on(cart) | with(cart)\ntop = box(0.2, 0.2, 0.2, color="#e8c437") | on(load) | with(load)`,
	stand: `ana = person(stand, at=(0.2, 0.3), color="#7d4bc0") | with(cart)`,
	sit: `ana = person(sit, at=(0.2, 0.3), color="#7d4bc0") | with(cart)`,
	lie: `ana = person(lie, at=(-0.3, -0.8), color="#7d4bc0") | with(cart)`,
	"walking rider": `ana = person(stand, at=(0.2, -0.6), color="#7d4bc0") | pin(60, (0.2, 0.6)) | with(cart)`,
};
for (const [cn, carrier] of Object.entries(CARRIERS)) {
	for (const [rn, rider] of Object.entries(RIDERS)) {
		const movers = ["cart", ...(rn.startsWith("thing") || rn === "routed thing" ? ["load"] : rn === "chain" ? ["load", "top"] : ["ana"])].filter((n) => cn !== "still" || n !== "cart");
		add(`${rn} with a ${cn} cart`, "box", [carrier, rider].join("\n"), "ok", movers);
	}
}
add("with itself", "box", BOX("cart", "(0, 0)", " | with(cart)"), "refused", []);
add("with a loop", "box", [BOX("a", "(0, 0)"), BOX("b", "(2, 0)", " | with(a)"), "a = a | with(b)"].join("\n"), "refused", []);
add("with a person", "box", ["ana = person(stand, at=(0, 0))", BOX("c", "(1, 0)", " | with(ana)")].join("\n"), "refused", []);
add("with nothing named", "box", BOX("c", "(1, 0)", " | with(box(1, 1, 1))"), "refused", []);
add("group of a rider", "box", [BOX("cart", "(0, 0)"), "load = box(0.4, 0.4, 0.4) | with(cart)", "g = group(load, box(1, 1, 1, at=(3, 0)))"].join("\n"), "refused", []);
// the same words in a human project: things on routes, a rig figure riding, a longer timeline
add("human route", "human", ["timeline(480)", BOX("c", "(0, 0)", " | pin(479, (12, 0))")].join("\n"), "ok", ["c"], [["c", 479, [12, 0, 0]]]);
add("human rider", "human", ["timeline(240)", CARRIERS.moving, `bo = person(at=(0.2, 0.3)) | with(cart)`].join("\n"), "refused", []);
add("human thing with a moving cart", "human", ["timeline(240)", CARRIERS.moving, RIDERS.thing].join("\n"), "ok", ["cart", "load"]);
add("human rig beside a moving cart", "human", ["timeline(240)", CARRIERS.moving, `bo = person(at=(3, 3))`].join("\n"), "ok", ["cart"]);
add("human past the timeline", "human", ["timeline(240)", BOX("c", "(0, 0)", " | pin(240, (12, 0))")].join("\n"), "refused", ["c"]);
// two evals: the words given, then taken back (the record goes back to standing still and to no parent)
add("words taken back", "box", [[CARRIERS.moving, RIDERS.thing].join("\n"), [BOX("cart", "(0, 0)"), `load = box(0.4, 0.4, 0.4, color="#3f9d4a") | on(cart)`].join("\n")], "ok", [], []);
add("route changed", "box", [BOX("c", "(0, 0)", " | pin(48, (3, 0))"), BOX("c", "(0, 0)", " | pin(96, (0, 5))")], "ok", ["c"], [["c", 96, [0, 0, 5]]]);
// shots framed from a rider (the framing reads the person where its own numbers put it at the shot's start)
add("shot of a rider", "box", [CARRIERS.moving, RIDERS.stand, "s = shot(0, 120, subjects=[ana], size=wide)"].join("\n"), "ok", ["cart", "ana"]);

// a carrier turned before it moves and keeping that turn, a carrier routed again in a later eval with its rider
// untouched, a person riding a thing that rides another, and a carrier deleted under its rider
add("stand with a turned kept cart", "box", [BOX("cart", "(1, 2)", " | turn(30) | pin(60, (4, 0), face=keep) | pin(200, (4, 9))"), RIDERS.stand].join("\n"), "ok", ["cart", "ana"], [["cart", 60, [4, 0, 0]], ["cart", 200, [4, 0, 9]]]);
add("thing with a turned kept cart", "box", [BOX("cart", "(1, 2)", " | turn(30) | pin(60, (4, 0), face=keep) | pin(200, (4, 9))"), RIDERS["thing off centre"]].join("\n"), "ok", ["cart", "load"]);
add("carrier routed again", "box", [[CARRIERS.moving, RIDERS.thing, RIDERS.sit.replace("sit", "sit")].join("\n"), BOX("cart", "(0, 0)", " | pin(150, (-6, 4)) | pin(300, (2, 12))")], "ok", ["cart", "load", "ana"], [["cart", 150, [-6, 0, 4]], ["cart", 300, [2, 0, 12]]]);
add("person rides a thing that rides a cart", "box", [CARRIERS.moving, RIDERS.thing, `ana = person(stand, at=(0.1, 0.1), color="#7d4bc0") | with(load)`].join("\n"), "ok", ["cart", "load", "ana"]);
add("carrier deleted under its rider", "box", [[CARRIERS.moving, RIDERS.thing].join("\n"), "del(cart)"], "refused", []);
// a human project's thing whose parts are not plain boxes (read by its bounding box) on a route, and a thing on it
add("human bounded route", "human", ["timeline(240)", BOX("c", "(0, 0)", " | pin(100, (6, 0)) | pin(200, (6, 5))"), "bo = person(at=(3, 4))"].join("\n"), "ok", ["c"], [["c", 100, [6, 0, 0]], ["c", 200, [6, 0, 5]]], { set: { c: { bounded: true } } });
add("human thing with a bounded cart", "human", ["timeline(240)", CARRIERS.moving, RIDERS.thing].join("\n"), "ok", ["cart", "load"], [], { set: { cart: { bounded: true } } });

// routes a page writes (the Studio's own route editor): lean marks, a loop, an extension, a speed curve, and a thing
// grouped under a routed one by the page; the kernel reads them as the Studio plays them
const PAGE_ROUTES = {
	lean: { points: [{ x: 0, y: 0, z: 0 }, { x: 4, y: 0, z: 3 }, { x: 8, y: 1, z: 0 }], marks: [{ t: 0.3, bank: 25, pitch: -10 }, { t: 0.7, bank: -40, pitch: 15 }] },
	loop: { points: [{ x: 0, y: 0, z: 0 }, { x: 5, y: 0, z: 0 }, { x: 5, y: 0, z: 5 }], loop: true, speed: 2 },
	extend: { points: [{ x: 0, y: 0, z: 0 }, { x: 3, y: 0, z: 1 }], extend: true, speed: 1.5 },
	curve: { points: [{ x: 0, y: 0, z: 0 }, { x: 6, y: 2, z: 0 }], timing: { cuts: [{ t: 0.4, d: 0.2 }], envelopes: [[0.2, 1, 2, 1], [3, 1, 0.5]] }, faceTravel: false },
};
for (const [pn, path] of Object.entries(PAGE_ROUTES)) {
	add(`page route ${pn}`, "box", [BOX("c", "(0, 0)"), `load = box(0.4, 0.4, 0.4, color="#3f9d4a") | on(c)`].join("\n"), "ok", ["c", "load"], [], { path });
}

// ---------- the Studio's reading ----------
function studioScene(document) {
	const read = readProjectDocument(JSON.stringify(document));
	if (!read.ok) return { error: read.reason };
	const scenes = readSceneDocument(JSON.stringify(read.project.scenesDocument));
	const doc = scenes.document;
	const scene = doc.scenes.find((s) => s.id === doc.activeSceneId) ?? doc.scenes[0];
	return { scene };
}
const take = (scene) => ({ frameCount: scene.shotDocument?.frameCount ?? 360, fps: FPS });
const objectAt = (scene, id, frame) => sceneObjectsAt(scene.objects, frame, take(scene)).find((o) => o.id === id);
function riderAt(scene, id, frame) {
	const entry = scene.stage.characters.find((c) => c.id === id);
	const placed = placementAt(entry, frame);
	const point = { x: placed.x, y: placed.y ?? entry.y ?? 0, z: placed.z };
	const at = entry.parent ? carriedPointAt(scene.objects, entry.parent, point, frame, take(scene)) : point;
	const carry = entry.parent ? sceneObjectCarryMatrixAt(scene.objects, entry.parent, frame, take(scene)) : null;
	const yaw = carry ? Math.atan2(carry.elements[8], carry.elements[10]) * 180 / Math.PI : 0;
	return { ...at, rot: (placed.rot ?? entry.rot) + yaw, posture: placed.posture ?? entry.posture };
}

// ---------- pictures ----------
function decodePng(b64) {
	const data = Buffer.from(b64, "base64");
	let pos = 8, width = 0, height = 0, idat = [];
	while (pos < data.length) {
		const len = data.readUInt32BE(pos), type = data.toString("ascii", pos + 4, pos + 8), body = data.subarray(pos + 8, pos + 8 + len);
		if (type === "IHDR") { width = body.readUInt32BE(0); height = body.readUInt32BE(4); }
		if (type === "IDAT") idat.push(body);
		pos += 12 + len;
	}
	const raw = inflateSync(Buffer.concat(idat)), bpp = 4, stride = width * bpp, out = Buffer.alloc(height * stride);
	for (let y = 0; y < height; y += 1) {
		const filter = raw[y * (stride + 1)], line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
		for (let x = 0; x < stride; x += 1) {
			const a = x >= bpp ? out[y * stride + x - bpp] : 0, b = y > 0 ? out[(y - 1) * stride + x] : 0, c = x >= bpp && y > 0 ? out[(y - 1) * stride + x - bpp] : 0;
			const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
			const pred = [0, a, b, (a + b) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? b : c][filter];
			out[y * stride + x] = (line[x] + pred) & 255;
		}
	}
	return { width, height, rgba: out };
}
const differing = (a, b) => { let n = 0; for (let i = 0; i < a.rgba.length; i += 4) if (Math.abs(a.rgba[i] - b.rgba[i]) > 8 || Math.abs(a.rgba[i + 1] - b.rgba[i + 1]) > 8 || Math.abs(a.rgba[i + 2] - b.rgba[i + 2]) > 8) n += 1; return n; };

// ---------- run ----------
const totals = { cases: 0, okExpected: 0, refusedExpected: 0, ran: 0, refusedAsExpected: 0, wrong: 0, load: [0, 0], asked: [0, 0], facts: [0, 0], distance: [0, 0], said: [0, 0], notes: [0, 0], turns: [0, 0], render: [0, 0], shows: [0, 0], maxPixels: 0 };
const failures = [];
const filterName = flag("--only");
let session = 0;
for (const c of cases) {
	if (filterName && !c.name.includes(filterName)) continue;
	totals.cases += 1;
	c.expect === "ok" ? totals.okExpected += 1 : totals.refusedExpected += 1;
	const name = `m${++session}`;
	await call("new", name, { form: c.form });
	let answer = null;
	for (const script of c.scripts) {
		answer = await call("eval", name, { script });
		if (!answer.ok) break;
	}
	if (c.expect === "refused") {
		if (!answer.ok && answer.error?.line) totals.refusedAsExpected += 1;
		else { totals.wrong += 1; failures.push(`${c.name}: expected a refusal at a line, got ${JSON.stringify(answer.ok ? answer.result.notes : answer.error)}`); }
		await call("close", name);
		continue;
	}
	if (!answer.ok) { totals.wrong += 1; failures.push(`${c.name}: refused: ${answer.error?.message}`); await call("close", name); continue; }
	if (c.page) {
		// the page's own edit: the route on c, and load grouped under c; or a thing made of parts that are not plain
		// boxes (a human project reads it by its bounding box: the Studio's answer gives footprint and height)
		const d = (await call("doc", name)).result.document;
		const sc = d.scenes.scenes[0], ids = new Map(sc.stage.kernel.names.map((n) => [n.name, n.id]));
		const unboxed = (id) => {
			const o = sc.objects.find((x) => x.id === id);
			const p = o.recipe.parts[0];
			return { recipe: { ...o.recipe, parts: o.recipe.parts.map((q) => ({ ...q, shape: "cylinder" })) }, footprint: { width: p.size[0], depth: p.size[2] }, height: p.size[1] };
		};
		const ops = c.page.set
			? Object.entries(c.page.set).map(([n]) => ({ op: "set", in: "objects", id: ids.get(n), fields: unboxed(ids.get(n)) }))
			: [{ op: "set", in: "objects", id: ids.get("c"), fields: { path: c.page.path } }, { op: "set", in: "objects", id: ids.get("load"), fields: { parent: ids.get("c") } }];
		const patched = await call("patch", name, { ops });
		if (!patched.ok) { totals.wrong += 1; failures.push(`${c.name}: patch refused: ${patched.error?.message}`); await call("close", name); continue; }
	}
	totals.ran += 1;
	const notes = answer.result.notes ?? [];
	const { document } = (await call("doc", name)).result;
	const kernelScene = document.scenes.scenes.find((s) => s.id === document.scenes.activeSceneId) ?? document.scenes.scenes[0];
	const names = new Map(kernelScene.stage.kernel.names.map((n) => [n.name, n.id]));
	// load
	const { scene, error } = studioScene(document);
	let loadOk = !error;
	if (scene) {
		for (const o of kernelScene.objects) {
			const s = scene.objects.find((x) => x.id === o.id);
			if (!s || JSON.stringify(s.path ?? null) !== JSON.stringify(o.path ?? null) || (s.parent ?? null) !== (o.parent ?? null)) loadOk = false;
			// a route the kernel wrote is already in the form the Studio's normalizer gives it
			if (!c.page && o.path && JSON.stringify(createObjectPath(o.path)) !== JSON.stringify(o.path)) loadOk = false;
		}
		for (const ch of kernelScene.stage.characters) if ((scene.stage.characters.find((x) => x.id === ch.id)?.parent ?? null) !== (ch.parent ?? null)) loadOk = false;
	}
	totals.load[loadOk ? 0 : 1] += 1;
	if (!loadOk) { failures.push(`${c.name}: the Studio's loader does not hold the fields (${error ?? "path or parent differ"})`); await call("close", name); continue; }
	// movers hold their fields
	for (const m of c.movers) {
		const id = names.get(m);
		const o = kernelScene.objects.find((x) => x.id === id), ch = kernelScene.stage.characters.find((x) => x.id === id);
		if (!(o?.path || o?.parent || ch?.parent)) failures.push(`${c.name}: ${m} holds no path or parent`);
	}
	// asked
	for (const [m, frame, want] of c.asked) {
		const at = objectAt(scene, names.get(m), frame);
		const off = Math.hypot(at.x - want[0], at.y - want[1], at.z - want[2]);
		totals.asked[off <= NEAR ? 0 : 1] += 1;
		if (off > NEAR) failures.push(`${c.name}: ${m} at f${frame} is (${fmt(at.x)}, ${fmt(at.y)}, ${fmt(at.z)}), asked (${want.join(", ")})`);
	}
	// facts
	const measured = (await call("measure", name)).result;
	const facts = measured.facts.filter((f) => f.kind === "travel");
	// what the not-measured list says of each mover is true: it is drawn and told (rule 7)
	for (const m of c.movers) {
		const said = (measured.notMeasured ?? []).find((u) => u.id === names.get(m));
		const ok = !said || !/not drawn|not measured/.test(said.reason);
		totals.said[ok ? 0 : 1] += 1;
		if (!ok) failures.push(`${c.name}: ${m} is said "${said.reason}"`);
	}
	// the distance a fact states, summed over whole frames of the Studio's placement
	for (const f of facts.filter((f) => !f.rides && f.distanceM !== undefined)) {
		const last = Math.max(...f.keys.map((k) => k.frame));
		let total = 0, prev = null;
		for (let i = 0; i <= Math.ceil(last); i += 1) {
			const at = objectAt(scene, f.subject, Math.min(i, last));
			if (prev) total += Math.hypot(at.x - prev.x, at.y - prev.y, at.z - prev.z);
			prev = at;
		}
		const ok = Math.abs(total - f.distanceM) <= 0.011;
		totals.distance[ok ? 0 : 1] += 1;
		if (!ok) failures.push(`${c.name}: fact ${f.subject} says ${f.distanceM} m travelled; the Studio's frames sum ${fmt(total)} m`);
	}
	for (const f of facts) {
		for (const key of f.keys) {
			const isRider = !!f.rides;
			const at = isRider ? riderAt(scene, f.subject, key.frame) : objectAt(scene, f.subject, key.frame);
			let ok = Math.abs(at.x - key.x) <= NEAR && Math.abs(at.z - key.z) <= NEAR && Math.abs((at.y ?? 0) - key.y) <= NEAR;
			if (!isRider && key.turn !== undefined) ok &&= Math.abs(((at.rot - key.turn) % 360 + 540) % 360 - 180) <= TURN;
			totals.facts[ok ? 0 : 1] += 1;
			if (!ok) failures.push(`${c.name}: fact ${f.subject} f${key.frame} says (${key.x}, ${key.y}, ${key.z}) turn ${key.turn}; the Studio places it (${fmt(at.x)}, ${fmt(at.y ?? 0)}, ${fmt(at.z)}) turn ${fmt(at.rot ?? 0)}`);
		}
	}
	// notes: "f<frame> (x, y, z)" of things, "f<frame> (x, z)" of riders, on the line of each moving name
	for (const line of notes) {
		const who = line.split(":")[0];
		const id = names.get(who);
		if (!id) continue;
		const isRider = kernelScene.stage.characters.some((x) => x.id === id);
		const body = line.includes("goes with") && !line.includes("route ") ? line : line.split("; goes with")[0];
		const own = / on \S+ as \S+ is declared/.test(body.split(":").slice(0, 2).join(":"));
		for (const match of body.matchAll(/f(?:0-f)?([\d.]+) \((-?[\d.]+), (-?[\d.]+)(?:, (-?[\d.]+))?\)(?: turn (-?[\d.]+))?/g)) {
			const frame = Number(match[1]);
			const nums = match.slice(2, 5).filter((v) => v !== undefined).map(Number);
			const at = isRider ? riderAt(scene, id, frame) : own ? objectTransformAt(scene.objects.find((o) => o.id === id), frame, take(scene)) : objectAt(scene, id, frame);
			const ok = isRider ? Math.abs(at.x - nums[0]) <= NEAR && Math.abs(at.z - nums[1]) <= NEAR : Math.abs(at.x - nums[0]) <= NEAR && Math.abs(at.y - nums[1]) <= NEAR && Math.abs(at.z - nums[2]) <= NEAR;
			totals.notes[ok ? 0 : 1] += 1;
			if (!ok) failures.push(`${c.name}: note "${line}" at f${frame}: the Studio places it (${fmt(at.x)}, ${fmt(at.y ?? 0)}, ${fmt(at.z)})`);
			if (match[5] !== undefined) {
				// a told turn is rounded to the degree
				const turnOk = Math.abs(((at.rot - Number(match[5])) % 360 + 540) % 360 - 180) <= TURN + 0.5;
				totals.turns[turnOk ? 0 : 1] += 1;
				if (!turnOk) failures.push(`${c.name}: note "${line}" at f${frame}: turn ${match[5]}, the Studio turns it ${fmt(at.rot)}`);
			}
		}
		if (line.includes("; goes with")) {
			const tail = line.split("; goes with")[1];
			for (const match of tail.matchAll(/f([\d.]+) \((-?[\d.]+), (-?[\d.]+), (-?[\d.]+)\)/g)) {
				const frame = Number(match[1]), at = objectAt(scene, id, frame);
				const ok = Math.abs(at.x - Number(match[2])) <= NEAR && Math.abs(at.y - Number(match[3])) <= NEAR && Math.abs(at.z - Number(match[4])) <= NEAR;
				totals.notes[ok ? 0 : 1] += 1;
				if (!ok) failures.push(`${c.name}: note "${line}" at f${frame}: the Studio places it (${fmt(at.x)}, ${fmt(at.y)}, ${fmt(at.z)})`);
			}
		}
	}
	// render: each mover at two frames, through a camera above where the Studio puts it (the case's own shots go
	// first: a shot may not overlap another)
	for (const n of kernelScene.stage.kernel.names.filter((n) => n.kind === "shot")) await call("eval", name, { script: `del(${n.name})` });
	for (const m of c.movers) {
		const id = names.get(m);
		const isRider = kernelScene.stage.characters.some((x) => x.id === id);
		const frameCount = take(scene).frameCount;
		for (const frame of [Math.round(frameCount * 0.3), frameCount - 1]) {
			const at = isRider ? riderAt(scene, id, frame) : objectAt(scene, id, frame);
			const y = (at.y ?? 0) + 0.5;
			const camName = `cam${frame}`;
			if (!kernelScene.stage.characters.length) await call("eval", name, { script: "far = person(stand, at=(230, 230))" });
			const cam = await call("eval", name, { script: `${camName} = shot(${frame}, ${frame + 1}, eye=(${at.x}, ${y + 6}, ${at.z + 4}), look=(${at.x}, ${y}, ${at.z}), lens=24)` });
			if (!cam.ok) { failures.push(`${c.name}: camera: ${cam.error.message}`); continue; }
			const moving = decodePng((await call("render", name, { view: "shot", shot: camName, frame, width: 320, height: 180 })).result.png);
			const { document: withCam } = (await call("doc", name)).result;
			const bake = (hideId) => {
				const copy = JSON.parse(JSON.stringify(withCam));
				const sc = copy.scenes.scenes.find((s) => s.id === copy.scenes.activeSceneId) ?? copy.scenes.scenes[0];
				const posed = sceneObjectsAt(scene.objects, frame, take(scene));
				for (const o of sc.objects) {
					if (!o.path && !o.parent) continue;
					const p = posed.find((x) => x.id === o.id);
					Object.assign(o, { x: p.x, y: p.y, z: p.z, rot: p.rot, rotX: p.rotX ?? 0, rotZ: p.rotZ ?? 0, path: null, parent: null });
				}
				for (const ch of sc.stage.characters) {
					if (!ch.parent) continue;
					const p = riderAt(scene, ch.id, frame);
					Object.assign(ch, { x: p.x, y: p.y ?? 0, z: p.z, rot: p.rot, posture: p.posture, parent: null, layer: { ...ch.layer, waypoints: [] } });
				}
				sc.objects = sc.objects.map((o) => (o.id === hideId ? { ...o, hidden: true } : o));
				sc.stage.characters = sc.stage.characters.map((ch) => (ch.id === hideId ? { ...ch, hidden: true } : ch));
				return copy;
			};
			const draw = async (doc) => {
				const s = `b${++session}`;
				await call("open", s, { document: doc });
				const png = (await call("render", s, { view: "shot", shot: camName, frame, width: 320, height: 180 })).result?.png;
				await call("close", s);
				return png ? decodePng(png) : null;
			};
			const baked = await draw(bake(null)), without = await draw(bake(id));
			if (!baked || !without) { failures.push(`${c.name}: the baked copy does not render`); continue; }
			const diff = differing(moving, baked), shows = differing(baked, without);
			totals.maxPixels = Math.max(totals.maxPixels, diff);
			const ok = diff <= 0.002 * 320 * 180;
			totals.render[ok ? 0 : 1] += 1;
			totals.shows[shows > 0 ? 0 : 1] += 1;
			if (!ok) failures.push(`${c.name}: ${m} at f${frame}: ${diff} pixels differ from the copy placed by the Studio`);
			if (!ok && flag("--dump")) writeFileSync(`${flag("--dump")}/${c.name.replace(/\W+/g, "-")}-${m}-${frame}.json`, JSON.stringify({ moving: withCam, baked: bake(null), camName, frame }));
			if (shows === 0) failures.push(`${c.name}: ${m} at f${frame}: not seen by the camera`);
			await call("eval", name, { script: `del(${camName})` });
		}
	}
	await call("close", name);
}
kernel.stdin.end();
const summary = { ...totals, failures };
console.log(JSON.stringify({ ...totals, failures: failures.length }, null, 1));
for (const f of failures.slice(0, 40)) console.log("  " + f);
if (flag("--out")) writeFileSync(flag("--out"), JSON.stringify(summary, null, 1));
if (flag("--cases")) writeFileSync(flag("--cases"), JSON.stringify(cases, null, 1));
