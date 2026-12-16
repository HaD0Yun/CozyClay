import { commitScene, readScene } from "./file.mjs";
import { readExcerpt } from "./changes.mjs";

const revision = { type: "string", pattern: "^[a-f0-9]{64}$", description: "Exact revision from the previous read, status or edit." };
const text = { type: "string" };
const find = { ...text, minLength: 1 };
const retry = { ...text, pattern: "^[a-f0-9]{12}$", description: "Only after a failed batch returns a retry code. Send it with just the corrected entries, in the indicated order." };
const frame = { type: "integer", minimum: 0, maximum: 28799 };
const inspect = { type: "array", items: { ...find, maxLength: 256 }, minItems: 1, maxItems: 8,
	description: "Root names or editor IDs. Append /childName or /0 for a part. Get world bounds and normalized screen centers (top left 0,0) at each frame. Measures bounds, not occlusion." };
const frames = { type: "array", items: frame, minItems: 1, maxItems: 8, description: "Optional zero-based 24 fps frames in row-major order, returned as one JPEG." };
const edits = {
	type: "array", minItems: 1, maxItems: 64,
	items: { anyOf: [
		{ type: "array", items: text, minItems: 2, maxItems: 2, description: "[unique exact find, replacement]" },
		{ type: "object", properties: { find, replace: text }, required: ["find", "replace"], additionalProperties: false },
	] },
};
const spec = (name, description, properties = {}, required = Object.keys(properties)) => ({
	name: "scene_" + name, description, inputSchema: { type: "object", properties, required, additionalProperties: false },
	annotations: { readOnlyHint: !["edit", "write"].includes(name), openWorldHint: false },
});
export const shading = "Optional helpers: studio(intensity=1.5,rotation=0) for softbox reflections. material(color,{mottle,grain,grainScale,soft,...opts}) for tactile surfaces: mottle is a second color, grain 0..1 adds fine relief, grainScale a frequency or [x,y,z] for directional texture. soft fades dust edges. contactShadow(parent,rx,rz,opacity) for ground contact, shadows(sun,casters,receivers) for directional shadows.";
export const draft = "Compose for the whole action. Give each requested beat a visible cause, contact, delayed response and a clear end state. Check silhouettes against the background. Keep code compact by reusing richly detailed parts with varied scale and finish. Name tuning constants. Short form: export default ({THREE:T,scene,group,mesh,rand,material,tube,surface,track,orbit,studio})=>{...;return {cuts:[0,...],frame(f){...},shot(f,i,u){return [x,y,z,tx,ty,tz,fov,roll]}}}. Default 240 frames at 24 fps. Cuts are start frames, i zero-based, u 0..1 in cut. Compute shot independently of frame. Vertical fov degrees (default 40), roll radians. Automatic editable rails. For framing return orbit([tx,ty,tz],[width,height,depth],yaw=0,pitch=0,fov=35,roll=0) to fit full action bounds, or pass visible height instead of bounds. Radians except fov, from +Z, positive pitch above. group(name,parent=scene) and mesh(parent,geometry,material,x=0,y=0,z=0) add and return native objects. Seeded rand() at build time. track(f,[[frame,value],...]) smoothly hits exact scalar or array keys and holds ends. tube([[x,y,z],...],radiusOrFn,sides=8) tapers by t in 0..1. surface(cols,rows,(u,v)=>[x,y,z]) builds smooth UV geometry. Reshape via geometry.update(points) or surface geometry.update(fn).";
export const tools = [
	spec("read", "Read the module and revision. Supply a literal find to return matching excerpts with context lines (default 2).",
		{ find, context: { type: "integer", minimum: 0, maximum: 40 } }, []),
	spec("edit", "Check what is missing or hard to see. Prefer 1–5 concise edits per pass to shared functions. First sharpen action and framing, then add depth and finish. Use edits:[[find,replace],...] with exact, unique, disjoint literals including a name, never a bare number. If a retry code is returned, send only the corrections with that code. Also accepts {find,replace} entries or a single find and replace.",
		{ revision, find, replace: text, edits, retry, frames, inspect }, ["revision"]),
	spec("write", "Replace trusted preview JS. " + draft + " Keep id/root names stable. Or return {id,title,scene,camera,frames,fps,cuts,frame(f),cameraFrame(f,cut)}. Optional renderer, label, geometry(key,factory). " + shading,
		{ revision, source: find, frames, inspect }, ["revision", "source"]),
	spec("status", "Get scene revision, objects, camera cuts and errors. With inspect, measure just those roots at frames or the playhead without rendering images. Open the URL when disconnected.", { frames, inspect }, []),
	spec("capture", "Shot JPEG at frame or contact sheet of frames. Defaults to the playhead. Does not move the playhead.", { frame, frames, inspect }, []),
];

function validate(field, value, key = "arguments") {
	if (field.anyOf) {
		const type = Array.isArray(value) ? "array" : "object";
		field = field.anyOf.find(option => option.type === type);
	}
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
		const { previous, ...change } = await commitScene(options.file, args, options.validate, options.prepare);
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
