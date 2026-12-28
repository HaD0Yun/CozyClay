#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { commitObjectName, hasObjectColorSwatch } from "../src/panels/object-transform-helpers.js";

assert.equal(commitObjectName("", "Cube"), null, "empty draft keeps stored name");
assert.equal(commitObjectName("   \t\n ", "Cube"), null, "whitespace-only draft keeps stored name");
assert.equal(commitObjectName("Cube", "Cube"), null, "unchanged draft does not write");
assert.equal(commitObjectName(null, "Cube"), null, "null draft does not write");
assert.equal(commitObjectName("Crate", "Cube"), "Crate", "non-empty rename commits");
assert.equal(commitObjectName("  Lamp  ", "Point light"), "Lamp", "rename trims outer whitespace");

for (const renderer of ["light", "effect", "empty", "cutout", "sculpt"]) {
	assert.equal(hasObjectColorSwatch({ renderer }), false, `${renderer} hides dead Object colour swatch`);
}
assert.equal(hasObjectColorSwatch({ renderer: "mesh", clay: false }), false, "textured mesh hides Object colour swatch");
assert.equal(hasObjectColorSwatch({ renderer: "mesh", clay: true }), true, "clay mesh shows Object colour swatch");
for (const renderer of ["text", "cube", "sphere", "capsule", "cylinder", "cone", "plane"]) {
	assert.equal(hasObjectColorSwatch({ renderer }), true, `${renderer} shows Object colour swatch`);
}
assert.equal(hasObjectColorSwatch(null), false, "null object has no swatch");

const panelSource = readFileSync(new URL("../src/panels/ObjectTransformPanel.jsx", import.meta.url), "utf8");
assert.ok(panelSource.includes("useObjectNameField("), "Name field uses draft-and-commit hook");
assert.ok(panelSource.includes("hasObjectColorSwatch(selectedSceneObject)"), "swatch visibility uses hasObjectColorSwatch");
assert.ok(!panelSource.includes("value={sceneObjectNameDisplayKo(selectedSceneObject.name)}"), "Name input never feeds translated display label back into stored name");

console.log("PASS object transform helpers");
