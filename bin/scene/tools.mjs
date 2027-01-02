import { randomUUID } from "node:crypto";
import { commitScene, openScene, readScene } from "./file.mjs";
import { readExcerpt, withoutEffect } from "./changes.mjs";
import { compactSceneQuery } from "./protocol.mjs";
import { whereFrom, withImports } from "./imports.mjs";
import { wholeModule } from "./scene-body.mjs";
import { starter } from "./starter.mjs";
import { guide } from "./guide.mjs";

const revision = { type: "string", pattern: "^[a-f0-9]{8,64}$", description: "From the last answer." };
const known = { ...revision, description: "Leave out: the version you last read or saved is meant." };
const receipt = { type: "string", pattern: "^[0-9a-f-]{36}$", description: "Read-your-write receipt from a connected status or edit. It is valid only while the source revision is unchanged." };
const text = { type: "string" };
const find = { ...text, minLength: 1 };
const retry = { ...text, pattern: "^[a-f0-9]{12}$" }; // what it is for stands in the description of scene_edit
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
export const tools = [
	spec("read", "Read the full module and revision (call with {} for the whole file). Optionally supply a literal find to return matching excerpts with context lines (default 2).",
		{ find, context: { type: "integer", minimum: 0, maximum: 40 } }, []),
	spec("edit", "Change parts of the file: edits:[[find,replacement],...], find being the shortest text that occurs once. Send every correction you see together, with the frames to look at. After a refused batch send its retry code and only the corrected entries.",
		{ revision: known, find, replace: text, edits, retry, frames, inspect }, []),
	spec("write", "Write a new scene, or replace the one there (then with its revision). A new one needs no scene_read first. Send frames to see it.\n" + guide,
		{ source: find, frames, inspect, revision }, ["source"]),
	spec("status", "The editor's state: objects, camera cuts, joints the user can pose, 3D pencil strokes (points in metres, `on` is what a stroke moves with), notes on what the user changed by hand (byHand) and errors. With inspect, only measures those objects. scene_write and scene_edit already answer with errors and hand changes.",
		{ frames, inspect, receipt }, []),
	spec("control", "Use the editor's own controls on what the user sees and edits by hand, in order (each step is undoable). Common actions: scene.select, shot.reset, shot.create, shot.rename, shot.setRange, shot.remove, shot.setCameraRail, object.reset, object.update, object.add, character.add, stage.setFilmback, playhead, view.select, undo, redo. Call with {} to get the full action table with argument shapes, units, limits, and meanings. IDs come from scene_status. What the scene itself should be belongs in the module, with scene_edit. A project the user opened from a .cclayproject without a module is changed only here.",
		{ steps }, []),
	spec("export", "Export the scene through its shot camera as an MP4 video, the whole length or one shot. Takes about as long as the film plays.",
		{ shotId: find, height: { type: "integer", minimum: 240, maximum: 2160, description: "Lines of the picture, 720 by default." } }, []),
	spec("capture", "Pictures through the shot camera: a sheet of frames, or one frame, larger. Or a reference picture the user gave.", { frame, frames, inspect, reference }, []),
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

// The server answers sooner, also when the editor does not (channel.mjs).
const EXPORT_TIMEOUT_MS = 15 * 60_000, ANSWER_TIMEOUT_MS = 47_000;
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
	session.receipts.set(token, { scope: current.scope, revision: status.revision, status: copy });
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
			signal: AbortSignal.timeout(action === "export" ? EXPORT_TIMEOUT_MS : ANSWER_TIMEOUT_MS), redirect: "error",
			body: JSON.stringify(compactSceneQuery({ scope, revision, action, frame: args.frame, frames: args.frames, inspect: args.inspect,
				steps: args.steps, shotId: args.shotId, height: args.height, reference: args.reference })),
		});
	} catch (error) {
		if (error.cause?.code === "ECONNREFUSED" && (action === "status" || action === "measure")) {
			return { connected: false, serving: false, revision, url: base };
		}
		throw new Error("Scene editor unavailable. Start the preview and open " + base, { cause: error });
	}
	if (reply.status === 403) throw new Error("Scene preview requires host authorization.");
	const result = await reply.json();
	if (!reply.ok) throw Object.assign(new Error(result.error || "Preview request failed."), { sameScene: result.sameScene });
	if (result.revision === revision && result.sourceAt) {
		const hint = sceneExcerpt(source, result.sourceAt);
		for (const key of ["error", "captureError"]) if (result[key]) result[key] += hint;
	}
	if (result.error) result.error += whereFrom(result.error);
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
	return { ...result, serving: true, url: base };
}

