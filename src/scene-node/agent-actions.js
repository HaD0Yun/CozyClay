// UI-internal bulk writes (objects.replace, cast.replace, shot.set, run.*, project.*, asset.*, export.*) stay out of this table.
import { SHOT_ASPECT_RATIOS, SENSOR_FORMATS } from "../shot.js";
import { GUIDE_MODES } from "../shot-guides.js";
import { LIGHTING_PRESETS } from "../stage-lighting.js";
import { PRESETS } from "../stage-startup-defaults.js";
import { CHARACTER_KIND_IDS, POSTURES } from "../scenes.js";
import { MATERIAL_PRESETS, MATERIAL_FINISHES } from "../material-presets.js";
import { normalizeObjectColor } from "../object-colors.js";
import { descendantsOf } from "../scene-objects.js";
import { WORLD } from "../world-scale.js";

const ASPECTS = Object.keys(SHOT_ASPECT_RATIOS), SENSORS = Object.keys(SENSOR_FORMATS), FRAME_PRESETS = Object.keys(PRESETS);
const PART_MODES = ["off", "flat", "shaded"], CAMERA_MODES = ["keys", "follow", "rail"];
const OBJECT_KINDS = ["cube", "sphere", "capsule", "cylinder", "cone", "plane", "empty", "text", "effect", "point-light", "spot-light", "directional-light"];
const POS = WORLD.position, SCALE = WORLD.scale, HEX6 = /^#[0-9a-fA-F]{6}$/;

const plain = v => !!v && typeof v === "object" && !Array.isArray(v);
const fin = v => typeof v === "number" && Number.isFinite(v);
const str = (v, req = false) => typeof v === "string" && (!req || v.trim().length > 0);
const idsOf = (rows, kind) => rows.length ? rows.map(r => r.id).join(", ") : `none (no ${kind} in scene)`;
const fail = msg => { throw new Error(msg); };
const only = (o, ks, p = "") => { for (const k of Object.keys(o)) if (!ks.includes(k)) fail(`Unknown field ${p ? p + "." : ""}${k}. ${ks.length ? "Allowed: " + ks.join(", ") + "." : "This action takes no arguments."}`); };
const oneOf = (v, list, l) => { if (!list.includes(v)) fail(`Invalid ${l} ${JSON.stringify(v)}. Allowed: ${list.join(", ")}.`); };
const num = (v, a, b, l, u = "") => { if (!fin(v) || v < a || v > b) fail(`Invalid ${l}: expected number in ${a}..${b}${u ? " " + u : ""}.`); };
const int = (v, a, b, l) => { if (!Number.isInteger(v) || v < a || v > b) fail(`Invalid ${l}: expected integer in ${a}..${b}.`); };
const bool = (v, l) => { if (typeof v !== "boolean") fail(`Invalid ${l}: expected boolean.`); };
const hex = (v, l, six = false) => { if (typeof v !== "string" || (six ? !HEX6.test(v) : !normalizeObjectColor(v))) fail(`Invalid ${l}: expected ${six ? "#rrggbb" : "#rgb or #rrggbb"} hex colour.`); };
const objId = (c, id, l = "objectId") => { if (!str(id, true) || !c.objects.some(o => o.id === id)) fail(`Unknown ${l} ${JSON.stringify(id)}. Objects: ${idsOf(c.objects, "objects")}.`); };
const charId = (c, id) => { if (!str(id, true) || !c.characters.some(r => r.id === id)) fail(`Unknown characterId ${JSON.stringify(id)}. Characters: ${idsOf(c.characters, "characters")}.`); };
const shotId = (c, id) => { const s = str(id, true) && c.shots.find(r => r.id === id); if (!s) fail(`Unknown shotId ${JSON.stringify(id)}. Shots: ${idsOf(c.shots, "shots")}.`); return s; };
const keyId = (s, id) => { const ks = s.cameraKeys ?? []; if (!str(id, true) || !ks.some(k => k.id === id)) fail(`Unknown keyId ${JSON.stringify(id)} on shot ${s.id}. Keys: ${ks.length ? ks.map(k => `${k.id}@f${k.frame}`).join(", ") : "none"}.`); };
const nums = (o, specs, p) => { for (const [k, a, b, u] of specs) if (o[k] !== undefined) num(o[k], a, b, `${p}.${k}`, u); };

