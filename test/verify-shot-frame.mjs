// Shot framing: the export size carries the shot aspect, the lens readout holds, and Look through draws into the open
// stage. The panes' framing math is the viewport's (cc-view camera/shot_frame.rs, dualview.rs).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { SHOT_ASPECT_RATIOS, focalMmToFov, fovToFocalMm } from "../src/shot.js";
import { SHOT_ASPECT_PRESETS } from "../src/stage-startup-defaults.js";

let passed = 0;
const check = (name, fn) => { fn(); passed++; console.log("ok -", name); };
const RATIOS = ["16:9", "2.39:1", "4:3", "1:1", "9:16"].map(key => [key, SHOT_ASPECT_RATIOS[key]]);
const FOV = 45;
check("all published shot sizes preserve their aspect ratio", () => {
	for (const [key, ratio] of RATIOS) {
		const { width, height } = SHOT_ASPECT_PRESETS[key];
		assert.ok(Math.abs(width / height - ratio) <= 1 / height, key);
	}
});

// The panes' framing to the shot aspect (fitAspect) is the viewport's: cc-view camera/shot_frame.rs and dualview.rs.

check("user case: Camera mode, 2.39, 18 mm readout, Look through vs the 2390x1000 export", () => {
	const aspect = SHOT_ASPECT_RATIOS["2.39:1"], out = SHOT_ASPECT_PRESETS["2.39:1"];
	assert.ok(Math.abs(out.width / out.height - aspect) < 1e-9, "export size carries the shot aspect");
	// the lens readouts (rail 18mm, dock 18.2 mm) are the 45° shot FOV on the 2.39 gate
	const mm = fovToFocalMm(FOV * Math.PI / 180, "fullFrame", aspect);
	assert.ok(Math.abs(mm - 18.18) < 0.01 && Math.abs(focalMmToFov(mm, "fullFrame", aspect) * 180 / Math.PI - FOV) < 1e-9);
});

check("Look through draws into the open stage, not under the panels", () => {
	const css = readFileSync(new URL("../src/shell/shell.css", import.meta.url), "utf8");
	const rule = /\[data-shot-look\]:not\(\[data-embed-mode\]\) \.vp-main,[^{]*\{([^}]*)\}/.exec(css)?.[1] ?? "";
	// clear of the panels, the tool rails and the exit pill, the same on both sides (centred)
	assert.ok(rule.includes("--shot-look-x: calc(var(--shell-gap) * 2 + 44px)") && rule.includes("--shot-look-y:"), "rail and pill bands");
	assert.ok(rule.includes("inset: calc(var(--shell-stage-top) + var(--shot-look-y)) calc(var(--shell-center-right) + var(--shot-look-x)) calc(var(--shell-center-bottom) + var(--shot-look-y)) calc(var(--shell-center-left) + var(--shot-look-x));"), "symmetric pane inset");
	const glass = readFileSync(new URL("../src/shell/glass.css", import.meta.url), "utf8");
	// One rail on the right edge holds both tool groups: 28px wide, a gutter off the stage edge
	// (still inside the 44px band the shot-look inset keeps clear on each side).
	assert.match(glass, /\.vp-overlay-rail \{[\s\S]*?right: 6px;[\s\S]*?width: 28px;/, "the merged rail is 28px wide, 6px inside the right edge");
	// the stage frame opens to the top gap; the bar floats over it
	assert.match(css, /--shell-view-top: var\(--shell-gap\);/);
	// the panes' framing to the shot aspect is the viewport's (cc-view camera/dualview.rs)
	const dual = readFileSync(new URL("../native/kernel/crates/cc-view/src/camera/dualview.rs", import.meta.url), "utf8");
	assert.ok(dual.includes("pub fn pane_projection("));
});

console.log(`\n${passed} shot-frame checks passed`);
