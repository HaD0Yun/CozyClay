import { randomUUID } from "node:crypto";
import { commitScene, openScene, readScene } from "./file.mjs";
import { readExcerpt } from "./changes.mjs";
import { compactSceneQuery } from "./protocol.mjs";

const revision = { type: "string", pattern: "^[a-f0-9]{64}$", description: "Exact revision from the previous read, status or edit." };
const receipt = { type: "string", pattern: "^[0-9a-f-]{36}$", description: "Read-your-write receipt from a connected status or edit. It is valid only while the source revision is unchanged." };
const text = { type: "string" };
const find = { ...text, minLength: 1 };
const retry = { ...text, pattern: "^[a-f0-9]{12}$", description: "Only after a failed batch returns a retry code. Send it with just the corrected entries, in the indicated order." };
const frame = { type: "integer", minimum: 0, maximum: 28799 };
const reference = { type: "string", minLength: 1, maxLength: 256, description: "Instead of a frame, the reference picture the user gave: \"environment\" for the place, or a character's ID. scene_status marks them." };
const inspect = { type: "array", items: { ...find, maxLength: 256 }, minItems: 1, maxItems: 8,
	description: "Root names or editor IDs. Append /childName or /0 for a part. Get world bounds and normalized screen centers (top left 0,0) at each frame. Measures bounds, not occlusion." };
const frames = { type: "array", items: frame, minItems: 1, maxItems: 8, description: "Optional zero-based 24 fps frames in row-major order, returned as one JPEG." };
const steps = { type: "array", minItems: 1, maxItems: 32, items: { type: "object", required: ["action"], additionalProperties: false,
	properties: { action: find, args: { type: "object", additionalProperties: true, description: "The action's own fields." } } } };
const edits = {
	type: "array", minItems: 1, maxItems: 64,
	items: { anyOf: [
		{ type: "array", items: text, minItems: 2, maxItems: 2, description: "[unique exact find, replacement]" },
		{ type: "object", properties: { find, replace: text }, required: ["find", "replace"], additionalProperties: false },
	] },
};
const spec = (name, description, properties = {}, required = Object.keys(properties)) => ({
	name: "scene_" + name, description, inputSchema: { type: "object", properties, required, additionalProperties: false },
	annotations: { readOnlyHint: !["edit", "write", "control", "export"].includes(name), openWorldHint: false },
});
export const shading = "Optional: studio(intensity) reflections, sky(horizon,zenith,ground) gradient, shadows(directionalLight,casters,receivers), contactShadow(parent,rx,rz,opacity). material(color,{grain,grainScale,mottle,...opts}) relief 0..1, frequency or [x,y,z], second pigment. Use soft:true only for translucent effects like dust. Omit soft on solids.";
export const draft = "Use native Three.js. Anchor the action at the requested frames. Derive interacting parts from shared points so they meet exactly. Model the subject's construction and fine details. Repeat parts with variation. Light for texture, reflections, depth and grounding. export default ({THREE:T,scene,group,mesh,rand})=>{...;return {cuts:[0,...],frame(f){...},shot(f,i,u){return [x,y,z,tx,ty,tz,fov,roll]}}}. 24 fps, 240 frames by default. Independent shot, cuts start at listed frames, i from 0, u=0..1, vertical fov degrees, roll radians. Automatic rails. group({id,name},parent=scene,x,y,z) or group(name), mesh(parent,geometry,material,x,y,z,sx,sy,sz), rand() seeded at build. People and creatures: person({id,name,height},parent,x,y,z) returns empty groups at the joints {root,hips,spine,chest,neck,head,leftUpperArm,leftForearm,leftHand,leftThigh,leftShin,leftFoot,right...}, facing +Z, arms down. Hang meshes in each, down to the next joint, and animate by rotating the groups: the user can then pose the body by its joints. Name the joints of your own rigs the same way. Optional: span(mesh,a,b) fits Y ends to points. track(f,[[frame,value],...]) smooth scalar/vector keys. tube(points,radiusOrFn) and surface(cols,rows,(u,v)=>[x,y,z]) return geometry with update(points or fn). orbit(center,[w,h,d],yaw,pitch,fov=35) fits bounds from +Z, yaw and pitch radians.";
export const tools = [
	spec("read", "Read the full module and revision (call with {} for the whole file). Optionally supply a literal find to return matching excerpts with context lines (default 2).",
		{ find, context: { type: "integer", minimum: 0, maximum: 40 } }, []),
	spec("edit", "Check contact and timing first. Keep all key action in shot through the ending. Then refine the most visible detail or light. Use short edits:[[uniqueExactText,replacement],...] on disjoint named anchors. On retry send just corrections and retry code. Also accepts {find,replace} entries or a single find and replace.",
		{ revision, find, replace: text, edits, retry, frames, inspect }, ["revision"]),
	spec("write", "Replace trusted preview JS. " + draft + " Keep scene id and root.userData.cozyId stable through renames. Or return {id,title,scene,camera,frames,fps,cuts,frame(f),cameraFrame(f,cut)}. Optional renderer, label, geometry(key,factory). " + shading,
		{ revision, source: find, frames, inspect }, ["revision", "source"]),
	spec("status", "Get scene revision, objects, camera cuts (byHand: made or changed in the editor, not by the module), environment description, style, environmentReference flag when set, the joints of bodies the user can pose and the frames of their pose keys, 3D pencil strokes (world-space [x,y,z] points in metres, as drawn; `on` is the object a stroke moves with), and errors. With inspect, measure just those roots at frames or the playhead without rendering images. Open the URL when disconnected. Pass a receipt from a connected status or edit to read that exact successful state without another editor round trip.", { frames, inspect, receipt }, []),
	spec("control", "Use the editor's own controls on what the user sees and edits by hand, in order (each step is undoable). Common actions: shot.reset, shot.create, shot.rename, shot.setRange, shot.remove, shot.setCameraRail, object.reset, object.update, object.add, character.add, stage.setFilmback, playhead, view.select, undo, redo. Call with {} to get the full action table with argument shapes, units, limits, and meanings. IDs come from scene_status. What the scene itself should be belongs in the module, with scene_edit.",
		{ steps }, []),
	spec("export", "Export the scene through its shot camera as an MP4 video, the whole length or one shot. Takes about as long as the film plays.",
		{ shotId: find, height: { type: "integer", minimum: 240, maximum: 2160, description: "Lines of the picture, 720 by default." } }, []),
	spec("capture", "Shot JPEG at frame or contact sheet of frames (defaults to the playhead, does not move it), or a reference picture the user gave.", { frame, frames, inspect, reference }, []),
];

