import { existsSync, readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, extname, join, relative, resolve } from "node:path";
import { parseAst } from "vite";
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

export function threeAddons() {
	return {
		name: "scene-three-addons",
		generateBundle() {
			for (const [name, from] of Object.entries(OWN)) this.emitFile({ type: "asset", fileName: "three/" + name, source: shared(from) });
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
