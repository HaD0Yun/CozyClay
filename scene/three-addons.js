import { existsSync, readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, extname, join, relative, resolve } from "node:path";
import { parseAst } from "vite";
import globals from "globals";
import * as THREE from "three";

// What a scene module may import: "three", the very copy the editor draws with, and every add-on of it that runs on
// the WebGL renderer. index.html maps the names to /three/, bin/scene/serve.mjs serves them.
const root = resolve(dirname(createRequire(import.meta.url).resolve("three")), "../examples/jsm");
const files = readdirSync(root, { recursive: true }).map(name => join(root, name)).filter(name => [".js", ".wasm"].includes(extname(name)));
const slashed = path => path.replaceAll("\\", "/");

function importsOf(file) {
	return parseAst(readFileSync(file, "utf8")).body.map(node => node.source?.value).filter(Boolean);
}

// An add-on that needs three/webgpu, three/tsl or a file outside the add-ons, directly or through another one, cannot run here.
function usable() {
	const known = new Map();
	function runs(file) {
		if (extname(file) === ".wasm") return true;
		if (known.has(file)) return known.get(file);
		if (!file.startsWith(root) || !existsSync(file)) return false;
		known.set(file, true);
		const result = importsOf(file).every(name => name === "three" || (name.startsWith(".") && runs(resolve(dirname(file), name))));
		known.set(file, result);
		return result;
	}
	// Two that import each other settle once both are known, so the answer is read in a second round.
	files.forEach(runs);
	return files.filter(file => extname(file) === ".wasm" || (known.get(file) && importsOf(file).every(name => name === "three" || known.get(resolve(dirname(file), name)))));
}

// A scene that makes a renderer gets the editor's (src/scene-node/loose-three.js). An add-on gets three as it is.
const shared = from => "export const {" + Object.keys(THREE).join(",") + "}=globalThis.__cozyclayThree." + from + ";\n";
const OWN = { "three.js": "scene", "library.js": "library" };

// The editor draws a scene in several views and sizes, so it decides when the passes run (src/scene-node/scene-renderer.js).
function addon(file) {
	if (!slashed(file).endsWith("/postprocessing/EffectComposer.js")) return readFileSync(file);
	const code = readFileSync(file, "utf8"), asks = code.replace("\trender( deltaTime ) {\n", "$&\n\t\tif ( this.renderer.passes?.( this ) ) return;\n");
	if (asks === code) throw new Error("EffectComposer.render is written another way now: scene/three-addons.js");
	return asks;
}

// What a scene may use without importing it (bin/scene/imports.mjs): the names of the add-ons that three lists as its
// public ones in Addons.js. A name that three, the browser or JavaScript has too means that one, and a lone small word
// (clone, plane) says too little.
function exported() {
	const names = new Map(), runs = new Set(usable()), taken = { ...THREE, ...globals.browser, ...globals.builtin };
	const add = (name, file) => { if (/[A-Z]/.test(name) && !Object.hasOwn(taken, name)) names.set(name, [...names.get(name) ?? [], file]); };
	for (const { source, exported: whole } of parseAst(readFileSync(join(root, "Addons.js"), "utf8")).body) {
		const file = source && resolve(root, source.value);
		if (!runs.has(file)) continue;
		const path = slashed(relative(root, file));
		if (whole) add(whole.name, "*" + path);
		for (const node of parseAst(readFileSync(file, "utf8")).body) {
			if (node.type !== "ExportNamedDeclaration") continue;
			const { declaration, specifiers } = node;
			for (const id of declaration ? declaration.declarations?.map(one => one.id) ?? [declaration.id] : specifiers.map(one => one.exported)) add(id.name, path);
		}
	}
	return JSON.stringify(Object.fromEntries([...names].map(([name, files]) => [name, files.length > 1 ? files : files[0]])));
}

export function threeAddons() {
	return {
		name: "scene-three-addons",
		generateBundle() {
			for (const [name, from] of Object.entries(OWN)) this.emitFile({ type: "asset", fileName: "three/" + name, source: shared(from) });
			this.emitFile({ type: "asset", fileName: "three/names.json", source: exported() });
			for (const file of usable()) this.emitFile({ type: "asset", fileName: "three/addons/" + slashed(relative(root, file)), source: addon(file) });
		},
		configureServer(server) {
			server.middlewares.use("/three/", (req, res, next) => {
				const path = req.url.split("?", 1)[0], file = files.find(name => "/addons/" + slashed(relative(root, name)) === path);
				if (!OWN[path.slice(1)] && !file) return next();
				res.setHeader("Content-Type", path.endsWith(".wasm") ? "application/wasm" : "text/javascript");
				res.end(file ? addon(file) : shared(OWN[path.slice(1)]));
			});
		},
	};
}
