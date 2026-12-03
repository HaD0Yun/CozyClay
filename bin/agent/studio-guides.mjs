// Guides read on demand (lowvis engine): text that matters for one kind of work a tool family does, read when that work
// is done instead of on every call. Each guide states what the family's tools do and how they answer, never a recipe for
// one object, motion or scene. A guide reaches the model in the answer of a Studio tool call:
//   - read: inspect_studio { scope: "actions", ids } with its id ("guide.camera") or an action id of its family;
//   - handed over: the first answer of a call of its family (a call inside a script: the script's own answer,
//     script-tool.mjs; a refused call: the next answer).
// The conversation is the record of which guides it holds: before each model request the desk reads the view the model
// gets (guidesInView), so a guide whose answer never reached the model (a call refused after it ran, a stopped turn) or
// that left the view (an edited last message, turns the budget cut) comes again with the next call of its family, and
// a restart of the sidecar hands none twice.
// The always-read prompt keeps one line per guide and the line on how they are read (studio-prompt-lowvis.mjs).

export const GUIDES = Object.freeze({
	build: "For each kind of thing set its key sizes in metres from the real thing and list its parts first: the 4-6 features that make it read as that thing, as one dominant main mass, secondary forms that sink into it and a few telling details. Build it as ONE object.sculpt recipe of about 12-40 parts with the right shape per part, repeat for 3 or more identical parts (spokes, slats, steps), mirror: true for left/right pairs and two to four related colours; no part floats, sits on a pedestal or stays one plain ball or box. Call object.sculpt with run_action, directly or in a script, several kinds in one turn: each call carries a box check and a close-up picture (three views beside a figure of a scale-1 character; a script returns 8 at most). Fix what the box check flags, then the biggest flaw you see (silhouette, proportion, a missing feature) with object.sculpt { id, edits } instead of resending the whole recipe, at most two rounds per kind, and stop when what is left is subtle. Place the rest with ONE object.duplicate { objectId, copies: [{ x, z, rot, scale }] } per kind, scale 0.8-1.25 and every yaw different, with two or three kinds for a crowd (trees, rocks). With a reference image, also measure where the outline's landmarks sit in it (limb tips, head top, feet, as fractions of height), place recipe parts on them, allow three rounds, and say which sides the image could not show.",
	light: "stage.applyLighting { preset } (day, overcast, golden, dusk, night, interior, stage) writes all of stage.lighting and stage.keyLight; each field stays tunable. A light is an object (kind point-light, spot-light or directional-light, object.light), steady unless its flicker is set; object.glow makes a record self-lit; smoke, steam, fire, sparks, dust, rain, snow or a swing trail is an effect object (object.effect) the take carries. verify_result checks [\"lighting\"] renders the shot frame: the lights on each subject, and luma on the 16-235 scale: frameLuma (the frame's mean), each subject's luma (its body's median) and around (the median just around it). underFloor lists a frame under 43 and a body at 18.6 or under (black), which the turn's review also tells after a lighting change in a scene with a cast. A contact sheet shows lights and effects.",
	camera: "A shot whose subjects travel is framed with frame_shot { over: \"travel\" } (a rail that travels with them) unless the user asks for a still camera; over: \"shot\" holds one camera for subjects that stay in place. Any other move is one shot.setCameraRail { points: 2-6 floor marks { x, z }, height, aim: cast ids or a point, aimHeight, focalMm }: a whole push-in, orbit, track or crane. Never key the camera every few frames: each key eases in and out, so the camera stops at it. shot.setCameraMode { mode: keys | follow | rail } switches a shot's camera. Coverage: a wide master holds all named visible characters; add interaction coverage and singles as needed. OTS covers an interacting pair: behind the near shoulder of the off-screen partner, on the established axis side, looking at the on-screen character. 180-degree rule: preserve each relevant pair's established screen direction. Groups need geography and interaction axes, not one arbitrary first pair. Keep geometry.axisConsistent true where an axis is reported; read cameraSide against that axis. Eyeline: each character looks at the person or action addressed, not one arbitrary pair. Shot size vocabulary: a wide shot shows the whole body with room around it, a medium shot frames from the waist up, a close-up frames the face and shoulders; the derivedSize frame_shot returns is the size you got, and a SHOT_SIZE warning names a size other than the one asked. Never call a shot a master, an OTS or a single unless its derivedSize and cameraSide support it; report what the receipts and verify_result measured.",
});

const isRecord = value => Boolean(value) && typeof value === "object" && !Array.isArray(value);
const LIGHT_KINDS = /^(point-light|spot-light|directional-light|effect)$/;
const LIGHT_PATHS = new Set(["light", "glow", "effect"]);
// Whether args name a light, glow or effect field, or add a light or an effect (object.set, patch_elements, object.add, arrange_objects).
function touchesLight(value, depth = 0) {
	if (depth > 6 || !value || typeof value !== "object") return false;
	if (Array.isArray(value)) return value.some(item => touchesLight(item, depth + 1));
	return Object.entries(value).some(([key, item]) => LIGHT_PATHS.has(key) || (key === "kind" && typeof item === "string" && LIGHT_KINDS.test(item)) || (key === "path" && typeof item === "string" && LIGHT_PATHS.has(item.split(".").pop())) || touchesLight(item, depth + 1));
}