function expected(field) {
	if (field.type === "array") return field.minItems + " to " + field.maxItems + " entries";
	if (field.type === "integer") return "a whole number from " + field.minimum + " to " + field.maximum;
	return field.pattern ? "text matching " + field.pattern : "text" + (field.maxLength ? " of up to " + field.maxLength + " characters" : "");
}

function validate(field, value, key = "arguments") {
	if (field.anyOf) {
		const type = Array.isArray(value) ? "array" : "object";
		field = field.anyOf.find(option => option.type === type);
	}
	if (field.type === "object") {
		if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error("Expected an object: " + key);
		if (field.additionalProperties) return;
		for (const name of Object.keys(value)) {
			if (!Object.hasOwn(field.properties, name)) throw new Error("Unknown argument: " + name);
			validate(field.properties[name], value[name], name);
		}
		for (const name of field.required) if (!Object.hasOwn(value, name)) throw new Error("Missing argument: " + name);
		return;
	} else if (field.type === "array") {
		if (Array.isArray(value) && value.length >= field.minItems && value.length <= field.maxItems) {
			for (const entry of value) validate(field.items, entry, key);
			return;
		}
	} else if (field.type === "integer") {
		if (Number.isInteger(value) && value >= field.minimum && value <= field.maximum) return;
	} else if (typeof value === "string" && value.length >= (field.minLength ?? 0) && value.length <= (field.maxLength ?? Infinity)
		&& (!field.pattern || new RegExp(field.pattern).test(value))) return;
	throw new Error("Invalid argument: " + key + ". Expected " + expected(field) + (Array.isArray(value) ? ", got " + value.length : "") + ".");
}

