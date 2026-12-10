// The page side of the app's native stage (src/kernel/app-stage.js) against a stand-in for the app's message channel:
// items held until the app answers `stage.hello`, then sent in the page's order as one `stage.calls`; stored files as
// base64; `stage.show` only when the rectangle changed; nothing kept when the app does not draw the stage.
import assert from "node:assert/strict";

const sent = [];
let answerHello = { on: true, backend: "Metal" };
globalThis.window = globalThis;
globalThis.ipc = {
	postMessage(text) {
		const msg = JSON.parse(text);
		sent.push(msg);
		const value = msg.method === "stage.hello" ? answerHello : msg.method === "stage.calls" ? { taken: msg.params.items.length, refused: 0 } : { shown: true };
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
console.log("app-stage: hello, order, files, show: ok");