export async function captureScene(options) {
	const { image } = await query(options, "capture", {});
	return Buffer.from(image, "base64");
}

// A revision may be cut to its first characters, and a scene nobody has touched needs none. An edit without one is for
// the version this session last read or saved, so a change somebody else made since is never edited unseen.
function addressed({ file, session }, name, args) {
	const { revision: now, source, unsaved } = openScene(file), out = { ...args };
	if (args.revision === undefined) {
		const seen = name === "scene_edit" && session?.seen;
		if (seen && seen !== now) throw new Error("Stale scene revision: the file was changed since. Read it with scene_read, then edit again.");
		if (!seen && !unsaved && source !== starter) throw new Error("There is a scene here already. Read it with scene_read, then send its revision.");
		out.revision = now;
	} else if (now.startsWith(args.revision)) out.revision = now;
	if (session && out.revision === now) session.seen = now;
	if (name === "scene_write") out.source = wholeModule(args.source);
	return out;
}

export async function runTool(options, name, args = {}) {
	const schema = tools.find(tool => tool.name === name)?.inputSchema;
	if (!schema) throw new Error("Unknown scene tool: " + name);
	const change = name === "scene_edit" || name === "scene_write";
	const { kept, leftOut } = change ? cutReview(args) : { kept: args, leftOut: {} };
	args = kept;
	validate(schema, args);
	if (change) args = addressed(options, name, args);
	if (name === "scene_status") {
		const receiptStatus = readReceipt(options, args);
		if (receiptStatus) return receiptStatus;
		const { unsaved, revision } = openScene(options.file);
		if (unsaved) return { connected: false, serving: false, unsaved, revision, file: options.file,
			hint: "No scene is saved here yet. scene_read returns the starter. The first scene_edit or scene_write saves the file. To continue a .cclayproject from CozyClay 3, save the starter as it is, call scene_status for the url, and have the user open the project there with File > Open." };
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
		if (options.session) options.session.seen = file.revision;
		return args.find ? readExcerpt(file, args.find, args.context) : { revision: file.revision, source: file.source };
	}
	if (change) {
		const result = await changeScene(options, name, args);
		if (options.session) options.session.seen = result.revision;
		const token = rememberReceipt(options, result.preview), noEffect = withoutEffect(args.edits);
		return { ...result, ...(noEffect.length && { noEffect }), ...(token ? { receipt: token } : {}), ...(Object.keys(leftOut).length && { leftOut }) };
	}
	return query(options, name.slice(6), args);
}

async function changeScene(options, name, args) {
	if (name === "scene_edit" && (args.edits ? args.find !== undefined || args.replace !== undefined : !args.find || args.replace === undefined)) {
		throw new Error("Supply either find and replace, or an edits array.");
	}
	const { previous, given, ...change } = await commitScene(options.file, args, options.validate, options.prepare, withImports);
	let preview;
	try { preview = await query(options, "status", args); }
	catch (error) { return { ...change, preview: { error: error.message } }; }
	// Only an explicit failure to load this exact revision can undo our
	// write. A disconnected renderer or a newer save must always win.
	if (change.changed && preview.rejected && preview.revision === change.revision) {
		const { revision } = await commitScene(options.file, { revision: change.revision, source: previous }, options.validate);
		const error = new Error("Preview rejected the update. Restored the previous file. " + preview.error);
		throw options.prepare?.keep(revision, given, error) ?? error;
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
