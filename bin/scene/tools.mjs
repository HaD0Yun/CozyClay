import { commitScene, readScene } from "./file.mjs";
import { readExcerpt } from "./changes.mjs";

const revision = { type: "string", pattern: "^[a-f0-9]{64}$", description: "Exact revision from the previous read, status or edit." };
const text = { type: "string" };
const find = { ...text, minLength: 1 };
const frame = { type: "integer", minimum: 0, maximum: 28799 };
const inspect = { type: "array", items: { ...find, maxLength: 256 }, minItems: 1, maxItems: 8,
	description: "Root names or editor IDs. Append /childName or /0 for a part. Get world bounds and normalized screen centers (top left 0,0) at each frame. Measures bounds, not occlusion." };
const frames = { type: "array", items: frame, minItems: 1, maxItems: 8, description: "Optional zero-based 24 fps frames in row-major order, returned as one JPEG." };
const edits = {
	type: "array", minItems: 1, maxItems: 64,
	items: { type: "object", properties: { find, replace: text }, required: ["find", "replace"], additionalProperties: false },
};
const spec = (name, description, properties = {}, required = Object.keys(properties)) => ({
	name: "scene_" + name, description, inputSchema: { type: "object", properties, required, additionalProperties: false },
	annotations: { readOnlyHint: !["edit", "write"].includes(name), openWorldHint: false },
});
export const shading = "Optional build helpers: material(color,{grain,grainScale,soft,...opts}) for grain or soft dust, contactShadow(parent,rx,rz,opacity) for batched ground shadows, shadows(sun,casters,receivers) for directional shadows.";
export const draft = "Keep the first pass compact. Reuse parts with loops and name tuning constants for short unique edits. Short form: export default ({THREE:T,scene,group,mesh,rand})=>{...;return {cuts:[0,...],frame(f){...},shot(f,i,u){return [x,y,z,tx,ty,tz,fov,roll]}}}. Default 240 frames at 24 fps. Cut starts in frames, i zero-based, u 0..1 in cut. Compute shot independently of frame. Vertical fov degrees (default 40), optional roll radians. Automatic editable rails. group(name,parent=scene), mesh(parent,geometry,material,x=0,y=0,z=0) add and return native objects. Seeded rand() at build time.";
export const tools = [
	spec("read", "Read the module and revision. Supply a literal find to return matching excerpts with context lines (default 2).",
		{ find, context: { type: "integer", minimum: 0, maximum: 40 } }, []),
	spec("edit", "Apply find and replace, or an edits array, in one save. Each match must be unique and disjoint in the original. Runs in connected previews. Returns status and optionally shots.",
		{ revision, find, replace: text, edits, frames, inspect }, ["revision"]),
	spec("write", "Replace trusted preview JS. " + draft + " Keep id/root names stable. Or return {id,title,scene,camera,frames,fps,cuts,frame(f),cameraFrame(f,cut)}. Optional renderer, label, geometry(key,factory). " + shading,
		{ revision, source: find, frames, inspect }, ["revision", "source"]),
	spec("status", "Get scene revision, objects, camera cuts and errors. With inspect, measure just those roots at frames or the playhead without rendering images. Open the URL when disconnected.", { frames, inspect }, []),
	spec("capture", "Shot JPEG at frame or contact sheet of frames. Defaults to the playhead. Does not move the playhead.", { frame, frames, inspect }, []),
];

function validate(field, value, key = "arguments") {
	if (field.type === "object") {
		if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error("Expected an object: " + key);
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
	throw new Error("Invalid argument: " + key);
}

async function query({ file, port, hostSecret }, action, args) {
	const { scope, revision } = readScene(file);
	const base = "http://127.0.0.1:" + port + "/scene/";
	let reply;
	try {
		reply = await fetch(base + "query", {
			method: "POST", headers: { "Content-Type": "application/json", ...(hostSecret && { "x-cozyclay-host": hostSecret }) },
			signal: AbortSignal.timeout(12000), redirect: "error",
			body: JSON.stringify({ scope, revision, action, frame: args.frame, frames: args.frames, inspect: args.inspect }),
		});
	} catch (error) {
		if (error.cause?.code === "ECONNREFUSED" && action !== "capture") {
			return { connected: false, serving: false, revision, url: base };
		}
		throw new Error("Scene editor unavailable. Start the preview and open " + base, { cause: error });
	}
	if (reply.status === 403) throw new Error("Scene preview requires host authorization.");
	const result = await reply.json();
	if (!reply.ok) throw new Error(result.error || "Preview request failed.");
	if (action === "capture") {
		if (!result.connected) throw new Error("Open " + base + " before requesting a frame.");
		if (result.error || !result.image || result.revision !== revision) throw new Error(result.error || "Preview is still updating.");
	}
	if (action === "measure" && result.connected && (!result.measurements || result.revision !== revision)) {
		throw new Error(result.error || "Preview is still updating.");
	}
	return { ...result, serving: true, url: base };
}

export async function runTool(options, name, args = {}) {
	const schema = tools.find(tool => tool.name === name)?.inputSchema;
	if (!schema) throw new Error("Unknown scene tool: " + name);
	validate(schema, args);
	if (name === "scene_status") {
		if (args.frames && !args.inspect) throw new Error("Supply inspect to measure objects at these frames.");
		return query(options, args.inspect ? "measure" : "status", args);
	}
	if (args.frames && args.frame !== undefined) throw new Error("Choose either frame or frames.");
	if (args.inspect && !args.frames && name !== "scene_capture") throw new Error("Supply frames to inspect the update.");
	if (name === "scene_read") {
		if (args.context !== undefined && !args.find) throw new Error("context requires find.");
		const file = readScene(options.file);
		return args.find ? readExcerpt(file, args.find, args.context) : { revision: file.revision, source: file.source };
	}
	if (name === "scene_edit" || name === "scene_write") {
		if (name === "scene_edit" && (args.edits ? args.find !== undefined || args.replace !== undefined : !args.find || args.replace === undefined)) {
			throw new Error("Supply either find and replace, or an edits array.");
		}
		const { previous, ...change } = await commitScene(options.file, args, options.validate);
		let preview;
		try { preview = await query(options, "status", args); }
		catch (error) { return { ...change, preview: { error: error.message } }; }
		// Only an explicit failure to load this exact revision can undo our
		// write. A disconnected renderer or a newer save must always win.
		if (change.changed && preview.rejected && preview.revision === change.revision) {
			await commitScene(options.file, { revision: change.revision, source: previous }, options.validate);
			throw new Error("Preview rejected the update. Restored the previous file. " + preview.error);
		}
		if (preview.revision !== change.revision) return { ...change, preview: { error: "A newer edit has replaced this revision." } };
		if (args.frames) {
			const { image, ...details } = preview;
			if (!image && !details.error && !details.captureError) details.captureError = details.connected
				? "Restart the scene server and reload the editor for multi-frame capture."
				: "Open " + details.url + " to capture frames.";
			return { ...change, preview: details, image };
		}
		return { ...change, preview };
	}
	return query(options, name.slice(6), args);
}