// What a change is reviewed with must not cost the change: a list over the limit is cut, and the rest is named.
function cutReview(args) {
	const kept = { ...args }, leftOut = {};
	for (const [key, { maxItems }] of Object.entries({ frames, inspect })) {
		if (!Array.isArray(args[key]) || args[key].length <= maxItems) continue;
		kept[key] = args[key].slice(0, maxItems);
		leftOut[key] = args[key].slice(maxItems);
	}
	return { kept, leftOut };
}

function sceneExcerpt(source, at) {
	if (!Array.isArray(at) || at.length !== 2 || !at.every(n => Number.isSafeInteger(n) && n > 0)) return "";
	const [line, column] = at;
	let row = 1;
	// JavaScript reports 1-based UTF-16 columns. Consume CRLF as one newline.
	for (const match of source.matchAll(/[^\r\n\u2028\u2029]*(?:\r\n|[\r\n\u2028\u2029]|$)/gu)) {
		if (row++ !== line) continue;
		const text = match[0].trimEnd();
		if (column > text.length + 1) return "";
		const part = text.slice(Math.max(0, column - 57), column + 99);
		return " Scene " + line + ":" + column + " near " + JSON.stringify(part);
	}
	return "";
}

const EXPORT_TIMEOUT_MS = 15 * 60_000;
const MAX_RECEIPTS = 32;

function sessionOf(options) {
	return options.session && options.session.receipts instanceof Map ? options.session : null;
}

function rememberReceipt(options, status) {
	const session = sessionOf(options);
	if (!session || !status || status.connected !== true || status.pending || status.rejected || status.superseded || typeof status.revision !== "string") return null;
	let current;
	try { current = readScene(options.file); }
	catch { return null; }
	if (current.revision !== status.revision) return null;
	const copy = structuredClone(status);
	delete copy.image;
	delete copy.receipt;
	const token = randomUUID();
	session.receipts.set(token, { scope: current.scope, revision: status.revision, stateRevision: status.stateRevision, status: copy });
	while (session.receipts.size > MAX_RECEIPTS) session.receipts.delete(session.receipts.keys().next().value);
	session.latestReceipt = token;
	return token;
}

function readReceipt(options, args) {
	if (args.receipt === undefined) return null;
	if (args.frames !== undefined || args.inspect !== undefined) throw new Error("A scene receipt returns its saved state only. Omit receipt to measure or capture.");
	const session = sessionOf(options), entry = session?.receipts.get(args.receipt);
	if (!entry) throw new Error("Unknown or expired scene receipt. Call scene_status again.");
	const current = openScene(options.file);
	if (current.scope !== entry.scope || current.revision !== entry.revision) {
		session.receipts.delete(args.receipt);
		throw new Error("Stale scene receipt. Call scene_status without receipt.");
	}
	return { ...structuredClone(entry.status), receipt: args.receipt, fromReceipt: true };
}

export async function query(options, action, args) {
	const { file, port: initialPort, hostSecret, openPreview } = options;
	let port = initialPort;
	const { scope, revision, source } = readScene(file);
	if (openPreview) port = await openPreview();
	const base = "http://127.0.0.1:" + port + "/scene/";
	let reply;
	try {
		reply = await fetch(base + "query", {
			method: "POST", headers: { "Content-Type": "application/json", ...(hostSecret && { "x-cozyclay-host": hostSecret }) },
			signal: AbortSignal.timeout(action === "export" ? EXPORT_TIMEOUT_MS : 12000), redirect: "error",
			body: JSON.stringify(compactSceneQuery({ scope, revision, action, frame: args.frame, frames: args.frames, inspect: args.inspect,
				steps: args.steps, shotId: args.shotId, height: args.height, reference: args.reference,
				...(action === "control" && options.session?.stateRevision !== undefined
					? { stateRevision: options.session.stateRevision } : {}) })),
		});
	} catch (error) {
		if (error.cause?.code === "ECONNREFUSED" && (action === "status" || action === "measure")) {
			return { connected: false, serving: false, revision, url: base };
		}
		throw new Error("Scene editor unavailable. Start the preview and open " + base, { cause: error });
	}
	if (reply.status === 403) throw new Error("Scene preview requires host authorization.");
	const result = await reply.json();
	if (!reply.ok) throw new Error(result.error || "Preview request failed.");
	if (result.revision === revision && result.sourceAt) {
		const hint = sceneExcerpt(source, result.sourceAt);
		if (result.error) result.error += hint;
		if (result.captureError) result.captureError += hint;
	}
	if (action === "capture") {
		if (!result.connected) throw new Error("Open " + base + " before requesting a frame.");
		if (result.error || !result.image || result.revision !== revision) throw new Error(result.error || "Preview is still updating.");
	}
	if (action === "control" || action === "export") {
		if (!result.connected) throw new Error("Open " + base + " first: the editor does this.");
		if (result.error) throw new Error(result.error);
	}
	if (action === "measure" && result.connected && (!result.measurements || result.revision !== revision)) {
		throw new Error(result.error || "Preview is still updating.");
	}
	if (options.session && result.stateRevision !== undefined) options.session.stateRevision = result.stateRevision;
	return { ...result, serving: true, url: base };
}

