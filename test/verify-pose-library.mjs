#!/usr/bin/env node

// There is no saved-pose library: the pose tiles hold the default standing
// pose a character spawns in, and Pose mode's hand posing stays. A project
// file no longer writes a pose library, and one from an older file is dropped
// without an error.

import { readFileSync } from "node:fs";
import { DEFAULT_POSE, POSE_BONES } from "../src/poses.js";
import { createProjectDocument, readProjectDocument } from "../src/project.js";
import { createSceneDocument } from "../src/scenes.js";

const failures = [];
function expect(name, condition, detail = "") {
	if (!condition) failures.push(detail ? `${name}: ${detail}` : name);
}

const boneIds = new Set(POSE_BONES.map((entry) => entry.id));
const posesSource = readFileSync(new URL("../src/poses.js", import.meta.url), "utf8");
const studioSource = readFileSync(new URL("../src/posestudio.jsx", import.meta.url), "utf8");
const appSource = ["scene-node/use-cast.js", "panels/PosePanel.jsx", "panels/SubjectsPanel.jsx", "shell/DetailsSlot.jsx"]
	.map(file => readFileSync(new URL("../src/" + file, import.meta.url), "utf8")).join("\n")
	+ readFileSync(new URL("../src/stage-startup-defaults.js", import.meta.url), "utf8")
	+ readFileSync(new URL("../src/character-name.js", import.meta.url), "utf8");

/* --- no presets ship ------------------------------------------------------- */

expect("no built-in pose preset list remains", !posesSource.includes("BUILT_IN_POSES"));
expect("App no longer seeds the library with presets", !appSource.includes("BUILT_IN_POSES"));
expect("no saved-pose library is left", !appSource.includes("customPoses") && !appSource.includes("savePose") && !appSource.includes("removePose") && !posesSource.includes("loadCustomPoses"));

/* --- the default is a spawn state, not a library entry --------------------- */

expect("a default pose exists", Boolean(DEFAULT_POSE) && typeof DEFAULT_POSE === "object");
expect("the default carries an id", DEFAULT_POSE.id === "default");
expect("the default carries a prompt", typeof DEFAULT_POSE.prompt === "string" && DEFAULT_POSE.prompt.length > 0);
expect("the default is not flagged custom", DEFAULT_POSE.custom !== true);
for (const [boneId, value] of Object.entries(DEFAULT_POSE.bones ?? {})) {
	expect(`default.${boneId} uses an editable bone`, boneIds.has(boneId));
	expect(
		`default.${boneId} is an Euler triple`,
		Array.isArray(value) && value.length === 3 && value.every(Number.isFinite),
	);
}
expect(
	"the default is the one pose tile",
	appSource.includes("const selectablePoses = [DEFAULT_POSE];"),
);

/* --- a project file carries no pose library ------------------------------- */

const written = createProjectDocument({ scenesDocument: createSceneDocument(), name: "Poses" });
expect("a saved project writes no pose library", !("poseLibrary" in written));
const older = readProjectDocument(JSON.stringify({ ...written, poseLibrary: [{ id: "custom_1", label: "My Pose 1", bones: { hips: [1, 0, 0] }, custom: true }] }));
expect("an older file with a pose library still opens", older.ok === true);
expect("its pose library is dropped", older.ok && !("customPoses" in older.project) && !("poseLibrary" in older.project));

/* --- the Inspector picks poses by shape, and the rig is free ---------------- */

expect("the pose tiles are a shared component", studioSource.includes("export function PoseTileGrid({"));
expect("the Inspector renders pose tiles", appSource.includes("<PoseTileGrid") && appSource.includes("poses={selectablePoses}"));
expect(
	"the Inspector no longer picks a pose from a dropdown",
	!appSource.includes('ariaLabel={ko("Subject 1 pose"') && !appSource.includes('ariaLabel={ko("Subject 2 pose"'),
);
expect("a pose can clear existing IK edits", appSource.includes("clearMotion ? { ikEdits: null }"));
expect("Pose Studio exposes a stable pose id hook", studioSource.includes("data-pose-id={pose.id}"));
expect("Pose Studio has no save tile", !studioSource.includes('data-pose-id="save-custom"'));
expect("Pose Studio no longer offers a photo source", !studioSource.includes('data-pose-id="photo-pose"'));
expect("Pose Studio has no empty-library note", !studioSource.includes("data-pose-empty"));

if (failures.length) {
	for (const failure of failures) console.error(`FAIL ${failure}`);
	process.exit(1);
}

console.log("pose checks PASS (no saved-pose library; the default pose tile and pose studio stay)");
