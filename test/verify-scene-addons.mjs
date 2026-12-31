// A scene may import "three" and its add-ons: the wrapper keeps the imports above the body, the package carries every
// add-on that runs on the WebGL renderer, and the editor's server gives them out under the page's own import map.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import * as THREE from "three";
import { wholeModule } from "../bin/scene/scene-body.mjs";
import { serveScene } from "../bin/scene/serve.mjs";

const REFLECTOR = "three/addons/objects/Reflector.js", BODY = "box(scene,[1,1,1],\"#c44\")\nreturn{shot:()=>[2,2,3,0,0,0]}";
for (const imports of [`import{Reflector}from"${REFLECTOR}"`, `import { Reflector } from '${REFLECTOR}';\nimport * as B from "three/addons/utils/BufferGeometryUtils.js";`,
	`import{Reflector}from"${REFLECTOR}";import{Sky}from"three/addons/objects/Sky.js";`, `// the mirror\nimport {\n\tReflector,\n} from "${REFLECTOR}"`]) {
	const module = wholeModule(imports + "\n" + BODY);
	assert.ok(module.startsWith(imports + "\nexport default ("), "the imports stand above the wrapper: " + module.slice(0, 160));
	assert.equal(module.slice(imports.length + 1), wholeModule(BODY));
}
assert.ok(wholeModule("const word=\"import\"\n" + BODY).startsWith("export default ("));
const whole = `import * as THREE from "three";\nexport default () => ({ scene: new THREE.Scene() });\n`;
assert.equal(wholeModule(whole), whole);

const built = resolve("dist/scene-node/three"), addons = join(built, "addons");
for (const name of ["objects/Reflector.js", "postprocessing/UnrealBloomPass.js", "utils/BufferGeometryUtils.js"]) assert.ok(existsSync(join(addons, name)), name);
const names = readFileSync(join(built, "three.js"), "utf8").match(/\{(.*)\}/)[1].split(",");
assert.deepEqual(names, Object.keys(THREE));
for (const name of readdirSync(addons, { recursive: true }).filter(name => name.endsWith(".js"))) {
	const file = join(addons, name), code = readFileSync(file, "utf8").replace(/\/\*[^]*?\*\//g, "");
	for (const [, from] of code.matchAll(/^(?:import|export)\b[^"';]*?from\s*["']([^"']+)["']/gm)) {
		assert.ok(from === "three" || existsSync(resolve(dirname(file), from)), name + " needs " + from);
	}
}

const folder = mkdtempSync(join(tmpdir(), "cozyclay-addons-")), file = join(folder, "content.js");
writeFileSync(file, whole);
const server = await serveScene({ port: 0, file, hostSecret: null }), base = "http://127.0.0.1:" + server.address().port;
try {
	const page = await fetch(base + "/scene/"), map = /<script type="importmap">([^]*?)<\/script>/.exec(await page.text())[1];
	const script = /script-src ([^;]*)/.exec(page.headers.get("content-security-policy"))[1];
	assert.ok(script.includes("'sha256-" + createHash("sha256").update(map).digest("base64") + "'"));
	assert.ok(!script.includes("unsafe-inline"));
	const { imports } = JSON.parse(map);
	for (const path of [imports.three, imports["three/addons/"] + "objects/Reflector.js"]) {
		const answer = await fetch(base + path);
		assert.equal(answer.status, 200, path);
		assert.match(answer.headers.get("content-type"), /^text\/javascript/);
	}
	for (const path of ["/three/addons/none.js", "/three/addons/", "/three/..%2fscene/index.html"]) assert.notEqual((await fetch(base + path)).status, 200, path);
} finally {
	server.close();
	server.closeAllConnections();
	rmSync(folder, { recursive: true, force: true });
}
console.log("PASS a scene imports three and its add-ons, and the page's policy allows nothing else inline");
