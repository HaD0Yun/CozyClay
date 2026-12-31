// What an agent leaves out or puts in the wrong place is completed at the save: an add-on that is used but not
// imported, and an import of three inside the body. The scene's own names stay its own, and every line keeps its number.
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createEditSession } from "../bin/scene/changes.mjs";
import { whereFrom, withImports } from "../bin/scene/imports.mjs";
import { wholeModule } from "../bin/scene/scene-body.mjs";
import { checkSyntax } from "../bin/scene/syntax.mjs";
import { runTool } from "../bin/scene/tools.mjs";

const ROOM = 'import{RoomEnvironment}from"three/addons/environments/RoomEnvironment.js";', ROUND = 'import{RoundedBoxGeometry}from"three/addons/geometries/RoundedBoxGeometry.js";';
const names = JSON.parse(readFileSync("dist/scene-node/three/names.json", "utf8"));
for (const [name, files] of Object.entries(names)) for (const file of [files].flat()) assert.ok(existsSync(join("dist/scene-node/three/addons", file.replace("*", ""))), name);
assert.ok(!["Group", "Number", "clone", "Tween"].some(name => name in names), "names that mean something else, or too little");

const whole = body => withImports(wholeModule(body)), same = body => assert.equal(whole(body), wholeModule(body), body);
function lifts(body, head, rest) {
	const out = whole(body), lines = out.split("\n");
	checkSyntax(out);
	assert.equal(lines[0].slice(0, lines[0].indexOf("export default")), head, body);
	assert.equal(lines.length, wholeModule(body).split("\n").length, "every line keeps its number");
	if (rest !== undefined) assert.equal(lines.slice(1, -2).join("\n"), rest);
}

// By name.
lifts("scene.environment=p.fromScene(new RoomEnvironment(),.04).texture", ROOM);
lifts("const a=new RoundedBoxGeometry(1,1,1,2,.1)\nreturn{frame(f){x(RoomEnvironment)}}", ROUND + ROOM);
lifts("const g=mergeGeometries([a,b])", 'import{mergeGeometries}from"three/addons/utils/BufferGeometryUtils.js";');
lifts("const g=mergeGeometries([mergeVertices(a),b])", 'import{mergeGeometries,mergeVertices}from"three/addons/utils/BufferGeometryUtils.js";');
lifts("const g=BufferGeometryUtils.mergeVertices(a)", 'import*as BufferGeometryUtils from"three/addons/utils/BufferGeometryUtils.js";');
lifts("const s=`${`a}${new Sky()}`}`", 'import{Sky}from"three/addons/objects/Sky.js";');
lifts("class Room extends RoomEnvironment{}\nconst r=/[/\"]/.test(a)?new Room():RoomEnvironment", ROOM);
assert.equal(whole('import{mergeVertices}from"three/addons/utils/BufferGeometryUtils.js"\nmergeGeometries([])').split("\n")[0], 'import{mergeVertices,mergeGeometries}from"three/addons/utils/BufferGeometryUtils.js"');
assert.equal(whole(ROOM.slice(0, -1) + "\nnew RoomEnvironment(new RoundedBoxGeometry())").split("\n")[0], ROOM + ROUND);

// Never what the scene defines, mentions or asks for by another way.
for (const body of ["class Sky{}\nnew Sky()", "function Sky(){}\nSky()", "const a=1,Sky=()=>1;Sky()", "let a,Sky,b;Sky()", "let a,Sky\nSky()", "const{Sky}=kit;new Sky()", "const{a:Sky}=kit;new Sky()",
	"const{a:[Sky]}=kit;new Sky()", "const f=(a,Sky)=>new Sky()", "const f=Sky=>new Sky()", "function f(a,Sky){new Sky()}", "for(const Sky of list)new Sky()", "for(const[Sky]of list)new Sky()", "try{}catch(Sky){Sky.x()}", "Sky=1;Sky.x()",
	"window.Sky=class{};new Sky()", "typeof Sky!=='undefined'&&new Sky()", "kit.Sky()", "kit?.Sky()", "const a={Sky:1}", "const a={Sky(){}}", "const a='new Sky()'", "// new Sky()", "/* new Sky() */", "const a=`new Sky()`", "const a=/new Sky()/",
	"new Water(g)", "new T.Group()", "import('three/addons/objects/Sky.js')", "const a='import{Sky}from\"three/addons/objects/Sky.js\"'"]) same(body);
