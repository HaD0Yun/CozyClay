#!/usr/bin/env node
// motion.physicsOverlay sets the physics overlay's session-only setting (physics-overlay-settings.js). The overlay's
// numbers and meshes are the kernel viewport's (cc-viewport physics_view.rs, cc-view page/physics_overlay*.rs),
// measured against the JS original over a corpus by native/kernel/tools/oracle/bind/overlays-compare.mjs.
import { createStudioAppActions } from "../../src/commands/index.js";
import { physicsOverlaySettings } from "../../src/physics-overlay-settings.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const json = JSON.stringify;

// 4. motion.physicsOverlay: off by default, all / named parts, session-only (no undo entry, no affected id)
{
	const registry = createStudioAppActions({ state: () => ({}) });
	expect("off by default", Object.values(physicsOverlaySettings()).every(v => v === false), json(physicsOverlaySettings()));
	const on = registry.run("motion.physicsOverlay", { all: true });
	expect("{ all: true } turns every part on and answers what is on", Object.values(physicsOverlaySettings()).every(Boolean) && /centre of mass, support polygon, air arcs, spring trails on/.test(on.summary) && on.affectedIds.length === 0, json(on));
	registry.run("motion.physicsOverlay", { arc: false });
	expect("a named part changes only that part", json(physicsOverlaySettings()) === json({ com: true, support: true, arc: false, trail: true }), json(physicsOverlaySettings()));
	const off = registry.run("motion.physicsOverlay", { all: false });
	expect("{ all: false } turns it off", Object.values(physicsOverlaySettings()).every(v => v === false) && off.summary === "Physics overlay off.", json(off));
	let refused = false;
	try { registry.run("motion.physicsOverlay", { colour: "red" }); } catch { refused = true; }
	expect("an unknown field is refused", refused);
}

if (failures) { console.error(`${failures} failed`); process.exit(1); }
console.log("PASS physics overlay");