function checkPlacement(p, l = "placement") {
	if (!plain(p)) fail(`Invalid ${l}: expected object {x?, y?, z?, rot?}.`);
	only(p, ["x", "y", "z", "rot"], l);
	nums(p, [["x", -POS, POS, "m"], ["y", 0, POS, "m"], ["z", -POS, POS, "m"], ["rot", -360, 360, "deg"]], l);
}
function checkRange(r, max, l = "range") {
	if (!plain(r)) fail(`Invalid ${l}: expected {startFrame, endFrameExclusive}.`);
	only(r, ["startFrame", "endFrameExclusive"], l);
	int(r.startFrame, 0, max - 1, `${l}.startFrame`);
	int(r.endFrameExclusive, r.startFrame + 1, max, `${l}.endFrameExclusive`);
}
function checkChar(o, c, l) {
	only(o, ["id", "model", "posture", "x", "y", "z", "rot", "scale", "tint", "subject", "hidden", "parent"], l);
	if (o.id !== undefined && !str(o.id, true)) fail(`Invalid ${l}.id: expected non-empty string.`);
	if (o.model !== undefined) oneOf(o.model, CHARACTER_KIND_IDS, `${l}.model`);
	if (o.posture !== undefined) oneOf(o.posture, POSTURES, `${l}.posture`);
	nums(o, [["x", -POS, POS, "m"], ["y", 0, POS, "m"], ["z", -POS, POS, "m"], ["rot", -360, 360, "deg"], ["scale", 0.2, 3]], l);
	if (o.tint !== undefined && o.tint !== null) hex(o.tint, `${l}.tint`, true);
	if (o.subject !== undefined && typeof o.subject !== "string") fail(`Invalid ${l}.subject: expected string.`);
	if (o.hidden !== undefined) bool(o.hidden, `${l}.hidden`);
	if (o.parent !== undefined && o.parent !== null) objId(c, o.parent, `${l}.parent`);
}
function checkObjPatch(p) {
	if (!plain(p) || !Object.keys(p).length) fail("Invalid patch: expected non-empty object.");
	only(p, ["x", "y", "z", "rot", "rotX", "rotZ", "scaleX", "scaleY", "scaleZ", "name", "color", "hidden", "opacity", "material", "finish", "path", "glow", "light", "text", "effect", "grasp", "recipe", "clay", "height", "width", "aspect", "stretch"], "patch");
	nums(p, [["x", -POS, POS, "m"], ["y", 0, POS, "m"], ["z", -POS, POS, "m"], ["rot", -360, 360, "deg"], ["rotX", -360, 360, "deg"], ["rotZ", -360, 360, "deg"], ["scaleX", 0.01, SCALE], ["scaleY", 0.01, SCALE], ["scaleZ", 0.01, SCALE], ["opacity", 0.05, 1]], "patch");
	if (p.name !== undefined && !str(p.name, true)) fail("Invalid patch.name: expected non-empty string.");
	if (p.color !== undefined) hex(p.color, "patch.color");
	if (p.hidden !== undefined) bool(p.hidden, "patch.hidden");
	if (p.material !== undefined && p.material !== null) oneOf(p.material, MATERIAL_PRESETS, "patch.material");
	if (p.finish !== undefined && p.finish !== null) oneOf(p.finish, MATERIAL_FINISHES, "patch.finish");
	if (p.clay !== undefined) bool(p.clay, "patch.clay");
	for (const k of ["light", "text", "effect"]) if (p[k] !== undefined && !plain(p[k])) fail(`Invalid patch.${k}: expected object.`);
	for (const k of ["glow", "path", "grasp"]) if (p[k] !== undefined && p[k] !== null && !plain(p[k])) fail(`Invalid patch.${k}: expected object or null.`);
}
function checkKeys(ks, s) {
	if (!Array.isArray(ks) || !ks.length) fail("Invalid keys: expected non-empty array of {frame, framing, ease?}.");
	for (let i = 0; i < ks.length; i++) {
		const k = ks[i], f = k?.framing;
		if (!plain(k)) fail(`Invalid keys[${i}]: expected object.`);
		int(k.frame, s.startFrame, s.endFrame, `keys[${i}].frame`);
		if (!plain(f) || !plain(f.pos) || !fin(f.pos.x) || !fin(f.pos.y) || !fin(f.pos.z) || !fin(f.yaw) || !fin(f.pitch) || !fin(f.fovDeg) || f.fovDeg < 5 || f.fovDeg > 120) {
			fail(`Invalid keys[${i}].framing: expected {pos:{x,y,z}, yaw, pitch, fovDeg:5..120, rollDeg?}.`);
		}
		if (f.rollDeg !== undefined && !fin(f.rollDeg)) fail(`Invalid keys[${i}].framing.rollDeg: expected finite number.`);
	}
}
function checkLighting(l) {
	if (!plain(l) || !Object.keys(l).length) fail("Invalid lighting: expected non-empty object.");
	only(l, ["sky", "skyTop", "ambient", "hemiSky", "hemiGround", "fill", "fog", "exposure", "shadowSoftness", "envLight", "ao", "hdr", "hdrRotation", "hdrIntensity", "hdrBackground"], "lighting");
	for (const k of ["sky", "skyTop"]) if (l[k] !== undefined && l[k] !== null) hex(l[k], `lighting.${k}`, true);
	for (const k of ["hemiSky", "hemiGround"]) if (l[k] !== undefined) hex(l[k], `lighting.${k}`, true);
	nums(l, [["ambient", 0, 3], ["fill", 0, 3], ["fog", 0, 1], ["exposure", 0.2, 3], ["shadowSoftness", 0, 1], ["envLight", 0, 2], ["ao", 0, 1], ["hdrRotation", -180, 180], ["hdrIntensity", 0, 4]], "lighting");
	if (l.hdr !== undefined && l.hdr !== null && !str(l.hdr, true)) fail("Invalid lighting.hdr: expected non-empty string or null.");
	if (l.hdrBackground !== undefined) bool(l.hdrBackground, "lighting.hdrBackground");
}