export async function captureScene(options) {
	const { image } = await query(options, "capture", {});
	return Buffer.from(image, "base64");
}

export async function runTool(options, name, args = {}) {
	const schema = tools.find(tool => tool.name === name)?.inputSchema;
	if (!schema) throw new Error("Unknown scene tool: " + name);
	const change = name === "scene_edit" || name === "scene_write";
	const { kept, leftOut } = change ? cutReview(args) : { kept: args, leftOut: {} };
	args = kept;
	validate(schema, args);
	if (name === "scene_status") {
		if (args.frames && !args.inspect) throw new Error("Supply inspect to measure objects at these frames.");
		const receiptStatus = readReceipt(options, args);
		if (receiptStatus) return receiptStatus;
		const { unsaved, revision } = openScene(options.file);
		if (unsaved) return { connected: false, serving: false, unsaved, revision, file: options.file,
			hint: "No scene is saved here yet. scene_read returns the starter. The first scene_edit or scene_write saves the file." };
		const status = await query(options, args.inspect ? "measure" : "status", args);
		const token = args.inspect ? null : rememberReceipt(options, status);
		return token ? { ...status, receipt: token } : status;
	}
	if (args.reference !== undefined && (args.frame !== undefined || args.frames !== undefined || args.inspect !== undefined)) {
		throw new Error("Choose either reference or frame/frames/inspect.");
	}
	if (args.frames && args.frame !== undefined) throw new Error("Choose either frame or frames.");
	if (args.inspect && !args.frames && name !== "scene_capture") throw new Error("Supply frames to inspect the update.");
	if (name === "scene_read") {
		const file = openScene(options.file);
		return args.find ? readExcerpt(file, args.find, args.context) : { revision: file.revision, source: file.source };
	}
	if (change) {
		const result = await changeScene(options, name, args);
		const token = rememberReceipt(options, result.preview);
		return { ...result, ...(token ? { receipt: token } : {}), ...(Object.keys(leftOut).length && { leftOut }) };
	}
	return query(options, name.slice(6), args);
}

async function changeScene(options, name, args) {
	if (name === "scene_edit" && (args.edits ? args.find !== undefined || args.replace !== undefined : !args.find || args.replace === undefined)) {
		throw new Error("Supply either find and replace, or an edits array.");
	}
	const { previous, ...change } = await commitScene(options.file, args, options.validate, options.prepare);
	let preview;
	try { preview = await query(options, "status", args); }
	catch (error) { return { ...change, preview: { error: error.message } }; }
	// Only an explicit failure to load this exact revision can undo our
	// write. A disconnected renderer or a newer save must always win.
	if (change.changed && preview.rejected && preview.revision === change.revision) {
		const { source } = readScene(options.file);
		const { revision } = await commitScene(options.file, { revision: change.revision, source: previous }, options.validate);
		const error = new Error("Preview rejected the update. Restored the previous file. " + preview.error);
		throw options.prepare?.keep(revision, source, error) ?? error;
	}
	if (preview.superseded || preview.revision !== change.revision) return { ...change, preview: { error: "A newer edit has replaced this revision." } };
	if (args.frames) {
		const { image, ...details } = preview;
		if (!image && !details.error && !details.captureError) details.captureError = !details.serving
			? "Scene server is not running. Start the preview and open " + details.url + " to capture frames."
			: details.connected
				? "Restart the scene server and reload the editor for multi-frame capture."
				: "Open " + details.url + " to capture frames.";
		return { ...change, preview: details, image };
	}
	return { ...change, preview };
}