/** The guides an action id belongs to. */
function guidesOfAction(id, args) {
	if (typeof id !== "string") return [];
	if (/^(object\.(sculpt|duplicate)|sculpt\.compare)$/.test(id)) return ["build"];
	if (/^shot\./.test(id)) return ["camera"];
	if (/^stage\./.test(id) && id !== "stage.setFilmback") return ["light"];
	return touchesLight(args) ? ["light"] : [];
}

// A patch by the kind it targets: a shot's fields are the camera's, the stage's lighting.* and keyLight.* the light's.
const STAGE_LIGHT = /^(lighting|keyLight)\./;
const guidesOfPatch = args => (Array.isArray(args?.ops) ? args.ops : []).flatMap(op => (op?.target?.kind === "shot" ? ["camera"]
	: op?.target?.kind === "stage" && isRecord(op.set) && Object.keys(op.set).some(key => STAGE_LIGHT.test(key)) ? ["light"] : []));

/** The guides a Studio tool call belongs to, by the tool, its action and its arguments. */
export function guidesOfCall(name, args) {
	if (name === "frame_shot") return ["camera"];
	if (name === "run_action") return guidesOfAction(args?.action, args?.args);
	if (name === "verify_result") return Array.isArray(args?.checks) && args.checks.includes("lighting") ? ["light"] : [];
	if (name === "inspect_studio") return args?.scope === "actions" && Array.isArray(args.ids) ? [...new Set(args.ids.flatMap(id => guidesOfAction(id)))] : [];
	if (name === "patch_elements") return [...new Set([...guidesOfPatch(args), ...(touchesLight(args) ? ["light"] : [])])];
	return name === "arrange_objects" && touchesLight(args) ? ["light"] : [];
}

/** The guide ids an inspect_studio { scope: "actions", ids } names ("guide.<name>"), which the editor does not have. */
export const guideIds = args => (args?.scope === "actions" && Array.isArray(args.ids) ? args.ids.filter(id => typeof id === "string" && id.startsWith("guide.")) : []);

/**
 * inspect_studio through the guide ids: the editor answers the other ids (none: no call), the guides are read here, in
 * this answer whether or not the conversation has them; an id that names no guide is said with the names there are.
 */
export async function readWithGuides(args, call, handler, desk) {
	const asked = guideIds(args), names = asked.map(id => id.slice(6)), known = names.filter(name => Object.hasOwn(GUIDES, name)), unknown = names.filter(name => !known.includes(name));
	const rest = args.ids.filter(id => !asked.includes(id)), result = rest.length ? await handler({ ...args, ids: rest }, call) : { actions: [] };
	desk.note("inspect_studio", { ...args, ids: rest }, known);
	const answer = withGuides(result, desk.take());
	return unknown.length && isRecord(answer) ? { ...answer, guideUnknown: `No guide ${unknown.join(", ")}; the guides are ${Object.keys(GUIDES).map(name => `guide.${name}`).join(", ")}.` } : answer;
}

// conversation -> guides it holds; bounded like the sidecar's sessions (agent-routes.mjs prunes at 256)
const told = new Map(), MAX_SESSIONS = 256;
// a guide as a tool result's text holds it (pi-tools.mjs resultText and the budget's short form: JSON)
const ENCODED = Object.fromEntries(Object.entries(GUIDES).map(([name, text]) => [name, JSON.stringify(text)]));

/**
 * The guide desk of one conversation. note(name, args, read) makes the guides of that call the conversation lacks, and
 * the guides `read` names whether or not it has them, wait for an answer; take() answers { <guide>: text } for those
 * that wait and counts them as held, or null. A refused call notes and nothing takes: its guides ride on the next answer.
 */
export function guideDesk(sessionId) {
	const key = typeof sessionId === "string" && sessionId ? sessionId : null;
	let held = key ? told.get(key) : null;
	if (!held) { held = { given: new Set(), pending: new Set() }; if (key) { told.set(key, held); if (told.size > MAX_SESSIONS) told.delete(told.keys().next().value); } }
	return {
		note(name, args, read = []) {
			for (const guide of guidesOfCall(name, args)) if (!held.given.has(guide)) held.pending.add(guide);
			for (const guide of read) held.pending.add(guide);
		},
		take() {
			if (!held.pending.size) return null;
			const out = Object.fromEntries([...held.pending].map(guide => [guide, GUIDES[guide]]));
			for (const guide of held.pending) held.given.add(guide);
			held.pending.clear();
			return out;
		},
	};
}

/**
 * The guides the model's view holds, read before each of its requests (agent-runner.mjs studioView) from the tool results
 * of `messages` as sent: the desk of that conversation counts exactly those as held. A conversation without a desk (the
 * coordinator, the old engine) is left alone.
 */
export function guidesInView(sessionId, messages) {
	const held = told.get(sessionId);
	if (!held) return;
	const texts = (Array.isArray(messages) ? messages : []).filter(message => message?.role === "toolResult" && Array.isArray(message.content))
		.flatMap(message => message.content.filter(part => part?.type === "text" && typeof part.text === "string" && part.text.includes("\"guide\":{")).map(part => part.text));
	held.given = new Set(Object.keys(GUIDES).filter(name => texts.some(text => text.includes(ENCODED[name]))));
}

/** A result with the guides added under one `guide` field (a refusal has no result: its guides wait for the next answer). */
export const withGuides = (result, guides) => (guides && isRecord(result) ? { ...result, guide: { ...(isRecord(result.guide) ? result.guide : {}), ...guides } } : result);