const sp = (args, summary, check) => Object.freeze({ args, summary, check });
const noArgs = summary => sp("{}", summary, a => only(a, []));
const oneShot = summary => sp("{shotId}", summary, (a, c) => { only(a, ["shotId"]); shotId(c, a.shotId); });
const oneObj = summary => sp("{objectId}", summary, (a, c) => { only(a, ["objectId"]); objId(c, a.objectId); });
const oneChar = summary => sp("{characterId}", summary, (a, c) => { only(a, ["characterId"]); charId(c, a.characterId); });
const oneBool = (field, summary) => sp(`{${field}: boolean}`, summary, a => { only(a, [field]); bool(a[field], field); });

const AGENT_ACTIONS = Object.freeze({
	"undo": noArgs("Undo the last scene edit."),
	"redo": noArgs("Redo the last undone scene edit."),
	"scene.select": sp("{sceneId}", "Show another scene of the open project. The IDs are under scenes in scene_status.", (a, c) => {
		only(a, ["sceneId"]);
		if (!c.scenes.some(row => row.id === a.sceneId)) fail(`Unknown sceneId ${JSON.stringify(a.sceneId)}. Scenes: ${idsOf(c.scenes, "scenes")}.`);
	}),
	"playhead": sp("{frame: int 0..frames-1}", "Move the timeline playhead to a frame.", (a, c) => { only(a, ["frame"]); int(a.frame, 0, c.frames - 1, "frame"); }),
	"view.select": oneShot("Select a shot on the timeline."),
	"view.setGuideMode": sp(`{mode: ${GUIDE_MODES.join("|")}}`, "Set shot frame composition guide overlay.", a => { only(a, ["mode"]); oneOf(a.mode, GUIDE_MODES, "mode"); }),
	"view.setPartColours": sp(`{mode: ${PART_MODES.join("|")}}`, "Set body-part colour overlay on rigged figures.", a => { only(a, ["mode"]); oneOf(a.mode, PART_MODES, "mode"); }),
	"view.setInset": oneBool("collapsed", "Collapse or expand the inset viewport."),
	"view.setGridView": oneBool("enabled", "Toggle the Reference Grid (hides the lit stage floor when on)."),
	"view.setAutoColor": oneBool("enabled", "Toggle flat Auto Color on scene objects."),
	"view.setLookThrough": oneBool("enabled", "Toggle looking through the shot camera."),

	"shot.reset": noArgs("Restore the module's own cuts and camera."),
	"shot.create": sp("{range?: {startFrame: int, endFrameExclusive: int}}", "Create a shot in free frames (at playhead if range omitted).", (a, c) => { only(a, ["range"]); if (a.range !== undefined) checkRange(a.range, c.frames); }),
	"shot.remove": oneShot("Delete a shot."),
	"shot.rename": sp("{shotId, name: string}", "Rename a shot.", (a, c) => { only(a, ["shotId", "name"]); shotId(c, a.shotId); if (!str(a.name, true)) fail("Invalid name: expected non-empty string."); }),
	"shot.setRange": sp("{shotId, range: {startFrame: int, endFrameExclusive: int}}", "Resize a shot's frame range.", (a, c) => { only(a, ["shotId", "range"]); shotId(c, a.shotId); checkRange(a.range, c.frames); }),
	"shot.reorder": sp("{shotId, startFrame: int 0..frames-1}", "Move a shot to a new start frame keeping its length.", (a, c) => { only(a, ["shotId", "startFrame"]); shotId(c, a.shotId); int(a.startFrame, 0, c.frames - 1, "startFrame"); }),
	"shot.split": oneShot("Split a shot at the current playhead frame."),
	"shot.duplicate": oneShot("Duplicate a shot into the next free interval."),
	"shot.setTimeline": sp("{frameCount: int 24..28800}", "Set timeline length in 24 fps frames.", a => { only(a, ["frameCount"]); int(a.frameCount, 24, 28800, "frameCount"); }),
	"shot.setLens": sp("{fovDeg: number 5..120 deg}", "Set vertical field of view in degrees on the active shot.", a => { only(a, ["fovDeg"]); num(a.fovDeg, 5, 120, "fovDeg", "deg"); }),
	"shot.frame": sp(`{preset: ${FRAME_PRESETS.join("|")}}`, "Apply a shot camera framing preset.", a => { only(a, ["preset"]); oneOf(a.preset, FRAME_PRESETS, "preset"); }),
	"shot.addKey": sp("{shotId, frame: int (within shot)}", "Record current shot camera framing at a frame.", (a, c) => { only(a, ["shotId", "frame"]); const s = shotId(c, a.shotId); int(a.frame, s.startFrame, s.endFrame, "frame"); }),
	"shot.setFraming": oneShot("Write current shot camera framing onto the shot."),
	"shot.captureCamera": oneShot("Capture current shot camera into rail head, follow, or keys."),
	"shot.moveKey": sp("{shotId, keyId, frame: int (within shot)}", "Move a camera keyframe inside its shot.", (a, c) => { only(a, ["shotId", "keyId", "frame"]); const s = shotId(c, a.shotId); keyId(s, a.keyId); int(a.frame, s.startFrame, s.endFrame, "frame"); }),
	"shot.removeKey": sp("{shotId, keyId}", "Remove a camera keyframe from a shot.", (a, c) => { only(a, ["shotId", "keyId"]); keyId(shotId(c, a.shotId), a.keyId); }),
	"shot.recordKeys": sp("{shotId, keys: [{frame, framing:{pos:{x,y,z},yaw,pitch,fovDeg,rollDeg?}, ease?}]}", "Replace a shot's camera keys with recorded framings.", (a, c) => { only(a, ["shotId", "keys"]); checkKeys(a.keys, shotId(c, a.shotId)); }),
	"shot.setCamera": sp(`{shotId, patch: {mode?: ${CAMERA_MODES.join("|")}, followCam?, railFollow?, craneHeight?, dollyTiming?, aim?, head?, focalMm?, rollDeg?}}`, "Update camera block settings on a shot.", (a, c) => {
		only(a, ["shotId", "patch"]); shotId(c, a.shotId);
		if (!plain(a.patch) || !Object.keys(a.patch).length) fail("Invalid patch: expected non-empty object.");
		only(a.patch, ["mode", "followCam", "railFollow", "craneHeight", "dollyTiming", "aim", "head", "focalMm", "rollDeg", "aimTake"], "patch");
		if (a.patch.mode !== undefined) oneOf(a.patch.mode, CAMERA_MODES, "patch.mode");
		if (a.patch.focalMm !== undefined && a.patch.focalMm !== null) num(a.patch.focalMm, 4, 600, "patch.focalMm", "mm");
		if (a.patch.rollDeg !== undefined) num(a.patch.rollDeg, -180, 180, "patch.rollDeg", "deg");
	}),
	"shot.setCameraRail": sp("{shotId, points: [{x, z}] (>=2 m), aim?: {ids?, height?}|{point:{x,y,z}}|null}", "Draw a camera rail path through 2+ world XZ points.", (a, c) => {
		only(a, ["shotId", "points", "aim"]); shotId(c, a.shotId);
		if (!Array.isArray(a.points) || a.points.length < 2 || !a.points.every(p => plain(p) && fin(p.x) && fin(p.z))) fail("Invalid points: expected array of at least 2 {x, z} points in metres.");
		if (a.aim !== undefined && a.aim !== null && !plain(a.aim)) fail("Invalid aim: expected object or null.");
	}),
	"shot.clearCameraRail": oneShot("Remove the camera rail from a shot."),
	"shot.setOptics": sp("{shotId, optics: {shiftX?: -0.5..0.5, shiftY?: -0.5..0.5, focusTargetId?: string|null}|null}", "Set or clear lens shift and focus target on a shot.", (a, c) => {
		only(a, ["shotId", "optics"]); shotId(c, a.shotId);
		if (a.optics === null) return;
		if (!plain(a.optics)) fail("Invalid optics: expected object or null.");
		only(a.optics, ["shiftX", "shiftY", "focusTargetId"], "optics"); nums(a.optics, [["shiftX", -0.5, 0.5], ["shiftY", -0.5, 0.5]], "optics");
		if (a.optics.focusTargetId !== undefined && a.optics.focusTargetId !== null && !str(a.optics.focusTargetId, true)) fail("Invalid optics.focusTargetId: expected non-empty string or null.");
	}),
	"shot.setReview": sp("{shotId, review: {burnIn?: boolean, comments?: [], annotations?: []}|null}", "Set or clear per-shot review burn-in, comments, and annotations.", (a, c) => {
		only(a, ["shotId", "review"]); shotId(c, a.shotId);
		if (a.review === null) return;
		if (!plain(a.review)) fail("Invalid review: expected object or null.");
		only(a.review, ["burnIn", "comments", "annotations"], "review");
		if (a.review.burnIn !== undefined) bool(a.review.burnIn, "review.burnIn");
		if (a.review.comments !== undefined && !Array.isArray(a.review.comments)) fail("Invalid review.comments: expected array.");
		if (a.review.annotations !== undefined && !Array.isArray(a.review.annotations)) fail("Invalid review.annotations: expected array.");
	}),

	"object.reset": sp("{id?: moduleObjectId}", "Restore one or all module objects to the module's state.", (a, c) => {
		only(a, ["id"]);
		if (a.id !== undefined && (!str(a.id, true) || !c.moduleObjects.some(o => o.id === a.id || o.name === a.id))) fail(`Unknown module object id ${JSON.stringify(a.id)}. Module objects: ${idsOf(c.moduleObjects, "module objects")}.`);
	}),
	"object.add": sp(`{kind: ${OBJECT_KINDS.join("|")}, placement?: {x?,y?,z?,rot?}, text?: {value?,size?,depth?,align?}}`, "Add a catalogue object, empty, text, light, or effect.", a => {
		only(a, ["kind", "placement", "text"]); oneOf(a.kind, OBJECT_KINDS, "kind");
		if (a.placement !== undefined) checkPlacement(a.placement);
		if (a.text !== undefined && !plain(a.text)) fail("Invalid text: expected object.");
	}),
	"object.sculpt": sp("{recipe: {version?: 1, parts: [...]}, name?: string, placement?: {x?,y?,z?,rot?}}", "Create a sculpt object from a parts recipe.", a => {
		only(a, ["recipe", "name", "placement"]);
		if (!plain(a.recipe)) fail("Invalid recipe: expected object {version?: 1, parts: [...]}.");
		if (a.name !== undefined && typeof a.name !== "string") fail("Invalid name: expected string.");
		if (a.placement !== undefined) checkPlacement(a.placement);
	}),
	"object.update": sp("{id, patch: {x?,y?,z? (m), rot?,rotX?,rotZ? (deg), scaleX?,scaleY?,scaleZ?, name?, color? (#rrggbb), hidden?, opacity?, material?, finish?, light?, glow?, text?, effect?, path?, grasp?}}", "Update transform, look, or fields of an object.", (a, c) => { only(a, ["id", "patch"]); objId(c, a.id, "id"); checkObjPatch(a.patch); }),
	"object.duplicate": oneObj("Duplicate an object (+0.5 m on X)."),
	"object.remove": oneObj("Remove an object from the scene."),
	"object.group": sp("{children: objectId[], parent: objectId}", "Parent objects under another object (no cycles).", (a, c) => {
		only(a, ["children", "parent"]); objId(c, a.parent, "parent");
		if (!Array.isArray(a.children) || !a.children.length) fail("Invalid children: expected non-empty array of object IDs.");
		for (const id of a.children) { objId(c, id, "children[]"); if (id === a.parent || descendantsOf(c.objects, id).some(d => d.id === a.parent)) fail(`Cannot parent ${JSON.stringify(id)} under ${JSON.stringify(a.parent)} (cycle).`); }
	}),
	"object.ungroup": sp("{children: objectId[]}", "Unparent objects back to world space.", (a, c) => {
		only(a, ["children"]);
		if (!Array.isArray(a.children) || !a.children.length) fail("Invalid children: expected non-empty array of object IDs.");
		for (const id of a.children) objId(c, id, "children[]");
	}),
	"object.detach": oneObj("Detach an object from a character bone or root."),

	"character.add": sp(`{character?: {id?, model?: ${CHARACTER_KIND_IDS.join("|")}, posture?: ${POSTURES.join("|")}, x?,y?,z? (m), rot? (deg), scale? (0.2..3), tint? (#rrggbb), subject?, hidden?, parent?}}`, "Add a character figure to the stage.", (a, c) => { only(a, ["character"]); if (a.character !== undefined) { if (!plain(a.character)) fail("Invalid character: expected object."); checkChar(a.character, c, "character"); } }),
	"character.update": sp("{characterId, patch: {x?,y?,z?,rot?,scale?,posture?,tint?,subject?,hidden?,parent?,model?}}", "Update a character's transform, appearance, visibility, or name.", (a, c) => { only(a, ["characterId", "patch"]); charId(c, a.characterId); if (!plain(a.patch) || !Object.keys(a.patch).length) fail("Invalid patch: expected non-empty object."); checkChar(a.patch, c, "patch"); }),
	"character.remove": oneChar("Remove a character from the stage."),
	"character.setPose": sp("{characterId, pose?: object, clearMotion?: boolean}", "Set a character's base pose and optionally clear IK keys.", (a, c) => { only(a, ["characterId", "pose", "clearMotion"]); charId(c, a.characterId); if (a.pose !== undefined && !plain(a.pose)) fail("Invalid pose: expected pose object."); if (a.clearMotion !== undefined) bool(a.clearMotion, "clearMotion"); }),
	"ik.setKey": sp("{characterId, frame: int 0..frames-1, tracks: object}", "Set or merge IK/placement tracks at a frame on a character.", (a, c) => { only(a, ["characterId", "frame", "tracks"]); charId(c, a.characterId); int(a.frame, 0, c.frames - 1, "frame"); if (!plain(a.tracks) || !Object.keys(a.tracks).length) fail("Invalid tracks: expected non-empty object."); }),
	"ik.moveKey": sp("{characterId, from: int, to: int 0..frames-1}", "Move a character's IK keyframe to another frame.", (a, c) => { only(a, ["characterId", "from", "to"]); charId(c, a.characterId); int(a.from, 0, c.frames - 1, "from"); int(a.to, 0, c.frames - 1, "to"); }),
	"ik.removeKey": sp("{characterId, frame: int 0..frames-1}", "Remove a character's IK keyframe at a frame.", (a, c) => { only(a, ["characterId", "frame"]); charId(c, a.characterId); int(a.frame, 0, c.frames - 1, "frame"); }),
	"character.clearIkKeys": oneChar("Clear all IK keyframes on a character."),
	"character.addWaypoint": sp("{characterId, frame: int 0..frames-1, x: num (m), z: num (m), rot?: num (deg)}", "Pin a character's floor position at a frame to animate a route.", (a, c) => { only(a, ["characterId", "frame", "x", "z", "rot"]); charId(c, a.characterId); int(a.frame, 0, c.frames - 1, "frame"); num(a.x, -POS, POS, "x", "m"); num(a.z, -POS, POS, "z", "m"); if (a.rot !== undefined) num(a.rot, -360, 360, "rot", "deg"); }),
	"character.moveWaypoint": sp("{characterId, from: int, to?: int 0..frames-1, x?: num (m), z?: num (m), rot?: num (deg)}", "Move or edit an existing character route waypoint.", (a, c) => { only(a, ["characterId", "from", "to", "x", "z", "rot"]); charId(c, a.characterId); int(a.from, 0, c.frames - 1, "from"); if (a.to !== undefined) int(a.to, 0, c.frames - 1, "to"); nums(a, [["x", -POS, POS, "m"], ["z", -POS, POS, "m"], ["rot", -360, 360, "deg"]], "waypoint"); if (a.to === undefined && a.x === undefined && a.z === undefined && a.rot === undefined) fail("Supply at least one of to, x, z, or rot."); }),
	"character.removeWaypoint": sp("{characterId, frame: int 0..frames-1}", "Remove a character route waypoint at a frame.", (a, c) => { only(a, ["characterId", "frame"]); charId(c, a.characterId); int(a.frame, 0, c.frames - 1, "frame"); }),
	"character.clearWaypoints": oneChar("Clear all route waypoints on a character."),

	"stage.setFilmback": sp(`{shotAspect?: ${ASPECTS.join("|")}, sensorId?: ${SENSORS.join("|")}}`, "Set output aspect ratio and/or camera sensor.", a => {
		only(a, ["shotAspect", "sensorId"]);
		if (a.shotAspect === undefined && a.sensorId === undefined) fail("Supply shotAspect and/or sensorId.");
		if (a.shotAspect !== undefined) oneOf(a.shotAspect, ASPECTS, "shotAspect");
		if (a.sensorId !== undefined) oneOf(a.sensorId, SENSORS, "sensorId");
	}),
	"stage.setStyle": sp("{style: string}", "Set stage style description.", a => { only(a, ["style"]); if (typeof a.style !== "string") fail("Invalid style: expected string."); }),
	"stage.setEnvironment": sp("{environment?: string, floor?: boolean, hasEnvSheet?: boolean}", "Set stage environment text or toggle the lit stage floor.", a => {
		only(a, ["environment", "floor", "hasEnvSheet"]);
		if (!Object.keys(a).length) fail("Supply at least one of environment, floor, or hasEnvSheet.");
		if (a.environment !== undefined && typeof a.environment !== "string") fail("Invalid environment: expected string.");
		if (a.floor !== undefined) bool(a.floor, "floor");
		if (a.hasEnvSheet !== undefined) bool(a.hasEnvSheet, "hasEnvSheet");
	}),
	"stage.applyLighting": sp(`{preset: ${LIGHTING_PRESETS.join("|")}, keep?: string[]}`, "Apply a stage lighting preset (non-module scenes only).", a => {
		only(a, ["preset", "keep"]); oneOf(a.preset, LIGHTING_PRESETS, "preset");
		if (a.keep !== undefined && (!Array.isArray(a.keep) || !a.keep.every(k => typeof k === "string"))) fail("Invalid keep: expected string array.");
	}),
	"stage.setKeyLight": sp("{keyLight: {x?:-30..30, y?:0.5..30, z?:-30..30 (m), intensity?:0..4, warmth?:0..1, color?:#rrggbb|null}}", "Update stage key light (non-module scenes only).", a => {
		only(a, ["keyLight"]);
		if (!plain(a.keyLight) || !Object.keys(a.keyLight).length) fail("Invalid keyLight: expected non-empty object.");
		only(a.keyLight, ["x", "y", "z", "intensity", "warmth", "color"], "keyLight");
		nums(a.keyLight, [["x", -30, 30, "m"], ["y", 0.5, 30, "m"], ["z", -30, 30, "m"], ["intensity", 0, 4], ["warmth", 0, 1]], "keyLight");
		if (a.keyLight.color !== undefined && a.keyLight.color !== null) hex(a.keyLight.color, "keyLight.color", true);
	}),
	"stage.set": sp("{lighting: {sky?,skyTop?,ambient?:0..3,hemiSky?,hemiGround?,fill?:0..3,fog?:0..1,exposure?:0.2..3,shadowSoftness?:0..1,envLight?:0..2,ao?:0..1,hdr?,hdrRotation?:-180..180,hdrIntensity?:0..4,hdrBackground?}}", "Update stage lighting fields (non-module scenes only).", a => { only(a, ["lighting"]); checkLighting(a.lighting); }),

	"pencil.add": sp("{points: [x,y,z][] (>=2 m), color?: #rrggbb}", "Draw a 3D pencil stroke in world metres.", a => {
		only(a, ["points", "color"]);
		if (!Array.isArray(a.points) || a.points.length < 2 || !a.points.every(p => Array.isArray(p) && p.length === 3 && p.every(fin))) fail("Invalid points: expected array of at least 2 [x, y, z] points in metres.");
		if (a.color !== undefined) hex(a.color, "color");
	}),
	"pencil.undo": noArgs("Remove the last 3D pencil stroke."),
	"pencil.clear": noArgs("Clear all 3D pencil strokes in the scene."),
});

const AGENT_ACTION_NAMES = Object.freeze(Object.keys(AGENT_ACTIONS).sort());
const ACTION_TABLE = Object.freeze(Object.fromEntries(AGENT_ACTION_NAMES.map(name => [name, Object.freeze({ args: AGENT_ACTIONS[name].args, summary: AGENT_ACTIONS[name].summary })])));
export const actionTable = () => ACTION_TABLE;

export function validateAgentStep(action, args, context, note = "") {
	const entry = AGENT_ACTIONS[action];
	if (!entry) fail(`no such action.${note} Actions: ${AGENT_ACTION_NAMES.join(", ")}`);
	if (!plain(args)) fail("Invalid args: expected an object." + note);
	try { entry.check(args, context); }
	catch (error) { fail(error.message + note); }
}
