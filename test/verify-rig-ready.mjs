#!/usr/bin/env node
// A compile waits for the character's rig (src/rig-ready.js, #1430): the guest start's sample walk and the Sample
// motions panel were refused STALE_TARGET when the rig landed mid-job. The wait reads cast.js's rig-ready mark.
import { readFileSync } from "node:fs";
import { whenRigReady } from "../src/rig-ready.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const fakeWindow = (ready = []) => Object.assign(new EventTarget(), { __cozyclayMcpRigReady: ready });
const announce = (win, id) => win.dispatchEvent(Object.assign(new Event("cozyclay:mcp-rig-ready"), { detail: id }));

expect("a rig already loaded resolves at once", await whenRigReady("char-1", 50, fakeWindow(["char-1"])) === true);
{
	const win = fakeWindow();
	const waiting = whenRigReady("char-2", 1000, win);
	announce(win, "char-1");
	let settled = false; void waiting.then(() => { settled = true; });
	await new Promise((resolve) => setTimeout(resolve, 10));
	expect("another character's rig does not end the wait", settled === false);
	announce(win, "char-2");
	expect("this character's rig ends the wait", await waiting === true);
}
expect("no rig in time: false, so the caller runs and the command explains", await whenRigReady("char-3", 20, fakeWindow()) === false);
expect("no window (Node): false at once", await whenRigReady("char-1", 20, null) === false);

// The rig-ready mark this waits for is the one cast.js sets, and both compile doors wait on it.
const cast = readFileSync(new URL("../src/domains/cast.js", import.meta.url), "utf8");
expect("cast.js marks and announces a loaded rig", cast.includes("__cozyclayMcpRigReady") && cast.includes('"cozyclay:mcp-rig-ready"'));
for (const file of ["../src/guest-start-mount.jsx", "../src/panels/SampleMotionsPanel.jsx"]) {
	const source = readFileSync(new URL(file, import.meta.url), "utf8");
	const wait = source.indexOf("await whenRigReady("), compile = source.indexOf('"motion.compile"');
	expect(`${file.split("/").pop()} waits for the rig before motion.compile`, wait > 0 && wait < compile);
}

if (failures) { console.error(`${failures} failure(s)`); process.exit(1); }
console.log("rig-ready: all checks passed");
