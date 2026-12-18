// The page side of the app's native stage (src/kernel/app-stage.js) against a stand-in for the app's message channel:
// items held until the app answers `stage.hello`, then sent in the page's order as one `stage.calls`; stored files as
// base64; `stage.show` only when the rectangle changed; nothing kept when the app does not draw the stage.
import assert from "node:assert/strict";

const sent = [];
let refuse = false;
const answerHello = { on: true, backend: "Metal" };
globalThis.window = globalThis;
globalThis.ipc = {
	postMessage(text) {
		const msg = JSON.parse(text);
		sent.push(msg);
		const value = msg.method === "stage.hello" ? answerHello : msg.method === "stage.calls" ? { taken: msg.params.items.length, refused: refuse ? 1 : 0 } : { shown: true };
		queueMicrotask(() => globalThis.__cozyclayAppAnswer(msg.id, true, value));
	},
};
globalThis.btoa ??= (s) => Buffer.from(s, "binary").toString("base64");

const stage = await import("../src/kernel/app-stage.js");
stage.forwardCall('{"id":1,"method":"view.launch"}');
stage.forwardAsset("texels", { id: "p", image: -1, width: 1, height: 1 }, new Uint8Array([1, 2, 3, 255]));
assert.equal(stage.stageInfo().held, 2, "held before hello");
assert.equal(await stage.nativeStage(), true);
stage.forwardCall('{"id":2,"method":"view.open"}');
await new Promise((r) => setTimeout(r, 0));
const calls = sent.filter((m) => m.method === "stage.calls");
const items = calls.flatMap((m) => m.params.items);
assert.deepEqual(items.map((i) => i.call ?? i.asset.op), ['{"id":1,"method":"view.launch"}', "texels", '{"id":2,"method":"view.open"}'], "the page's order");
assert.equal(items[1].asset.bytes, "AQID/w==");
stage.showStage("main-1", [0, 0, 10, 10]);
stage.showStage("main-1", [0, 0, 10, 10]);
stage.showStage("main-1", [0, 0, 20, 10]);
await new Promise((r) => setTimeout(r, 0));
assert.equal(sent.filter((m) => m.method === "stage.show").length, 2, "show only when changed");
assert.equal(stage.nativeStageOn(), true);
globalThis.devicePixelRatio = 2;
globalThis.__cozyclay = { mainPane: { getBoundingClientRect: () => ({ x: 1.25, y: 2, width: 10, height: 100 }) } };
assert.deepEqual(stage.stageRect(), [3, 4, 20, 200]);
await stage.stageTimes(true);
assert.deepEqual(sent.at(-1).params, { reset: true });
for (const request of [{ method: "view.state" }, { method: "measure.tops" }, { method: "view.camera", params: { op: "navLock" } }]) {
	stage.forwardCall(JSON.stringify(request), request);
}
assert.equal(stage.stageInfo().held, 0, "read-only calls cannot cause a native redraw");
globalThis.document = { documentElement: { dataset: {} } };
const canvas = { style: { background: "blue", opacity: "1" }, parentElement: { style: { background: "red" } } };
const undo = stage.seeThrough(canvas);
assert.equal(canvas.style.opacity, "0");
refuse = true;
const stop = stage.onStageFailure(undo);
stage.forwardCall('{"id":3,"method":"view.event"}');
stage.flush();
await new Promise(resolve => setTimeout(resolve, 0));
assert.equal(await stage.nativeStage(), false);
assert.equal(canvas.style.opacity, "1");
assert.equal(canvas.parentElement.style.background, "red");
assert.equal(sent.at(-1).params.rect, null, "hide a failed native layer");
stage.forwardCall('{"id":4,"method":"view.event"}');
assert.equal(stage.stageInfo().held, 0);
stop();
console.log("PASS native stage order, files, layout, read-only calls and fallback");
