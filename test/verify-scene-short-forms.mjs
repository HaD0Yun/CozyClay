import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createSource } from "../src/scene-node/source.js";
import { brief } from "../bin/scene/brief.mjs";
import { createEditSession } from "../bin/scene/changes.mjs";
import { wholeModule } from "../bin/scene/scene-body.mjs";
import { clientPreview } from "../bin/scene/preview.mjs";
import { runTool } from "../bin/scene/tools.mjs";

// What an agent may leave out of a scene, and what it is not told twice.
const build = async body => (await import("data:text/javascript," + encodeURIComponent(wholeModule(body)))).default;
const BODY = `const red=mat("#c44",.6),box1=group("Box",scene,1,0,0),p=person({name:"Mina",height:1.6},scene,-1,0,0);skin(p,{hips:.1,chest:.11,leftUpperArm:.05,leftForearm:.04,leftHand:[.03,0,-.1,0]},"#357");globalThis.mina=p;p.rotation.y=.2;p.updateMatrixWorld(true);if(p.getObjectByName("leftHand")!==p.leftHand||Object.keys(p).length!==18)throw Error("joint "+Object.keys(p));
box(box1,[1,1,1],red,0,.5,0);cyl(box1,[.1,.2,1],"#cb9",0,1.5,0);ball(box1,.2,red,0,2,0);const by=box(box1,[1,1,1],"#9ab");if(by.material!==box(box1,[1,1,1],"#9ab").material||by.material.color.getHexString()!=="99aabb")throw Error("colour");
light({from:[1,5,2],haze:80});
return{frames:48,frame(f){p.head.rotation.y=sin(f/9)},shot(f,i,u){const e=T.Vector3(mix(0,1,u),1,5);return[e.x,e.y,e.z,0,1,0]}}`;

const source = createSource(await build(BODY));
const [document] = source.createDocument().scenes;
assert.deepEqual(document.objects.map(row => row.name), ["Box", "Mina"]);
const { scene } = source, sun = scene.children.find(node => node.isDirectionalLight && node.castShadow);
assert.deepEqual(sun.position.toArray(), [1, 5, 2]);
assert.ok(scene.fog && scene.background && scene.environment !== undefined);
const skins = [];
globalThis.mina.traverse(node => { if (node.isSkinnedMesh) skins.push(node); });
assert.equal(skins.length, 1);
assert.ok(skins[0].castShadow);
{
	const [skin] = skins, { position, skinWeight } = skin.geometry.attributes, hand = globalThis.mina.leftHand;
	assert.equal(position.count, skinWeight.count);
	for (let i = 0; i < position.count; i++) {
		const total = [0, 1, 2, 3].reduce((sum, k) => sum + skinWeight.getComponent(i, k), 0);
		assert.ok(Math.abs(total - 1) < 1e-5 && Number.isFinite(position.getX(i) + position.getY(i) + position.getZ(i)));
	}
	// Closed: every edge is shared by two triangles, once each way.
	const edges = new Map(), { index } = skin.geometry;
	for (let i = 0; i < index.count; i += 3) for (let k = 0; k < 3; k++) {
		const a = index.getX(i + k), b = index.getX(i + (k + 1) % 3);
		edges.set(a + ">" + b, (edges.get(a + ">" + b) ?? 0) + 1);
	}
	for (const edge of edges.keys()) assert.ok(edges.has(edge.split(">").reverse().join(">")), "open edge " + edge);
	// Turning a joint moves the part it holds and nothing beyond the joint above it.
	const at = i => skin.getVertexPosition(i, hand.position.clone()).toArray(), before = [];
	globalThis.mina.updateMatrixWorld(true);
	skin.skeleton.update();
	for (let i = 0; i < position.count; i++) before.push(at(i));
	globalThis.mina.leftForearm.rotation.x = -1;
	globalThis.mina.updateMatrixWorld(true);
	skin.skeleton.update();
	let moved = 0, held = 0;
	for (let i = 0; i < position.count; i++) {
		const far = Math.hypot(...at(i).map((value, k) => value - before[i][k]));
		if (position.getY(i) < 0.8 && position.getX(i) > 0.12) moved = Math.max(moved, far);
		if (position.getX(i) < 0.08) held = Math.max(held, far);
	}
	assert.ok(moved > 0.1 && held < 1e-6, JSON.stringify({ moved, held }));
}
source.dispose();

// The joints stay empty for the module's own meshes.
const bare = createSource(await build(`const p=person("Doll");p.root.traverse(n=>{if(n.isMesh)throw Error("mesh")});return{shot:()=>[0,1,3,0,1,0]}`));
bare.dispose();

const refused = async (body, words) => {
	const factory = await build(body);
	assert.throws(() => createSource(factory), words);
};
await refused('light("noon");return{shot:()=>[0,1,3,0,1,0]}', /one object/);
await refused('light({sun:2});return{shot:()=>[0,1,3,0,1,0]}', /no sun\. Use from/);
await refused('skin(person("A"),{knee:.1},"#357");return{shot:()=>[0,1,3,0,1,0]}', /no joint knee/);
await refused('light({});light({});return{shot:()=>[0,1,3,0,1,0]}', /Call light once/);
await refused("box(scene,[1,1,1],\"#c44\")", /End the scene function with return/);

// Objects of one name are numbered. A name the module already uses is passed over.
const row = createSource(await build('for(let i=0;i<3;i++)box(group("Lamp",scene,i),[.1,1,.1],"#cb9");box(group("Lamp 2"),[1,1,1],"#cb9");return{shot:()=>[0,1,3,0,1,0]}'));
assert.deepEqual(row.identities.roots.map(root => root.name), ["Lamp", "Lamp 3", "Lamp 4", "Lamp 2"]);
row.dispose();

