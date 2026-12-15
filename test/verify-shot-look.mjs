#!/usr/bin/env node
// Look-through (shot-look) flies the shot camera with the free camera's bindings;
// the chrome-free player stays on enterPreview for the Workflow embed and the playground rail.
import { readFileSync } from "node:fs";

let failures = 0;
function expect(name, condition) {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}`);
	if (!condition) failures += 1;
}

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const app = read("../src/App.jsx");
const panes = read("../src/shell/ViewportPanes.jsx");
const dualview = read("../src/dualview.jsx");
const controls = read("../src/controls.jsx");

const shotLookStart = app.indexOf("function enterShotLook() {");
const shotLookBody = shotLookStart === -1 ? "" : app.slice(shotLookStart, app.indexOf("}", shotLookStart) + 1);
const previewOff = shotLookBody.indexOf("setPreview(false);");
const lookOn = shotLookBody.indexOf("setLookThroughShot(true);");
expect(
	"enterShotLook turns on look-through without the player",
	previewOff !== -1 && lookOn !== -1 && previewOff < lookOn && !shotLookBody.includes("setPreview(true);"),
);
expect("the PiP expand enters shot-look", app.includes("<ViewportPanes") && panes.includes("onClick={enterShotLook}"));
expect("the PiP no longer opens the player", !panes.includes("onClick={enterPreview}") && !app.includes("onClick={enterPreview}"));
expect(
	"FlyControls stay enabled outside preview and aim recording and bind to the shot camera while looking through",
	// Sculpt owns its turntable; a rail recording owns position and mouse aim.
	app.includes("enabled={!posing && !playMode && !sculptMode && !railRecording.active}") &&
	app.includes("camRef={ikMode ? poserCamRef : lookThroughShot ? shotCamRef : editorCamRef}") &&
	controls.includes("right-drag") &&
	controls.includes("WASD"),
);
expect(
	"flying the shot camera commits its framing",
	app.includes("onCameraChange={lookThroughShot && !ikMode ? commitManualCameraFraming : undefined}"),
);
expect(
	"DualRender's editing branch is the look-through draw",
	dualview.includes("Look-through") && dualview.includes("fly the recording lens"),
);
expect("Escape still leaves look-through", app.includes('if (event.key === "Escape") exitPreview();'));
expect(
	"switching to Camera mode does not leave shot-look",
	app.includes('else if (lookThroughShot && next !== "camera") exitPreview();') &&
	!app.includes("Picking a department is an editing act: it always lands in the editor"),
);

if (failures) {
	console.error(`verify-shot-look: ${failures} check(s) failed`);
	process.exit(1);
}
console.log("verify-shot-look: all checks PASS");
