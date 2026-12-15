import { commitScene, readScene } from "./file.mjs";

const revision = { type: "string", pattern: "^[a-f0-9]{64}$", description: "Exact revision from scene_read. Read again on conflict." };
const text = { type: "string" };
const frame = { type: "integer", minimum: 0, maximum: 28799, description: "24 fps shot frame, starting at zero. Defaults to the current playhead." };
const spec = (name, description, properties = {}, required = Object.keys(properties)) => ({
	name: "scene_" + name, description, inputSchema: { type: "object", properties, required, additionalProperties: false },
	annotations: { readOnlyHint: !["edit", "write"].includes(name), openWorldHint: false },
});
export const tools = [
	spec("read", "Read the trusted Three.js scene module and its revision. Keep id and editable root names stable. The editor owns manual transforms, IK and camera edits."),
	spec("edit", "Replace exactly one literal substring in the selected local scene file. This runs the updated JavaScript in connected previews. Prefer this for focused edits.", { revision, find: { ...text, minLength: 1 }, replace: text }),
	spec("write", "Replace the entire selected scene module. Only write trusted scene code. Export default function build({THREE,renderer,label}) returning {id,title,scene,camera,frames,fps,cuts,frame(f)}. Edits run in connected previews.", { revision, source: { ...text, minLength: 1 } }),
	spec("status", "Inspect the current scene, source revision, runtime errors, editable objects and camera cuts. Open the preview URL when disconnected."),
	spec("capture", "Return a JPEG from the shot camera in the connected editor, without changing the playhead.", { frame }, []),
];

function validate(name, args) {
	const schema = tools.find(tool => tool.name === name)?.inputSchema;
	if (!schema) throw new Error("Unknown scene tool: " + name);
	if (!args || typeof args !== "object" || Array.isArray(args)) throw new Error("Expected an object of arguments.");
	for (const key of Object.keys(args)) if (!Object.hasOwn(schema.properties, key)) throw new Error("Unknown argument: " + key);
	for (const key of schema.required) if (!Object.hasOwn(args, key)) throw new Error("Missing argument: " + key);
	for (const [key, value] of Object.entries(args)) {
		const field = schema.properties[key];
		if (field.type === "integer" ? !Number.isInteger(value) || value < field.minimum || value > field.maximum
			: typeof value !== "string" || (field.minLength && value.length < field.minLength) || (field.pattern && !new RegExp(field.pattern).test(value))) {
			throw new Error("Invalid argument: " + key);
		}
	}
}

async function query({ file, port }, action, args) {
	const { scope, revision } = readScene(file);
	const base = "http://127.0.0.1:" + port + "/scene/";
	let reply;
	try {
		reply = await fetch(base + "query", {
			method: "POST", headers: { "Content-Type": "application/json" },
			signal: AbortSignal.timeout(12000), redirect: "error",
			body: JSON.stringify({ scope, revision, action, frame: args.frame }),
		});
	} catch (error) {
		if (error.cause?.code === "ECONNREFUSED" && action === "status") {
			return { connected: false, serving: false, revision, url: base };
		}
		throw new Error("Scene editor unavailable. Start the preview and open " + base, { cause: error });
	}
	const result = await reply.json();
	if (!reply.ok) throw new Error(result.error || "Preview request failed.");
	if (action === "capture") {
		if (!result.connected) throw new Error("Open " + base + " before requesting a frame.");
		if (result.error || !result.image || result.revision !== revision) throw new Error(result.error || "Preview is still updating.");
	}
	return { ...result, serving: true, url: base };
}

export async function runTool(options, name, args = {}) {
	validate(name, args);
	if (name === "scene_read") {
		const { revision, source } = readScene(options.file);
		return { revision, source };
	}
	if (name === "scene_edit" || name === "scene_write") {
		const { previous, ...change } = commitScene(options.file, args);
		let preview;
		try { preview = await query(options, "status", {}); }
		catch (error) { return { ...change, preview: { error: error.message } }; }
		// Only an explicit failure to load this exact revision can undo our
		// write. A disconnected renderer or a newer save must always win.
		if (change.changed && preview.rejected && preview.revision === change.revision) {
			commitScene(options.file, { revision: change.revision, source: previous });
			throw new Error("Preview rejected the update. Restored the previous file. " + preview.error);
		}
		return { ...change, preview };
	}
	return query(options, name.slice(6), args);
}