const whole = "export default ({ THREE }) => ({ scene: new THREE.Scene() });\n";
assert.equal(wholeModule(whole), whole);

// A first write needs no revision, a later one does, and eight characters of it are enough.
const folder = mkdtempSync(join(tmpdir(), "cozyclay-short-")), options = { file: join(folder, "content.js"), port: 1 };
try {
	const first = await runTool(options, "scene_write", { source: BODY });
	assert.equal(readFileSync(options.file, "utf8"), wholeModule(BODY));
	await assert.rejects(runTool(options, "scene_write", { source: BODY }), /There is a scene here already/);
	await assert.rejects(runTool(options, "scene_edit", { revision: "00000000", edits: [[".6", ".7"]] }), /changed|revision/i);
	const second = await runTool(options, "scene_edit", { revision: first.revision.slice(0, 8), edits: [["#c44", "#4c4"]] });
	assert.notEqual(second.revision, first.revision);

	// An edit in a session means the version that session last read or saved. A change from elsewhere is read first.
	const mine = { ...options, session: { receipts: new Map() }, prepare: createEditSession() };
	await assert.rejects(runTool(mine, "scene_edit", { edits: [["#4c4", "#44c"]] }), /Read it with scene_read/);
	await runTool(mine, "scene_read");
	await runTool(mine, "scene_edit", { edits: [["#4c4", "#44c"]] });
	const none = await runTool(mine, "scene_edit", { edits: [["#44c", "#44c"], ["absent", "absent"]] });
	assert.deepEqual([none.changed, none.noEffect, brief("scene_edit", none, {}).noEffect], [false, [1, 2], [1, 2]]);
	const third = await runTool(mine, "scene_edit", { edits: [["#44c", "#c4c"]] });
	assert.ok(readFileSync(options.file, "utf8").includes("#c4c"));
	await runTool(options, "scene_edit", { revision: third.revision, edits: [["#c4c", "#cc4"]] });
	await assert.rejects(runTool(mine, "scene_edit", { edits: [["#cc4", "#fff"]] }), /Stale .*scene_read/);
	await assert.rejects(runTool(mine, "scene_write", { source: BODY }), /There is a scene here already/);
	assert.ok(readFileSync(options.file, "utf8").includes("#cc4"));
	// A person saves the file between two calls. Asking for the state does not read the code: the edit is still refused,
	// and so is the correction of a batch that was refused before the person's change. The person's text stays.
	await runTool(mine, "scene_read");
	const theirs = readFileSync(options.file, "utf8").replace("#cc4", "#123");
	const miss = await runTool(mine, "scene_edit", { edits: [["#cc4", "#ccc"], ["not in the file", ""]] }).catch(error => error.message);
	writeFileSync(options.file, theirs);
	await runTool(mine, "scene_status").catch(() => {}); // no editor is open in this test
	await assert.rejects(runTool(mine, "scene_edit", { edits: [["#123", "#fff"]] }), /Stale .*scene_read/);
	await assert.rejects(runTool(mine, "scene_edit", { retry: /retry:"([a-f0-9]{12})"/.exec(miss)[1], edits: [["#123", "#000"]] }), /Stale .*scene_read/);
	assert.equal(readFileSync(options.file, "utf8"), theirs);
	await runTool(mine, "scene_read");
	await runTool(mine, "scene_edit", { edits: [["#123", "#cc4"]] });

	// An editor that is too busy to answer is still this scene's editor. One that shows another file is not.
	for (const [answer, stays] of [[{ sameScene: true, error: "Editor busy." }, true], [{ error: "This preview serves a different file." }, false]]) {
		const other = createServer((_, res) => { res.statusCode = 409; res.end(JSON.stringify(answer)); });
		await new Promise(done => other.listen(0, "127.0.0.1", done));
		const { port } = other.address(), preview = clientPreview({ file: options.file, port });
		try { assert.equal(await preview.open() === port, stays); }
		finally { preview.close(); other.close(); other.closeAllConnections(); }
	}
} finally { rmSync(folder, { recursive: true, force: true }); }

// An answer names what the user changed by hand, once, and nothing the agent wrote itself.
const revision = "ab".repeat(32), told = {};
const saved = (more = {}) => ({ revision, changed: true, receipt: "r", preview: { revision, connected: true, title: "T", frames: 48, url: "u",
	objects: [{ id: "a", name: "Box", position: [1, 0, 0] }], cuts: [{ name: "Shot 1", start: 0, end: 47 }], characters: [], sheet: { frames: [0], columns: 1 }, ...more } });
assert.deepEqual(brief("scene_edit", saved(), told), { revision: "abababab" });
const moved = { objects: [{ id: "a", name: "Box", position: [1.23456, 0, 0], byHand: ["position"] }], note: "By hand." };
assert.deepEqual(brief("scene_edit", saved(moved), told), { revision: "abababab", note: "By hand.", objects: [{ id: "a", name: "Box", position: [1.235, 0, 0], byHand: ["position"] }] });
assert.deepEqual(brief("scene_edit", saved(moved), told), { revision: "abababab", note: "By hand." });
assert.deepEqual(brief("scene_edit", saved({ connected: false, captureError: "Open u" }), told), { revision: "abababab", captureError: "Open u", connected: false, url: "u" });
assert.deepEqual(brief("scene_capture", { revision, frame: 3, width: 960, height: 540, connected: true, measurements: [] }, told), { revision: "abababab", measurements: [] });
console.log("PASS a scene body, a skinned skeleton, a computed light, numbered names and short answers");
