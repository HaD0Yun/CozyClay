// Exercise the editor through its actual host bridge, a scene supplied by
// --file, and the bundled fallback. No native file picker or visible window.
import assert from "node:assert/strict";
import { copyFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { serveScene } from "../bin/scene/serve.mjs";
import { cameraBrowser, savedScene } from "../test/camera-browser-harness.mjs";

const b = await cameraBrowser();
// The editor keeps hand edits beside the scene, so the fixture is shown from a copy.
const folder = mkdtempSync(join(tmpdir(), "qa-pane-")), assignedFile = join(folder, "content.js");
copyFileSync("test/fixtures/editor-scene.mjs", assignedFile);
const servers = [];
const title = "document.querySelector('.project-title')?.textContent";
const dirty = "!!document.querySelector('[data-testid=project-save-status][data-dirty=true]')";
const shotLook = "!!document.querySelector('[data-shot-look]')";
const exists = selector => "!!document.querySelector(" + JSON.stringify(selector) + ")";
async function serve(file, defaultScene = false) {
	const server = await serveScene({ port: 0, file: resolve(file), defaultScene });
	servers.push(server);
	return "http://127.0.0.1:" + server.address().port + "/scene/";
}
async function visit(url) {
	await b.navigate(url);
	await b.sample("!!window.__cozyclay?.editorCam && !!" + title, "value", 30000);
	await b.afterPaint();
}
async function click(selector) {
	await b.waitFor(exists(selector));
	await b.click(selector);
	await b.afterPaint();
}
async function file(item) {
	await click("[data-testid=menu-main]");
	await click("[data-testid=" + item + "]");
}
try {
	const assigned = await serve(assignedFile);
	await b.send("Page.addScriptToEvaluateOnNewDocument", { source: 'localStorage.setItem("cozyclay.locale", "en")' });
	await visit(assigned);
	assert.equal(await b.evaluate(title), "Crescent Sea");
	const eye = await b.pose("editorCam");
	const center = await b.centre(".stage canvas");
	await b.mouse("mouseWheel", { ...center, deltaX: 0, deltaY: -100 });
	await b.sample("window.__cozyclay.editorCam.position.z", "Math.abs(value - " + eye.pos.z + ") > 0.01");
	await b.evaluate("window.__cozyclay.setFrame(48)");
	await b.key("3");
	assert.equal(await b.evaluate(shotLook), true);
	const moved = await b.pose("editorCam");
	await visit(assigned);
	assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), 48);
	assert.equal(await b.evaluate(shotLook), true);
	await b.escape();
	await b.afterPaint();
	const restored = await b.pose("editorCam");
	assert.deepEqual(restored.pos, moved.pos);
	assert.ok(Math.abs(restored.yaw - moved.yaw) < 1e-5 && Math.abs(restored.pitch - moved.pitch) < 1e-5);
	assert.equal(await b.evaluate(dirty), false);
	console.log("PASS closing and reopening the scene restores the editor eye, shot view and playhead without an edit");

	await click("[data-testid=viewport-add]");
	await click(".add-object-group .add-object-item:first-of-type");
	await b.sample(savedScene + ".objects.length", "value === 2");
	assert.equal(await b.evaluate(dirty), false, "an edit kept beside the scene is not called unsaved");
	await b.evaluate("window.refusals = 0; window.confirm = () => { window.refusals++; return false; }; true");
	await file("menubar-new");
	assert.equal(await b.evaluate("window.refusals"), 1);
	assert.equal(await b.evaluate(title), "Crescent Sea");
	await visit(assigned);
	assert.equal(await b.evaluate(savedScene + ".objects.length"), 2);
	console.log("PASS cancelling New keeps the edited scene and its local copy");

	await b.send("Page.addScriptToEvaluateOnNewDocument", { source: `
		window.calls = [];
		window.cozyclayHost = {projectFiles: {
			pickForSave(name) { calls.push("save:" + name); return {token: "qa", name: "Pane.cclayproject"}; },
			pickForOpen() { calls.push("open"); return {token: "qa", name: "Pane.cclayproject"}; },
			write(token, text) { calls.push("write:" + token); window.savedText = text; },
			read(token) { calls.push("read:" + token); return {text: window.savedText}; },
			onOpen(accept) { window.deliver = accept; return () => { delete window.deliver; }; }
		}};
		window.showOpenFilePicker = window.showSaveFilePicker = () => { calls.push("unexpected"); };
	` });
	await visit(assigned);
	assert.equal(await b.evaluate(title), "Crescent Sea");
	assert.equal(await b.evaluate(savedScene + ".objects.length"), 2);
	assert.equal(await b.evaluate(exists(".project-menu-trigger")), false);
	const bundled = await serve("dist/scene-node/scene/content.js", true);
	await visit(bundled);
	assert.equal(await b.evaluate(title), "Untitled Project");
	assert.equal(await b.evaluate(savedScene + ".stage.characters.length"), 0);
	assert.equal(await b.evaluate(savedScene + ".objects.length"), 0);
	assert.equal(await b.evaluate("window.__cozyclay.tlFrame"), 0);
	assert.equal(await b.evaluate(exists(".project-menu-trigger, .project-browser, .tl-shot-block")), false);
	const blankId = await b.evaluate(savedScene + ".id");
	await b.key("3");
	await b.waitFor(shotLook);
	await visit(bundled);
	assert.equal(await b.evaluate(savedScene + ".id"), blankId);
	assert.equal(await b.evaluate(shotLook), true);
	await b.escape();
	await click("[data-testid=menu-main]");
	assert.equal(await b.evaluate(exists("[data-testid=menubar-new]")), false);
	await click("[data-testid=topbar-save]");
	await b.sample("!!window.savedText");
	assert.equal(await b.evaluate("JSON.parse(savedText).resources.sceneSource"), undefined);
	await b.evaluate('window.savedText = JSON.stringify({...JSON.parse(savedText),name:"Picked file"}); true');
	await file("menubar-open");
	await b.waitFor(title + " === 'Picked file'");
	await b.evaluate('window.savedText = JSON.stringify({...JSON.parse(savedText),name:"From Desktop"}); window.deliver({token:"qa",name:"Pane.cclayproject"}); true');
	await b.waitFor(title + " === 'From Desktop'");
	await file("topbar-save");
	assert.deepEqual(await b.evaluate("window.calls"), [
		"save:Untitled Project.cclayproject", "write:qa", "open", "read:qa", "read:qa", "write:qa",
	]);
	await click("[data-testid=viewport-add]");
	await click(".add-object-group .add-object-item:first-of-type");
	await b.waitFor(dirty); // the user's own file waits for Save
	await b.evaluate(`window.cozyclayHost.projectFiles.write = () => new Promise(resolve => { window.resumeWrite = resolve; }); true`);
	await file("topbar-save");
	await b.waitFor("!!window.resumeWrite");
	await b.evaluate(`window.savedText = JSON.stringify({...JSON.parse(savedText), name:"Queued file"});
		window.deliver({token:"pending", name:"Queued file.cclayproject"}); true`);
	await b.afterPaint();
	assert.equal(await b.evaluate("window.calls.includes('read:pending')"), false);
	await b.evaluate("window.resumeWrite(); true");
	await b.waitFor(title + " === 'Queued file'");
	assert.equal(await b.evaluate("window.calls.filter(call => call === 'read:pending').length"), 1);
	console.log("PASS host starts empty, preserves assigned scenes and routes save, open and external delivery to its own files");
} finally {
	b.close();
	for (const server of servers) { server.close(); server.closeAllConnections(); }
	rmSync(folder, { recursive: true, force: true });
}