const plain = 'import { Sky } from "three/addons/objects/Sky.js";\nexport default ({ T }) => ({ scene: new Sky() });\n';
assert.equal(withImports(plain), plain);

// From wherever it stands.
lifts("const a=1\n" + ROOM + "\nconst b=2", ROOM, "const a=1\n\nconst b=2");
lifts("const a=1;" + ROOM + "const b=2", ROOM, "const a=1;const b=2");
lifts("const a=1\nimport {\n\tRoomEnvironment, // light\n} from 'three/addons/environments/RoomEnvironment.js'\n;[1].map(b)", "import { RoomEnvironment, } from 'three/addons/environments/RoomEnvironment.js';", "const a=1\n\n\n\n;[1].map(b)");
lifts("const a=b\n" + ROOM + "\n(function(){})()", ROOM, "const a=b\n;\n(function(){})()");
lifts("if(a){\n" + ROOM + "\n}\n" + ROOM + "\nnew RoomEnvironment()", ROOM);
lifts("const a=1\nimport*as THREE from 'three'\nimport{Color}from'three'", "import*as THREE from 'three';import{Color}from'three';");
assert.equal(whole(ROOM + "\nconst a=1\n" + ROOM + ROUND).split("\n")[0], ROOM + ROUND);
assert.equal(whole('import{mergeVertices as v}from"three/addons/utils/BufferGeometryUtils.js";\nconst a=1\nimport{mergeVertices as v,mergeGeometries}from"three/addons/utils/BufferGeometryUtils.js";').split("\n")[0],
	'import{mergeVertices as v,mergeGeometries}from"three/addons/utils/BufferGeometryUtils.js";');
// Not from anywhere else, and not when the name means something else already.
same("const a=1\nimport{a}from'./physics.js'");
same("const a=1\nimport{gsap}from'https://example.com/x.js'");
same('import{Sky}from"three/addons/objects/Sky.js"\nconst a=1\nimport{Water as Sky}from"three/addons/objects/Water.js"');

assert.equal(whereFrom("Water is not defined"), ' Water is in "three/addons/objects/Water.js" and in "three/addons/objects/Water2.js": import it from the one you mean.');
assert.equal(whereFrom("RoomEnvironment is not defined"), ' RoomEnvironment is in "three/addons/environments/RoomEnvironment.js": import it from there.');
assert.equal(whereFrom("wood is not defined") + whereFrom("constructor is not defined"), "");

// Through the tools: a write, an edit, and a refused one whose author goes on from the text as it was sent.
const folder = mkdtempSync(join(tmpdir(), "cozyclay-imports-"));
try {
	const file = join(folder, "content.js"), options = { file, port: 9, prepare: createEditSession(), session: { receipts: new Map() } }, saved = () => readFileSync(file, "utf8");
	await runTool(options, "scene_write", { source: "const env=new RoomEnvironment()\nlet s=7;\nreturn{}" });
	assert.ok(saved().startsWith(ROOM + "export default ("));
	await runTool(options, "scene_edit", { edits: [["let s=7;", ROUND + "\n" + ROOM + "\nlet s=7;"]] });
	assert.ok(saved().startsWith(ROOM + ROUND + "export default (") && saved().includes("RoomEnvironment()\n\n\nlet s=7;"));
	const before = saved(), refused = await runTool(options, "scene_edit", { edits: [["let s=7;", 'import{Sky}from"three/addons/objects/Sky.js";\nlet s=;']] }).catch(error => error.message);
	assert.match(refused, /\[stdin\]:6\nlet s=;/);
	assert.equal(saved(), before);
	await runTool(options, "scene_edit", { retry: /retry:"(\w+)"/.exec(refused)[1], edits: [['Sky.js";\nlet s=;', 'Sky.js";\nlet s=8;']] });
	assert.ok(saved().includes('import{Sky}from"three/addons/objects/Sky.js";export default (') && saved().includes("let s=8;"));
} finally { rmSync(folder, { recursive: true, force: true }); }
console.log("PASS imports of three come to the top, forgotten add-ons come in by name, and a scene's own names stay");
